//! Routes only platform admins may call.

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use caravel_core::{Core, billing, hosting, media, moderation, sessions, stats};
use caravel_operations::moderation::{BlobKey, EventKey};
use caravel_util::encoding::is_hex64;
use caravel_util::error::Error;
use serde::Deserialize;

use crate::auth::Admin;
use crate::response::{ApiResult, ok};
use crate::tenant::TenantView;

/// The most items one admin list page holds.
const PAGE_SIZE: usize = 100;

/// How an admin asks for a page of a list: how many items, and the last item of the
/// page before.
#[derive(Deserialize)]
pub struct Page {
    limit: Option<usize>,
    before: Option<String>,
}

impl Page {
    /// How many items to return, whatever the caller asked for.
    fn limit(&self) -> i64 {
        self.limit.unwrap_or(PAGE_SIZE).clamp(1, PAGE_SIZE) as i64
    }
}

pub async fn list_tenants(
    State(core): State<Core>,
    _: Admin,
    Query(page): Query<Page>,
) -> ApiResult {
    let tenants = hosting::page_tenants(&core, page.before.as_deref(), page.limit()).await?;
    ok(tenants
        .into_iter()
        .map(TenantView::from)
        .collect::<Vec<_>>())
}

/// Ban a tenant: block relay creation, forgive what they owe, purge their relays.
pub async fn ban_tenant(
    State(core): State<Core>,
    _: Admin,
    Path(pubkey): Path<String>,
) -> ApiResult {
    hosting::ban_tenant(&core, &pubkey).await?;
    ok(TenantView::from(
        hosting::require_tenant(&core, &pubkey).await?,
    ))
}

/// Lift a tenant's ban. Their purged relays stay purged.
pub async fn unban_tenant(
    State(core): State<Core>,
    _: Admin,
    Path(pubkey): Path<String>,
) -> ApiResult {
    hosting::unban_tenant(&core, &pubkey).await?;
    ok(TenantView::from(
        hosting::require_tenant(&core, &pubkey).await?,
    ))
}

/// Delete a tenant without banning them: forgive what they owe, purge their relays.
pub async fn delete_tenant(
    State(core): State<Core>,
    _: Admin,
    Path(pubkey): Path<String>,
) -> ApiResult {
    hosting::delete_tenant(&core, &pubkey).await?;
    ok(TenantView::from(
        hosting::require_tenant(&core, &pubkey).await?,
    ))
}

/// End every session a pubkey holds.
pub async fn revoke_sessions(
    State(core): State<Core>,
    _: Admin,
    Path(pubkey): Path<String>,
) -> ApiResult {
    let revoked = sessions::revoke(&core, &pubkey).await?;
    ok(serde_json::json!({ "revoked": revoked }))
}

pub async fn list_relays(
    State(core): State<Core>,
    _: Admin,
    Query(page): Query<Page>,
) -> ApiResult {
    ok(hosting::page_relays(&core, page.before.as_deref(), page.limit()).await?)
}

pub async fn list_invoices(
    State(core): State<Core>,
    _: Admin,
    Query(page): Query<Page>,
) -> ApiResult {
    ok(billing::page_invoices(&core, page.before.as_deref(), page.limit()).await?)
}

/// A page of every relay's activity, newest first.
pub async fn list_activity(
    State(core): State<Core>,
    _: Admin,
    Query(page): Query<Page>,
) -> ApiResult {
    ok(hosting::page_activity(&core, page.before.as_deref(), page.limit()).await?)
}

#[derive(Deserialize)]
pub struct StatsWindow {
    since: Option<i64>,
}

/// Each live relay's members, storage, newest event and events per UTC day since
/// `since`, for the admins' overview.
pub async fn list_relay_stats(
    State(core): State<Core>,
    _: Admin,
    Query(window): Query<StatsWindow>,
) -> ApiResult {
    ok(stats::relay_stats(&core, window.since).await?)
}

/// Which items of the moderation feed to list.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModerationStatus {
    /// The queued items, on relays that aren't whitelisted.
    Unmoderated,
    /// Every item, queued or not.
    All,
}

#[derive(Deserialize)]
pub struct ModerationQuery {
    status: ModerationStatus,
    until: Option<i64>,
}

/// The feed's unmoderated items, or all of them, newest first by `seen_at`. Page
/// back by moving `until`, which is inclusive, to the last item's `seen_at`; items
/// sharing a second can repeat across pages.
pub async fn list_moderation(
    State(core): State<Core>,
    _: Admin,
    Query(query): Query<ModerationQuery>,
) -> ApiResult {
    match query.status {
        ModerationStatus::Unmoderated => {
            ok(moderation::list_unmoderated(&core, query.until).await?)
        }
        ModerationStatus::All => ok(moderation::list_all(&core, query.until).await?),
    }
}

#[derive(Deserialize)]
pub struct Reviews {
    events: Vec<EventKey>,
    blobs: Vec<BlobKey>,
}

/// Take events and blobs off the review queue, for every admin.
pub async fn review_moderation(
    State(core): State<Core>,
    _: Admin,
    Json(reviews): Json<Reviews>,
) -> ApiResult {
    moderation::review(&core, &reviews.events, &reviews.blobs).await?;
    ok(())
}

/// The ids of the relays on the moderation whitelist, sorted.
pub async fn list_whitelist(State(core): State<Core>, _: Admin) -> ApiResult {
    ok(moderation::list_whitelist(&core).await?)
}

/// Put a relay on the moderation whitelist, so its items skip Unmoderated.
pub async fn whitelist_relay(
    State(core): State<Core>,
    _: Admin,
    Path(relay_id): Path<String>,
) -> ApiResult {
    let relay = hosting::require_relay(&core, &relay_id).await?;
    moderation::whitelist_relay(&core, &relay).await?;
    ok(())
}

/// Take a relay off the moderation whitelist, returning what it queued to
/// Unmoderated.
pub async fn unwhitelist_relay(
    State(core): State<Core>,
    _: Admin,
    Path(relay_id): Path<String>,
) -> ApiResult {
    let relay = hosting::require_relay(&core, &relay_id).await?;
    moderation::unwhitelist_relay(&core, &relay).await?;
    ok(())
}

/// One of a relay's blobs, raw rather than in the envelope, for admins reviewing
/// relays that keep their media to members.
pub async fn get_moderation_blob(
    State(core): State<Core>,
    _: Admin,
    Path((relay_id, sha256)): Path<(String, String)>,
) -> ApiResult {
    if relay_id.is_empty()
        || !relay_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(Error::invalid("invalid-relay", "relay id is invalid").into());
    }

    if !is_hex64(&sha256) {
        return Err(Error::invalid("invalid-sha256", "sha256 is invalid").into());
    }

    let blob = media::get_blob(&core, &relay_id, &sha256)
        .await?
        .ok_or(Error::NotFound("blob not found"))?;
    let read = core
        .blobs
        .get(&caravel_relays::media::blob_key(&relay_id, &sha256), None)
        .await
        .map_err(Error::from)?
        .ok_or(Error::NotFound("blob not found"))?;

    Ok((
        [
            (header::CONTENT_TYPE, blob.content_type),
            (
                header::CACHE_CONTROL,
                "private, max-age=86400, immutable".to_string(),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; sandbox".to_string(),
            ),
        ],
        Body::from_stream(read.stream),
    )
        .into_response())
}

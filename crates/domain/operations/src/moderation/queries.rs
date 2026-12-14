//! Reading the moderation feed, newest first, and the whitelist. The feed leaves
//! out relays the `admins` own and events that run a relay, whatever the queue
//! holds.

use std::collections::HashMap;

use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};

use super::rules::{is_legible, unreviewable_kinds};
use super::{ModerationItem, ModerationPage, Subject};
use caravel_relays::media::Upload;
use caravel_util::error::Result;

/// The most legible items one page holds.
const PAGE_LEGIBLE_ITEMS: usize = 1000;

/// The most items one page holds, legible or not, so a long run of illegible events
/// still ends a page.
const PAGE_ITEMS: usize = 5000;

/// The queued items, on relays that aren't whitelisted, newest first by when they
/// were queued, up to and including `until`, or the newest when it is None.
pub async fn list_unmoderated(
    pool: &PgPool,
    admins: &[String],
    until: Option<i64>,
) -> Result<ModerationPage> {
    let until = until.unwrap_or(i64::MAX);

    let events = sqlx::query(
        "SELECT e.relay_id, q.seen_at, true AS is_queued, e.id, e.pubkey, e.created_at, e.kind, e.tag_values, e.content, e.tags, e.sig
         FROM queued_event q
         JOIN event e ON e.relay_id = q.relay_id AND e.id = q.event_id
         JOIN relay r ON r.id = q.relay_id
         WHERE q.seen_at <= $3 AND NOT r.whitelisted AND r.tenant_pubkey <> ALL($1)
           AND e.pubkey <> decode(r.pubkey, 'hex') AND e.kind <> ALL($2)
         ORDER BY q.seen_at DESC, e.seq DESC LIMIT $4",
    )
    .bind(admins)
    .bind(unreviewable_kinds().map(i32::from).collect::<Vec<_>>())
    .bind(until)
    .bind(PAGE_ITEMS as i64 + 1)
    .fetch_all(pool)
    .await?;

    let uploads = sqlx::query(
        "SELECT o.relay_id, o.created_at AS seen_at, true AS is_queued, o.pubkey, b.sha256, b.type, b.size
         FROM queued_blob q
         JOIN blob_owner o ON o.relay_id = q.relay_id AND o.blob_sha256 = q.blob_sha256
         JOIN blob b ON b.relay_id = q.relay_id AND b.sha256 = q.blob_sha256
         JOIN relay r ON r.id = q.relay_id
         WHERE NOT r.whitelisted AND r.tenant_pubkey <> ALL($1) AND o.created_at <= $2
         ORDER BY o.created_at DESC LIMIT $3",
    )
    .bind(admins)
    .bind(until)
    .bind(PAGE_LEGIBLE_ITEMS as i64 + 1)
    .fetch_all(pool)
    .await?;

    page(pool, &events, &uploads).await
}

/// Every item up for review, queued or not, newest first, up to and including
/// `until`, or the newest when it is None.
pub async fn list_all(
    pool: &PgPool,
    admins: &[String],
    until: Option<i64>,
) -> Result<ModerationPage> {
    let until = until.unwrap_or(i64::MAX);

    let events = sqlx::query(
        "SELECT e.relay_id, e.seen_at, q.event_id IS NOT NULL AS is_queued, e.id, e.pubkey, e.created_at, e.kind, e.tag_values, e.content, e.tags, e.sig
         FROM event e
         JOIN relay r ON r.id = e.relay_id
         LEFT JOIN queued_event q ON q.relay_id = e.relay_id AND q.event_id = e.id
         WHERE r.tenant_pubkey <> ALL($1) AND e.pubkey <> decode(r.pubkey, 'hex')
           AND e.kind <> ALL($2) AND e.seen_at <= $3
         ORDER BY e.seen_at DESC, e.seq DESC LIMIT $4",
    )
    .bind(admins)
    .bind(unreviewable_kinds().map(i32::from).collect::<Vec<_>>())
    .bind(until)
    .bind(PAGE_ITEMS as i64 + 1)
    .fetch_all(pool)
    .await?;

    let uploads = sqlx::query(
        "SELECT o.relay_id, o.created_at AS seen_at, q.blob_sha256 IS NOT NULL AS is_queued, o.pubkey, b.sha256, b.type, b.size
         FROM blob_owner o
         JOIN blob b ON b.relay_id = o.relay_id AND b.sha256 = o.blob_sha256
         JOIN relay r ON r.id = o.relay_id
         LEFT JOIN queued_blob q ON q.relay_id = o.relay_id AND q.blob_sha256 = o.blob_sha256
         WHERE r.tenant_pubkey <> ALL($1) AND o.created_at <= $2
         ORDER BY o.created_at DESC LIMIT $3",
    )
    .bind(admins)
    .bind(until)
    .bind(PAGE_LEGIBLE_ITEMS as i64 + 1)
    .fetch_all(pool)
    .await?;

    page(pool, &events, &uploads).await
}

/// The ids of the whitelisted relays, sorted.
pub async fn list_whitelist(pool: &PgPool) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar("SELECT id FROM relay WHERE whitelisted ORDER BY id")
            .fetch_all(pool)
            .await?,
    )
}

/// The newest page of the items the event and upload rows hold, each upload with
/// its url on its relay's host.
async fn page(pool: &PgPool, events: &[PgRow], uploads: &[PgRow]) -> Result<ModerationPage> {
    let hosts: HashMap<String, String> = caravel_billing::relays::queries::list_relays(pool)
        .await?
        .into_iter()
        .map(|relay| (relay.id.clone(), relay.host()))
        .collect();

    let mut items = Vec::with_capacity(events.len() + uploads.len());
    for row in events {
        let Some(stored) = caravel_relays::events::queries::stored_event(row) else {
            continue;
        };
        items.push(ModerationItem {
            relay_id: row.get("relay_id"),
            seen_at: row.get("seen_at"),
            is_queued: row.get("is_queued"),
            is_legible: is_legible(stored.head.kind, &stored.content),
            subject: Subject::Event(
                serde_json::from_str(&stored.to_json(false)).map_err(anyhow::Error::from)?,
            ),
        });
    }
    for row in uploads {
        let relay_id: String = row.get("relay_id");
        let sha256: String = row.get("sha256");
        let seen_at: i64 = row.get("seen_at");
        let host = hosts.get(&relay_id).cloned().unwrap_or_default();
        items.push(ModerationItem {
            subject: Subject::Upload(Upload {
                url: format!("https://{host}/{sha256}"),
                sha256,
                content_type: row.get("type"),
                size: row.get("size"),
                pubkey: row.get("pubkey"),
                created_at: seen_at,
            }),
            relay_id,
            seen_at,
            is_queued: row.get("is_queued"),
            is_legible: true,
        });
    }

    items.sort_by_key(|item| std::cmp::Reverse(item.seen_at));
    let mut end = items.len().min(PAGE_ITEMS);
    let mut legible_count = 0;
    for (index, item) in items.iter().enumerate().take(end) {
        if item.is_legible {
            legible_count += 1;
            if legible_count > PAGE_LEGIBLE_ITEMS {
                end = index;
                break;
            }
        }
    }
    let truncated = items.len() > end;
    items.truncate(end);

    Ok(ModerationPage { items, truncated })
}

//! The moderation feed admins review, the queue of its items waiting for review,
//! and the whitelist.

use crate::Core;
use caravel_billing::relays::Relay;
use caravel_operations::moderation::{BlobKey, EventKey, ModerationPage, commands, queries};
use caravel_util::error::{Error, Result};

/// The queued items, on relays that aren't whitelisted, newest first. Page back by
/// moving `until` to the last item's `seen_at`.
pub async fn list_unmoderated(core: &Core, until: Option<i64>) -> Result<ModerationPage> {
    queries::list_unmoderated(core.db.pool(), &core.config.admin_pubkeys, until).await
}

/// Every item up for review, queued or not, newest first. Page back by moving
/// `until` to the last item's `seen_at`.
pub async fn list_all(core: &Core, until: Option<i64>) -> Result<ModerationPage> {
    queries::list_all(core.db.pool(), &core.config.admin_pubkeys, until).await
}

/// Take events and blobs off the queue, for every admin, all of them or none.
pub async fn review(core: &Core, events: &[EventKey], blobs: &[BlobKey]) -> Result<()> {
    core.db
        .with_tx(async |conn| {
            commands::review_events(&mut *conn, events).await?;
            commands::review_blobs(&mut *conn, blobs).await?;
            Ok::<_, Error>(())
        })
        .await
}

/// The ids of the whitelisted relays, sorted.
pub async fn list_whitelist(core: &Core) -> Result<Vec<String>> {
    queries::list_whitelist(core.db.pool()).await
}

/// Put a relay on the whitelist, so its items skip the queue and Unmoderated.
pub async fn whitelist_relay(core: &Core, relay: &Relay) -> Result<()> {
    commands::whitelist_relay(core.db.pool(), &relay.id).await
}

/// Take a relay off the whitelist, returning what it queued to Unmoderated.
pub async fn unwhitelist_relay(core: &Core, relay: &Relay) -> Result<()> {
    commands::unwhitelist_relay(core.db.pool(), &relay.id).await
}

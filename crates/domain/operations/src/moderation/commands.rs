//! Queueing items for review as they arrive, taking reviewed items off the queue,
//! and keeping the whitelist.

use coracle_lib::events::Event;
use sqlx::PgExecutor;

use super::rules::{is_exempt, is_reviewable};
use super::{BlobKey, EventKey};
use caravel_billing::relays::Relay;
use caravel_util::config::Config;
use caravel_util::error::{Error, Result};

/// Queue an event the relay just stored at `seen_at` for review, unless the relay is
/// exempt or whitelisted, or the event runs the relay. An event already queued is
/// the replaced version's, which the cascade carried over to this one with the old
/// version's time, so it takes this one's.
pub async fn queue_event(
    db: impl PgExecutor<'_>,
    config: &Config,
    relay: &Relay,
    event: &Event,
    seen_at: i64,
) -> Result<()> {
    if is_exempt(relay, config) || !is_reviewable(relay, event) {
        return Ok(());
    }

    sqlx::query(
        "INSERT INTO queued_event (relay_id, event_id, seen_at)
         SELECT id, $2, $3 FROM relay WHERE id = $1 AND NOT whitelisted
         ON CONFLICT (relay_id, event_id) DO UPDATE SET seen_at = EXCLUDED.seen_at",
    )
    .bind(&relay.id)
    .bind(event.id.to_bytes().to_vec())
    .bind(seen_at)
    .execute(db)
    .await?;
    Ok(())
}

/// Queue a blob newly stored on a relay for review, unless the relay is exempt or
/// whitelisted.
pub async fn queue_blob(
    db: impl PgExecutor<'_>,
    config: &Config,
    relay: &Relay,
    sha256: &str,
) -> Result<()> {
    if is_exempt(relay, config) {
        return Ok(());
    }

    sqlx::query(
        "INSERT INTO queued_blob (relay_id, blob_sha256)
         SELECT id, $2 FROM relay WHERE id = $1 AND NOT whitelisted
         ON CONFLICT DO NOTHING",
    )
    .bind(&relay.id)
    .bind(sha256)
    .execute(db)
    .await?;
    Ok(())
}

/// Take the events `keys` name off the queue.
pub async fn review_events(db: impl PgExecutor<'_>, keys: &[EventKey]) -> Result<()> {
    let relay_ids: Vec<&str> = keys.iter().map(|key| key.relay_id.as_str()).collect();
    let ids = keys
        .iter()
        .map(|key| {
            caravel_relays::events::decode_id(&key.id)
                .map(|id| id.to_vec())
                .ok_or_else(|| Error::invalid("invalid-event-id", "invalid event id"))
        })
        .collect::<Result<Vec<Vec<u8>>>>()?;

    sqlx::query(
        "DELETE FROM queued_event q
         USING UNNEST($1::text[], $2::bytea[]) AS k (relay_id, event_id)
         WHERE q.relay_id = k.relay_id AND q.event_id = k.event_id",
    )
    .bind(relay_ids)
    .bind(ids)
    .execute(db)
    .await?;
    Ok(())
}

/// Take the blobs `keys` name off the queue.
pub async fn review_blobs(db: impl PgExecutor<'_>, keys: &[BlobKey]) -> Result<()> {
    let relay_ids: Vec<&str> = keys.iter().map(|key| key.relay_id.as_str()).collect();
    let sha256s: Vec<&str> = keys.iter().map(|key| key.sha256.as_str()).collect();

    sqlx::query(
        "DELETE FROM queued_blob q
         USING UNNEST($1::text[], $2::text[]) AS k (relay_id, blob_sha256)
         WHERE q.relay_id = k.relay_id AND q.blob_sha256 = k.blob_sha256",
    )
    .bind(relay_ids)
    .bind(sha256s)
    .execute(db)
    .await?;
    Ok(())
}

/// Put a relay on the whitelist, so what it stores skips the queue and Unmoderated
/// hides what it already queued.
pub async fn whitelist_relay(db: impl PgExecutor<'_>, relay_id: &str) -> Result<()> {
    sqlx::query("UPDATE relay SET whitelisted = true WHERE id = $1")
        .bind(relay_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Take a relay off the whitelist, returning what it queued to Unmoderated.
pub async fn unwhitelist_relay(db: impl PgExecutor<'_>, relay_id: &str) -> Result<()> {
    sqlx::query("UPDATE relay SET whitelisted = false WHERE id = $1")
        .bind(relay_id)
        .execute(db)
        .await?;
    Ok(())
}

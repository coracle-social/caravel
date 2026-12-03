//! Reading how each live relay is used. A relay's own events, such as the member
//! lists it publishes, aren't counted as activity.

use std::collections::HashMap;

use sqlx::PgPool;

use super::{DAY, RelayStats, window_days};
use caravel_util::error::Result;

/// Every live relay's figures, newest relay first, with its events counted by UTC
/// day from `since`, the start of a day, through the day `now` falls on.
pub async fn list_relay_stats(pool: &PgPool, since: i64, now: i64) -> Result<Vec<RelayStats>> {
    let days = window_days(since, now);

    let counts: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT e.relay_id, e.seen_at / $2 - $1 / $2, count(*)
         FROM event e JOIN relay r ON r.id = e.relay_id
         WHERE r.purged_at IS NULL AND e.seen_at >= $1
           AND e.pubkey <> decode(r.pubkey, 'hex')
         GROUP BY 1, 2",
    )
    .bind(since)
    .bind(DAY)
    .fetch_all(pool)
    .await?;

    let mut events: HashMap<String, Vec<i64>> = HashMap::new();
    for (relay_id, day, count) in counts {
        let by_day = events.entry(relay_id).or_insert_with(|| vec![0; days]);
        if let Some(slot) = usize::try_from(day)
            .ok()
            .and_then(|day| by_day.get_mut(day))
        {
            *slot = count;
        }
    }

    let relays: Vec<(String, i64, i64, Option<i64>)> = sqlx::query_as(
        "SELECT r.id,
           (SELECT count(*) FROM relay_member m WHERE m.relay_id = r.id),
           (SELECT COALESCE(sum(b.size), 0)::bigint FROM blob b WHERE b.relay_id = r.id),
           (SELECT max(e.created_at) FROM event e
             WHERE e.relay_id = r.id AND e.created_at <= $1
               AND e.pubkey <> decode(r.pubkey, 'hex'))
         FROM relay r WHERE r.purged_at IS NULL
         ORDER BY r.created_at DESC, r.id DESC",
    )
    .bind(now)
    .fetch_all(pool)
    .await?;

    Ok(relays
        .into_iter()
        .map(
            |(relay_id, members, storage_bytes, last_event_at)| RelayStats {
                events: events.remove(&relay_id).unwrap_or_else(|| vec![0; days]),
                relay_id,
                members,
                storage_bytes,
                last_event_at,
            },
        )
        .collect())
}

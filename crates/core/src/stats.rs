//! Figures on how each relay is used, for admins' overview of the platform.

use caravel_operations::stats::{RelayStats, queries, window_start};
use caravel_util::error::Result;

use crate::Core;

/// Each live relay's members, storage and newest event, and its events per UTC day
/// since `since`: a week by default, thirty days at most.
pub async fn relay_stats(core: &Core, since: Option<i64>) -> Result<Vec<RelayStats>> {
    let now = core.clock.now();
    queries::list_relay_stats(core.db.pool(), window_start(since, now), now).await
}

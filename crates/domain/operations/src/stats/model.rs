//! Figures on how each relay is used, for admins' overview of the platform.

use serde::Serialize;

/// Seconds in a UTC day, the unit events are counted in.
pub const DAY: i64 = 24 * 60 * 60;

/// Days a window covers when the caller doesn't say.
const DEFAULT_DAYS: i64 = 7;

/// The most days a window covers.
const MAX_DAYS: i64 = 30;

/// How a live relay is used: its members, its storage, its newest event, and its
/// events per UTC day of a window.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RelayStats {
    pub relay_id: String,
    pub members: i64,
    /// What the relay's blobs occupy.
    pub storage_bytes: i64,
    /// When the newest event was created, leaving out scheduled events and the relay's own.
    pub last_event_at: Option<i64>,
    /// Events the relay first stored on each UTC day of the window, oldest first,
    /// leaving out its own.
    pub events: Vec<i64>,
}

/// The start of the UTC day a window through `now` opens on: `since`'s day, but a
/// week when unset and thirty days at most.
pub fn window_start(since: Option<i64>, now: i64) -> i64 {
    let since = since
        .unwrap_or(now - (DEFAULT_DAYS - 1) * DAY)
        .clamp(now - (MAX_DAYS - 1) * DAY, now);
    since - since.rem_euclid(DAY)
}

/// How many UTC days a window from `since` through the day `now` falls on covers.
pub fn window_days(since: i64, now: i64) -> usize {
    (now.div_euclid(DAY) - since.div_euclid(DAY) + 1).max(0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 100 * DAY + 3600;

    #[test]
    fn a_window_defaults_to_seven_days() {
        let since = window_start(None, NOW);
        assert_eq!(since, 94 * DAY);
        assert_eq!(window_days(since, NOW), 7);
    }

    #[test]
    fn a_window_opens_at_the_start_of_a_day() {
        assert_eq!(window_start(Some(98 * DAY + 50), NOW), 98 * DAY);
    }

    #[test]
    fn a_window_covers_thirty_days_at_most() {
        let since = window_start(Some(0), NOW);
        assert_eq!(since, 71 * DAY);
        assert_eq!(window_days(since, NOW), 30);
    }

    #[test]
    fn a_window_never_opens_in_the_future() {
        assert_eq!(window_start(Some(NOW + 5 * DAY), NOW), 100 * DAY);
    }
}

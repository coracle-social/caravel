use serde::{Deserialize, Serialize};
use serde_json::Value;

use caravel_relays::media::Upload;

/// One reviewable item, with the relay it came from and when that relay first
/// stored it.
#[derive(Clone, Debug, Serialize)]
pub struct ModerationItem {
    pub relay_id: String,
    /// When the relay first stored this event, so the version that replaced a
    /// replaceable one is seen when it arrived.
    pub seen_at: i64,
    /// Whether the item waits in the queue for an admin's review. An event joins the
    /// queue when the relay stores it, as does each version that replaces it; an
    /// upload joins when its blob is new to the relay, so every owner's upload of
    /// that blob shares one place in it.
    pub is_queued: bool,
    /// Whether a person can read it on a card: an event as the moderation rules
    /// decide, an upload always.
    pub is_legible: bool,
    #[serde(flatten)]
    pub subject: Subject,
}

/// What is up for review.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "lowercase")]
pub enum Subject {
    /// An event, as NIP-01 JSON.
    Event(Value),
    Upload(Upload),
}

/// How a review names an event: its relay, and its id as hex, as in the item's
/// event JSON.
#[derive(Clone, Debug, Deserialize)]
pub struct EventKey {
    pub relay_id: String,
    pub id: String,
}

/// How a review names a blob: its relay and its hash.
#[derive(Clone, Debug, Deserialize)]
pub struct BlobKey {
    pub relay_id: String,
    pub sha256: String,
}

/// One page of the feed, and whether more items lay past it.
#[derive(Clone, Debug, Serialize)]
pub struct ModerationPage {
    pub items: Vec<ModerationItem>,
    pub truncated: bool,
}

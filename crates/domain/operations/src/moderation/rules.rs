//! Which items the feed holds and the queue takes in as they arrive, and which of
//! them a person can read.

use coracle_lib::events::Event;

use caravel_billing::relays::Relay;
use caravel_util::config::Config;
use caravel_util::nostr::encryption::is_encrypted;
use caravel_util::nostr::kinds;

/// Whether a relay is exempt from moderation: an admin owns it, so its items never
/// enter the feed.
pub fn is_exempt(relay: &Relay, config: &Config) -> bool {
    config.is_admin(&relay.tenant_pubkey)
}

/// The kinds that run a relay rather than say anything, which no review covers:
/// kinds no client reads, room moderation and join requests, and relay and room
/// lists.
pub fn unreviewable_kinds() -> impl Iterator<Item = u16> {
    caravel_relays::policy::UNREADABLE_KINDS
        .into_iter()
        .chain(kinds::rooms::PUT_USER..=kinds::rooms::LEAVE_REQUEST)
        .chain([kinds::RELAY_LIST, kinds::ROOM_LIST])
}

/// Whether an event is up for review, leaving out what runs a relay: what the relay
/// signs, and the unreviewable kinds.
pub fn is_reviewable(relay: &Relay, event: &Event) -> bool {
    !unreviewable_kinds().any(|kind| kind == event.kind) && event.pubkey.to_hex() != relay.pubkey
}

/// Whether a person can read an event on a card. Reactions, reposts, reports, follow
/// lists, pictures, videos and files carry their meaning in their tags, so they always
/// can; app data never can; any other event can when its content is plain text,
/// neither empty nor encrypted.
pub fn is_legible(kind: u16, content: &str) -> bool {
    use kinds::*;
    match kind {
        FOLLOW_LIST | REPOST | GENERIC_REPOST | REACTION | PICTURE | VIDEO | SHORT_VIDEO
        | FILE_METADATA | REPORT => true,
        APP_DATA => false,
        _ => !content.trim().is_empty() && !is_encrypted(content),
    }
}

#[cfg(test)]
mod tests {
    use coracle_lib::keys::SecretKey;

    use super::*;

    #[test]
    fn events_that_mean_their_tags_are_legible_without_content() {
        assert!(is_legible(kinds::REACTION, ""));
        assert!(is_legible(kinds::REPORT, ""));
    }

    #[test]
    fn app_data_is_illegible() {
        assert!(!is_legible(kinds::APP_DATA, r#"{"theme":"dark"}"#));
    }

    #[test]
    fn a_note_is_legible_only_with_plain_content() {
        let sender = SecretKey::generate();
        let recipient = SecretKey::generate().public_key();
        let payload = sender.nip44_encrypt(&recipient, "hello").unwrap();
        assert!(!is_legible(1, ""));
        assert!(!is_legible(1, " \n\t"));
        assert!(!is_legible(1, &payload));
        assert!(is_legible(1, "hello"));
    }
}

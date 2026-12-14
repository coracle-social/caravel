//! Nostr: the workspace's keys, a client for other people's relays, the event kinds
//! that carry a meaning here, and recognizing encrypted content.

pub mod client;
pub mod encryption;
pub mod keys;
pub mod kinds;

pub use client::Client;
pub use keys::{Key, generate_keypair};

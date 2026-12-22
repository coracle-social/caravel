//! The moderation feed, ported from zooid's API tests: events and uploads on relays
//! whoever owns them, newest first, each queued as it arrives until an admin reviews
//! it. A whitelisted relay's items skip the queue, and its queued items stay out of
//! Unmoderated. The feed reads every relay, so each test reads up to its own time
//! and looks only at its own relays.

mod common;

use anyhow::Result;
use bytes::Bytes;
use caravel_billing::relays::Relay;
use caravel_core::testing::sign_event;
use caravel_core::{Core, media, moderation, testing, transfer};
use caravel_operations::moderation::{BlobKey, EventKey, ModerationItem, ModerationPage, Subject};
use caravel_util::nostr::kinds;
use common::*;
use coracle_lib::events::Event;
use coracle_lib::keys::SecretKey;

async fn save(core: &Core, relay: &Relay, events: &[Event]) -> Result<()> {
    for event in events {
        caravel_core::ingest::store(core, relay, &core.relay_key(relay)?, false, event).await?;
    }
    Ok(())
}

async fn upload(core: &Core, relay: &Relay, sha256: &str, pubkey: &str) -> Result<()> {
    media::keep_upload(
        core,
        relay,
        sha256,
        "image/png",
        pubkey,
        Bytes::from_static(b"bytes"),
    )
    .await?;
    Ok(())
}

/// The page's items from one relay.
fn filter_relay<'a>(page: &'a ModerationPage, relay: &Relay) -> Vec<&'a ModerationItem> {
    page.items
        .iter()
        .filter(|item| item.relay_id == relay.id)
        .collect()
}

fn list_seen_at(items: &[&ModerationItem]) -> Vec<i64> {
    items.iter().map(|item| item.seen_at).collect()
}

#[tokio::test]
async fn the_feed_holds_events_and_uploads_newest_first() -> Result<()> {
    let core = core().await;
    let start = day(2030, 1, 1);
    let author = SecretKey::generate();

    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    travel(&core, start);
    let note = sign_event(&author, 1, "note", &[], start);
    let join = sign_event(&author, kinds::RELAY_JOIN, "", &[], start);
    save(&core, &relay, &[note.clone(), join]).await?;

    travel(&core, start + 10);
    upload(&core, &relay, "abc", &author.public_key().to_hex()).await?;

    let page = moderation::list_unmoderated(&core, Some(start + 10)).await?;
    let items = filter_relay(&page, &relay);
    assert_eq!(list_seen_at(&items), vec![start + 10, start]);
    assert!(items.iter().all(|item| item.is_queued));

    let Subject::Upload(upload) = &items[0].subject else {
        panic!("expected an upload first");
    };
    assert_eq!(upload.sha256, "abc");
    assert_eq!(
        upload.url,
        format!("https://{}/abc", relay.canonical_host())
    );
    let Subject::Event(event) = &items[1].subject else {
        panic!("expected an event second");
    };
    assert_eq!(event["id"], note.id.to_hex());

    let all = moderation::list_all(&core, Some(start + 10)).await?;
    assert_eq!(
        list_seen_at(&filter_relay(&all, &relay)),
        vec![start + 10, start]
    );
    Ok(())
}

/// An admin's own relay is reviewed like any other until it is whitelisted.
#[tokio::test]
async fn the_feed_holds_items_on_relays_admins_own() -> Result<()> {
    let core = core().await;
    let start = day(2031, 6, 1);
    let author = SecretKey::generate();
    testing::insert_tenant(&core, &admin_pubkey(&core)).await;
    let relay = create_relay(&core, &admin_pubkey(&core), "free").await?;

    travel(&core, start);
    save(&core, &relay, &[sign_event(&author, 1, "note", &[], start)]).await?;
    upload(&core, &relay, "def", &author.public_key().to_hex()).await?;

    let page = moderation::list_unmoderated(&core, Some(start)).await?;
    assert_eq!(filter_relay(&page, &relay).len(), 2);
    let all = moderation::list_all(&core, Some(start)).await?;
    assert_eq!(filter_relay(&all, &relay).len(), 2);
    Ok(())
}

/// A scheduled event is reviewed where the relay saw it, not pinned to the top
/// of the feed by its date.
#[tokio::test]
async fn a_scheduled_event_is_seen_when_it_arrived() -> Result<()> {
    let core = core().await;
    let start = day(2034, 1, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    travel(&core, start);
    let scheduled = sign_event(&author, 1, "ahead", &[], start + 3600);
    save(&core, &relay, std::slice::from_ref(&scheduled)).await?;

    travel(&core, start + 10);
    save(
        &core,
        &relay,
        &[sign_event(&author, 1, "now", &[], start + 10)],
    )
    .await?;

    let page = moderation::list_unmoderated(&core, Some(start + 10)).await?;
    let items = filter_relay(&page, &relay);
    assert_eq!(list_seen_at(&items), vec![start + 10, start]);

    let Subject::Event(event) = &items[1].subject else {
        panic!("expected the scheduled event second");
    };
    assert_eq!(event["id"], scheduled.id.to_hex());
    assert_eq!(event["created_at"], start + 3600);
    Ok(())
}

/// Seen once per event id: republishing an event keeps its first time, while the
/// newer version that replaces it is seen when that version arrived.
#[tokio::test]
async fn an_event_is_seen_once_and_a_replacement_is_seen_as_it_arrives() -> Result<()> {
    let core = core().await;
    let start = day(2031, 6, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    // A profile, which is replaceable, published and then published again.
    travel(&core, start);
    let first = sign_event(&author, 0, "before", &[], start);
    save(&core, &relay, std::slice::from_ref(&first)).await?;
    travel(&core, start + 60);
    save(&core, &relay, std::slice::from_ref(&first)).await?;

    let page = moderation::list_unmoderated(&core, Some(start + 60)).await?;
    assert_eq!(list_seen_at(&filter_relay(&page, &relay)), vec![start]);

    // The version that replaces it is a new event, seen when it arrived.
    travel(&core, start + 3600);
    save(
        &core,
        &relay,
        &[sign_event(&author, 0, "after", &[], start + 3600)],
    )
    .await?;
    let page = moderation::list_unmoderated(&core, Some(start + 3600)).await?;
    let items = filter_relay(&page, &relay);
    assert_eq!(list_seen_at(&items), vec![start + 3600]);
    let Subject::Event(event) = &items[0].subject else {
        panic!("expected an event");
    };
    assert_eq!(event["content"], "after");
    Ok(())
}

#[tokio::test]
async fn until_is_inclusive() -> Result<()> {
    let core = core().await;
    let start = day(2031, 1, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    for offset in 0..3 {
        travel(&core, start + offset);
        save(
            &core,
            &relay,
            &[sign_event(&author, 1, &offset.to_string(), &[], start)],
        )
        .await?;
    }

    let page = moderation::list_unmoderated(&core, Some(start + 1)).await?;
    assert_eq!(
        list_seen_at(&filter_relay(&page, &relay)),
        vec![start + 1, start]
    );
    Ok(())
}

#[tokio::test]
async fn a_full_page_says_it_was_truncated() -> Result<()> {
    let core = core().await;
    let start = day(2032, 1, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    travel(&core, start);
    let notes: Vec<Event> = (0..1001)
        .map(|i| sign_event(&author, 1, &i.to_string(), &[], start))
        .collect();
    save(&core, &relay, &notes).await?;

    let page = moderation::list_unmoderated(&core, Some(start)).await?;
    assert_eq!(page.items.len(), 1000);
    assert!(page.truncated);
    Ok(())
}

/// Illegible events don't crowd legible items out of a page: it holds a thousand
/// legible items and the illegible events among them.
#[tokio::test]
async fn a_page_counts_only_legible_items() -> Result<()> {
    let core = core().await;
    let start = day(2041, 1, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    travel(&core, start);
    let older: Vec<Event> = (0..500)
        .map(|i| sign_event(&author, 1, &i.to_string(), &[], start))
        .collect();
    save(&core, &relay, &older).await?;
    travel(&core, start + 1);
    let empty: Vec<Event> = (0..10)
        .map(|i| sign_event(&author, 1, "", &[], start - i))
        .collect();
    save(&core, &relay, &empty).await?;
    travel(&core, start + 2);
    let newer: Vec<Event> = (0..501)
        .map(|i| sign_event(&author, 1, &i.to_string(), &[], start + 2))
        .collect();
    save(&core, &relay, &newer).await?;

    let page = moderation::list_unmoderated(&core, Some(start + 2)).await?;
    assert_eq!(page.items.len(), 1010);
    assert!(page.truncated);
    assert_eq!(
        page.items.iter().filter(|item| item.is_legible).count(),
        1000
    );
    assert!(
        page.items
            .iter()
            .filter(|item| item.seen_at == start + 1)
            .all(|item| !item.is_legible)
    );
    Ok(())
}

/// A long run of illegible events still ends a page.
#[tokio::test]
async fn a_page_ends_after_five_thousand_items() -> Result<()> {
    let core = core().await;
    let start = day(2042, 1, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    travel(&core, start);
    let mut dump = String::new();
    for i in 0..5001 {
        let note = sign_event(&author, 1, "", &[], start - i);
        dump += &format!("{}\n", serde_json::to_string(&note)?);
    }
    let body = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(dump))]);
    transfer::import_events(&core, &relay, body).await?;

    let page = moderation::list_unmoderated(&core, Some(start)).await?;
    assert_eq!(page.items.len(), 5000);
    assert!(page.truncated);
    assert!(page.items.iter().all(|item| !item.is_legible));
    Ok(())
}

#[tokio::test]
async fn the_feed_leaves_out_what_runs_the_relay() -> Result<()> {
    let core = core().await;
    let start = day(2033, 1, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;
    let key = core.relay_key(&relay)?;

    travel(&core, start);
    let note = sign_event(&author, 1, "note", &[], start);
    let room_tag = vec!["d".to_string(), "lobby".to_string()];
    save(
        &core,
        &relay,
        &[
            note.clone(),
            key.sign(kinds::rooms::METADATA, vec![room_tag], "", start),
            key.sign(kinds::RELAY_ROLE, vec![], "", start),
            sign_event(
                &author,
                kinds::rooms::JOIN_REQUEST,
                "",
                &[&["h", "lobby"]],
                start,
            ),
            sign_event(&author, kinds::RELAY_LIST, "", &[], start),
            sign_event(&author, kinds::ROOM_LIST, "", &[], start),
        ],
    )
    .await?;

    let list_ids = |page: &ModerationPage| -> Vec<String> {
        filter_relay(page, &relay)
            .iter()
            .filter_map(|item| match &item.subject {
                Subject::Event(event) => event["id"].as_str().map(String::from),
                Subject::Upload(_) => None,
            })
            .collect()
    };
    let all = moderation::list_all(&core, Some(start)).await?;
    assert_eq!(list_ids(&all), vec![note.id.to_hex()]);
    let page = moderation::list_unmoderated(&core, Some(start)).await?;
    assert_eq!(list_ids(&page), vec![note.id.to_hex()]);
    Ok(())
}

/// Any admin's review takes an item out of Unmoderated, and a blob's review covers
/// every owner's upload of it, including one that comes after.
#[tokio::test]
async fn reviewed_items_leave_unmoderated_and_stay_in_all() -> Result<()> {
    let core = core().await;
    let start = day(2035, 1, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    travel(&core, start);
    let note = sign_event(&author, 1, "note", &[], start);
    save(&core, &relay, std::slice::from_ref(&note)).await?;
    travel(&core, start + 10);
    upload(&core, &relay, "abc", "alice").await?;
    upload(&core, &relay, "abc", "bob").await?;

    let page = moderation::list_unmoderated(&core, Some(start + 10)).await?;
    assert_eq!(
        list_seen_at(&filter_relay(&page, &relay)),
        vec![start + 10, start + 10, start]
    );

    travel(&core, start + 20);
    moderation::review(
        &core,
        &[EventKey {
            relay_id: relay.id.clone(),
            id: note.id.to_hex(),
        }],
        &[BlobKey {
            relay_id: relay.id.clone(),
            sha256: "abc".to_string(),
        }],
    )
    .await?;
    upload(&core, &relay, "abc", "carol").await?;

    let page = moderation::list_unmoderated(&core, Some(start + 20)).await?;
    assert!(filter_relay(&page, &relay).is_empty());
    let all = moderation::list_all(&core, Some(start + 20)).await?;
    let items = filter_relay(&all, &relay);
    assert_eq!(
        list_seen_at(&items),
        vec![start + 20, start + 10, start + 10, start]
    );
    assert!(items.iter().all(|item| !item.is_queued));
    Ok(())
}

#[tokio::test]
async fn a_newer_version_of_a_reviewed_event_is_unmoderated() -> Result<()> {
    let core = core().await;
    let start = day(2036, 1, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    travel(&core, start);
    let first = sign_event(&author, 0, "before", &[], start);
    save(&core, &relay, std::slice::from_ref(&first)).await?;
    moderation::review(
        &core,
        &[EventKey {
            relay_id: relay.id.clone(),
            id: first.id.to_hex(),
        }],
        &[],
    )
    .await?;
    let page = moderation::list_unmoderated(&core, Some(start)).await?;
    assert!(filter_relay(&page, &relay).is_empty());

    travel(&core, start + 60);
    let second = sign_event(&author, 0, "after", &[], start + 60);
    save(&core, &relay, std::slice::from_ref(&second)).await?;

    let page = moderation::list_unmoderated(&core, Some(start + 60)).await?;
    let items = filter_relay(&page, &relay);
    assert_eq!(list_seen_at(&items), vec![start + 60]);
    let Subject::Event(event) = &items[0].subject else {
        panic!("expected an event");
    };
    assert_eq!(event["id"], second.id.to_hex());
    Ok(())
}

#[tokio::test]
async fn imported_events_are_unmoderated() -> Result<()> {
    let core = core().await;
    let start = day(2037, 1, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    travel(&core, start);
    let note = sign_event(&author, 1, "carried over", &[], start - 3600);
    let dump = format!("{}\n", serde_json::to_string(&note)?);
    let body = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(dump))]);
    transfer::import_events(&core, &relay, body).await?;

    let page = moderation::list_unmoderated(&core, Some(start)).await?;
    let items = filter_relay(&page, &relay);
    assert_eq!(list_seen_at(&items), vec![start]);
    let Subject::Event(event) = &items[0].subject else {
        panic!("expected an event");
    };
    assert_eq!(event["id"], note.id.to_hex());
    Ok(())
}

/// What a whitelisted relay stores skips the queue for good, while what it queued
/// before is hidden from Unmoderated until it leaves the whitelist.
#[tokio::test]
async fn a_whitelisted_relays_items_skip_unmoderated_and_stay_in_all() -> Result<()> {
    let core = core().await;
    let start = day(2038, 1, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let trusted = create_relay(&core, &tenant, "free").await?;
    let other = create_relay(&core, &tenant, "free").await?;

    travel(&core, start);
    save(
        &core,
        &trusted,
        &[sign_event(&author, 1, "trusted", &[], start)],
    )
    .await?;
    save(
        &core,
        &other,
        &[sign_event(&author, 1, "other", &[], start)],
    )
    .await?;
    upload(&core, &trusted, "abc", &author.public_key().to_hex()).await?;

    moderation::whitelist_relay(&core, &trusted).await?;
    travel(&core, start + 10);
    save(
        &core,
        &trusted,
        &[sign_event(&author, 1, "while trusted", &[], start + 10)],
    )
    .await?;
    upload(&core, &trusted, "def", &author.public_key().to_hex()).await?;

    let page = moderation::list_unmoderated(&core, Some(start + 10)).await?;
    assert!(filter_relay(&page, &trusted).is_empty());
    assert_eq!(list_seen_at(&filter_relay(&page, &other)), vec![start]);
    let all = moderation::list_all(&core, Some(start + 10)).await?;
    let items = filter_relay(&all, &trusted);
    assert_eq!(
        list_seen_at(&items),
        vec![start + 10, start + 10, start, start]
    );
    assert_eq!(
        items.iter().map(|item| item.is_queued).collect::<Vec<_>>(),
        vec![false, false, true, true]
    );
    assert!(
        moderation::list_whitelist(&core)
            .await?
            .contains(&trusted.id)
    );

    moderation::unwhitelist_relay(&core, &trusted).await?;
    let page = moderation::list_unmoderated(&core, Some(start + 10)).await?;
    assert_eq!(
        list_seen_at(&filter_relay(&page, &trusted)),
        vec![start, start]
    );
    assert!(
        !moderation::list_whitelist(&core)
            .await?
            .contains(&trusted.id)
    );
    Ok(())
}

/// A queued event replaced while its relay is whitelisted keeps its place in the
/// queue, so the newer version returns to Unmoderated with the relay, at the time
/// the old version was queued.
#[tokio::test]
async fn a_queued_event_replaced_on_a_whitelisted_relay_stays_queued() -> Result<()> {
    let core = core().await;
    let start = day(2039, 1, 1);
    let author = SecretKey::generate();
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    travel(&core, start);
    save(
        &core,
        &relay,
        &[sign_event(&author, 0, "before", &[], start)],
    )
    .await?;
    moderation::whitelist_relay(&core, &relay).await?;

    travel(&core, start + 60);
    let second = sign_event(&author, 0, "after", &[], start + 60);
    save(&core, &relay, std::slice::from_ref(&second)).await?;

    let page = moderation::list_unmoderated(&core, Some(start + 60)).await?;
    assert!(filter_relay(&page, &relay).is_empty());

    moderation::unwhitelist_relay(&core, &relay).await?;
    let page = moderation::list_unmoderated(&core, Some(start + 60)).await?;
    let items = filter_relay(&page, &relay);
    assert_eq!(list_seen_at(&items), vec![start]);
    let Subject::Event(event) = &items[0].subject else {
        panic!("expected an event");
    };
    assert_eq!(event["id"], second.id.to_hex());
    Ok(())
}

/// A blob its last owner deleted is gone from the relay, so uploading it again
/// brings it back new and queues it, though it was reviewed before.
#[tokio::test]
async fn a_blob_uploaded_again_after_its_last_owner_deleted_it_rejoins_the_queue() -> Result<()> {
    let core = core().await;
    let start = day(2040, 1, 1);
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, "free").await?;

    travel(&core, start);
    upload(&core, &relay, "abc", "alice").await?;
    moderation::review(
        &core,
        &[],
        &[BlobKey {
            relay_id: relay.id.clone(),
            sha256: "abc".to_string(),
        }],
    )
    .await?;
    media::delete_upload(&core, &relay.id, "abc", "alice").await?;

    travel(&core, start + 10);
    upload(&core, &relay, "abc", "bob").await?;

    let page = moderation::list_unmoderated(&core, Some(start + 10)).await?;
    let items = filter_relay(&page, &relay);
    assert_eq!(list_seen_at(&items), vec![start + 10]);
    let Subject::Upload(upload) = &items[0].subject else {
        panic!("expected an upload");
    };
    assert_eq!(upload.pubkey, "bob");
    Ok(())
}

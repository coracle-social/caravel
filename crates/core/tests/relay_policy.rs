//! A relay's rules, ported from zooid's instance tests: who may write, who may
//! subscribe, who may see which event, and who gets signatures.

use caravel_core::testing::sign_event;
use caravel_relays::events::EventGroup;
use caravel_relays::policy::{EventFacts, Refusal, RelaySnapshot, RoomSnapshot};
use caravel_util::nostr::kinds;
use caravel_util::nostr::kinds::rooms as room_kinds;
use caravel_util::urls::url_host;
use coracle_lib::keys::{PublicKey, SecretKey};

const NOW: i64 = 1_800_000_000;

struct Fixture {
    snapshot: RelaySnapshot,
    owner: SecretKey,
    relay: SecretKey,
    member: SecretKey,
    stranger: SecretKey,
}

fn fixture() -> Fixture {
    let owner = SecretKey::generate();
    let relay = SecretKey::generate();
    let member = SecretKey::generate();
    let stranger = SecretKey::generate();

    let snapshot = RelaySnapshot {
        members: [member.public_key()].into_iter().collect(),
        ..RelaySnapshot::new("test".to_string(), relay.public_key(), owner.public_key())
    };

    Fixture {
        snapshot,
        owner,
        relay,
        member,
        stranger,
    }
}

fn facts(kind: u16, pubkey: PublicKey) -> EventFacts<'static> {
    EventFacts {
        kind,
        pubkey,
        room: None,
        created_at: Some(NOW),
        tag_values: Some(&[]),
    }
}

#[test]
fn members_and_managers_may_write_and_strangers_may_not() {
    let f = fixture();

    for author in [&f.owner, &f.member] {
        let event = sign_event(author, 1, "hi", &[], NOW);
        assert_eq!(
            f.snapshot.admit_write(&event, &[author.public_key()], NOW),
            Ok(())
        );
    }

    let event = sign_event(&f.stranger, 1, "hi", &[], NOW);
    assert_eq!(
        f.snapshot
            .admit_write(&event, &[f.stranger.public_key()], NOW),
        Err(Refusal::restricted("you are not a member of this relay"))
    );

    let open = RelaySnapshot {
        public_write: true,
        ..f.snapshot.clone()
    };
    assert_eq!(
        open.admit_write(&event, &[f.stranger.public_key()], NOW),
        Ok(())
    );
}

#[test]
fn writing_needs_authentication_as_the_author() {
    let f = fixture();
    let event = sign_event(&f.member, 1, "hi", &[], NOW);

    assert_eq!(
        f.snapshot.admit_write(&event, &[], NOW),
        Err(Refusal::AuthRequired(
            "authentication is required for access"
        ))
    );
    assert_eq!(
        f.snapshot.admit_write(&event, &[f.owner.public_key()], NOW),
        Err(Refusal::restricted(
            "you cannot publish events on behalf of others"
        ))
    );

    // The relay's own events may be delivered by anyone authenticated.
    let relay_event = sign_event(&f.relay, 1, "from the relay", &[], NOW);
    assert_eq!(
        f.snapshot
            .admit_write(&relay_event, &[f.member.public_key()], NOW),
        Ok(())
    );
}

#[test]
fn a_gift_wrap_or_zap_for_a_member_needs_no_authentication() {
    let f = fixture();
    let member = f.member.public_key();

    for kind in [kinds::GIFT_WRAP, kinds::EPHEMERAL_GIFT_WRAP] {
        let wrap = sign_event(
            &f.stranger,
            kind,
            "sealed",
            &[&["p", &member.to_hex()]],
            NOW,
        );
        assert_eq!(f.snapshot.admit_write(&wrap, &[], NOW), Ok(()), "{kind}");
    }

    let zap = sign_event(
        &f.stranger,
        kinds::ZAP_RECEIPT,
        "",
        &[&["p", &member.to_hex()]],
        NOW,
    );
    assert_eq!(f.snapshot.admit_write(&zap, &[], NOW), Ok(()));

    let elsewhere = sign_event(
        &f.stranger,
        kinds::GIFT_WRAP,
        "sealed",
        &[&["p", &f.stranger.public_key().to_hex()]],
        NOW,
    );
    assert!(f.snapshot.admit_write(&elsewhere, &[], NOW).is_err());
}

#[test]
fn a_scheduled_event_is_taken_only_from_its_authenticated_author() {
    let f = fixture();
    let author = [f.member.public_key()];

    let edge = sign_event(&f.member, 1, "", &[], NOW + 30);
    assert_eq!(f.snapshot.admit_write(&edge, &author, NOW), Ok(()));

    let scheduled = sign_event(&f.member, 1, "", &[], NOW + 31);
    assert_eq!(
        f.snapshot.admit_write(&scheduled, &author, NOW),
        Ok(()),
        "its author may date it as far ahead as they like"
    );
    assert_eq!(
        f.snapshot.admit_write(&scheduled, &[], NOW),
        Err(Refusal::AuthRequired(
            "a scheduled event must be published by its author"
        ))
    );
    assert_eq!(
        f.snapshot
            .admit_write(&scheduled, &[f.owner.public_key()], NOW),
        Err(Refusal::restricted(
            "a scheduled event must be published by its author"
        ))
    );
}

#[test]
fn only_kinds_the_relay_publishes_later_can_be_scheduled() {
    let f = fixture();
    let author = [f.member.public_key()];
    let ahead = NOW + 31;

    // A regular or addressable event schedules: it keeps only its own slot.
    let message = sign_event(&f.member, 1, "", &[], ahead);
    assert_eq!(f.snapshot.admit_write(&message, &author, NOW), Ok(()));

    let article = sign_event(&f.member, 30023, "", &[&["d", "next-week"]], ahead);
    assert_eq!(f.snapshot.admit_write(&article, &author, NOW), Ok(()));

    for kind in [
        0, // plain replaceable, so it would take over its slot before its time
        10002,
        20001, // ephemeral, so the relay never publishes it at all
        kinds::DELETION,
        kinds::VANISH,
        room_kinds::METADATA,
        room_kinds::PUT_USER,
        room_kinds::JOIN_REQUEST,
    ] {
        let event = sign_event(&f.member, kind, "", &[&["h", "open"]], ahead);
        assert_eq!(
            f.snapshot.admit_write(&event, &author, NOW),
            Err(Refusal::invalid("this event's kind cannot be scheduled")),
            "kind {kind}"
        );
    }
}

#[test]
fn a_scheduled_event_is_seen_by_its_author_until_its_time() {
    let f = fixture();
    let snapshot = RelaySnapshot {
        anonymous_read: true,
        ..f.snapshot.clone()
    };
    let (owner, member) = (f.owner.public_key(), f.member.public_key());
    let scheduled = EventFacts {
        created_at: Some(NOW + 60),
        ..facts(1, member)
    };

    assert!(snapshot.can_receive(Some(&member), scheduled, NOW));
    assert!(!snapshot.can_receive(Some(&owner), scheduled, NOW));
    assert!(!snapshot.can_receive(None, scheduled, NOW));

    assert!(snapshot.can_receive(Some(&owner), scheduled, NOW + 60));
    assert!(snapshot.can_receive(None, scheduled, NOW + 60));
}

#[test]
fn kinds_the_relay_writes_itself_are_refused() {
    let f = fixture();
    for kind in [
        kinds::RELAY_ADD_MEMBER,
        kinds::RELAY_REMOVE_MEMBER,
        kinds::RELAY_MEMBERS,
        kinds::RELAY_ROLE,
        kinds::BLOSSOM_AUTH,
    ] {
        let event = sign_event(&f.owner, kind, "", &[], NOW);
        assert_eq!(
            f.snapshot.admit_write(&event, &[f.owner.public_key()], NOW),
            Err(Refusal::invalid("this event's kind is not accepted")),
            "kind {kind}"
        );
    }
}

#[test]
fn banned_authors_and_events_are_blocked() {
    let mut f = fixture();
    let event = sign_event(&f.member, 1, "", &[], NOW);
    let author = [f.member.public_key()];

    f.snapshot.banned_events.insert(event.id.to_hex());
    assert_eq!(
        f.snapshot.admit_write(&event, &author, NOW),
        Err(Refusal::blocked(
            "this event has been banned from this relay"
        ))
    );

    f.snapshot.banned_events.clear();
    f.snapshot.banned_pubkeys.insert(f.member.public_key());
    assert_eq!(
        f.snapshot.admit_write(&event, &author, NOW),
        Err(Refusal::blocked(
            "event author has been banned from this relay"
        ))
    );
}

#[test]
fn a_protected_event_is_published_only_by_its_authenticated_author() {
    let f = fixture();
    let event = sign_event(&f.member, 1, "", &[&["-"]], NOW);

    assert!(matches!(
        f.snapshot.admit_write(&event, &[], NOW),
        Err(Refusal::AuthRequired(_))
    ));
    assert_eq!(
        f.snapshot.admit_write(&event, &[f.owner.public_key()], NOW),
        Err(Refusal::blocked("must be published by event author"))
    );
    assert_eq!(
        f.snapshot
            .admit_write(&event, &[f.member.public_key()], NOW),
        Ok(())
    );

    let repost = sign_event(
        &f.member,
        kinds::REPOST,
        &serde_json::to_string(&event).unwrap(),
        &[],
        NOW,
    );
    assert_eq!(
        f.snapshot
            .admit_write(&repost, &[f.member.public_key()], NOW),
        Err(Refusal::blocked("can't repost nip70 protected"))
    );
}

#[test]
fn reading_needs_authentication_unless_anonymous_reads_are_on() {
    let f = fixture();
    assert!(matches!(
        f.snapshot.admit_req(&[]),
        Err(Refusal::AuthRequired(_))
    ));

    let anonymous = RelaySnapshot {
        anonymous_read: true,
        ..f.snapshot.clone()
    };
    assert_eq!(anonymous.admit_req(&[]), Ok(()));
    let note = facts(1, f.snapshot.tenant_pubkey);
    assert!(anonymous.can_receive(None, note, NOW));
    assert!(!f.snapshot.can_receive(None, note, NOW));
}

#[test]
fn a_gift_wrap_goes_only_to_the_recipients_it_names() {
    let f = fixture();
    let anonymous = RelaySnapshot {
        anonymous_read: true,
        ..f.snapshot.clone()
    };
    let (owner, member) = (f.owner.public_key(), f.member.public_key());
    let addressed = [format!("p:{}", member.to_hex())];

    for kind in kinds::GIFT_WRAPS {
        let wrap = EventFacts {
            tag_values: Some(&addressed),
            ..facts(kind, f.stranger.public_key())
        };

        assert!(anonymous.can_receive(Some(&member), wrap, NOW), "{kind}");
        assert!(
            !anonymous.can_receive(Some(&owner), wrap, NOW),
            "a manager is not a recipient: {kind}"
        );
        assert!(!anonymous.can_receive(None, wrap, NOW), "{kind}");
        assert!(
            anonymous.can_any_receive(&[owner, member], wrap, NOW),
            "{kind}"
        );
    }
}

#[test]
fn a_private_relay_is_read_only_by_its_members() {
    let f = fixture();
    assert_eq!(f.snapshot.admit_req(&[f.member.public_key()]), Ok(()));
    assert_eq!(
        f.snapshot.admit_req(&[f.stranger.public_key()]),
        Err(Refusal::restricted("you are not a member of this relay"))
    );
    // One proven member is enough for a connection holding several keys.
    assert_eq!(
        f.snapshot
            .admit_req(&[f.stranger.public_key(), f.member.public_key()]),
        Ok(())
    );

    let public = RelaySnapshot {
        public_read: true,
        banned_pubkeys: [f.stranger.public_key()].into_iter().collect(),
        ..f.snapshot.clone()
    };
    assert_eq!(public.admit_req(&[f.member.public_key()]), Ok(()));
    assert_eq!(public.admit_req(&[pubkey_of_nobody()]), Ok(()));
    assert_eq!(
        public.admit_req(&[f.stranger.public_key()]),
        Err(Refusal::blocked("you have been banned from this relay"))
    );
}

fn pubkey_of_nobody() -> PublicKey {
    SecretKey::generate().public_key()
}

/// A snapshot holding an open, a private, a hidden and a restricted room, each with
/// `member` in it, and a closed one `member` was invited to with a code.
fn rooms_fixture(f: &Fixture) -> RelaySnapshot {
    let member = f.member.public_key();
    let room = |hidden, private, closed| RoomSnapshot {
        hidden,
        private,
        closed,
        members: [member].into_iter().collect(),
        invites: ["sesame".to_string()].into_iter().collect(),
        ..Default::default()
    };
    let mut snapshot = RelaySnapshot {
        groups_enabled: true,
        anonymous_read: true,
        ..f.snapshot.clone()
    };
    snapshot
        .rooms
        .insert("open".into(), room(false, false, false));
    snapshot
        .rooms
        .insert("private".into(), room(false, true, false));
    snapshot
        .rooms
        .insert("hidden".into(), room(true, false, false));
    snapshot
        .rooms
        .insert("closed".into(), room(false, false, true));
    snapshot.rooms.insert(
        "restricted".into(),
        RoomSnapshot {
            restricted: true,
            ..room(false, false, false)
        },
    );
    snapshot
}

fn in_room<'a>(kind: u16, pubkey: PublicKey, room: &'a str) -> EventFacts<'a> {
    EventFacts {
        kind,
        pubkey,
        room: Some(room),
        created_at: Some(NOW),
        tag_values: Some(&[]),
    }
}

#[test]
fn rooms_decide_who_sees_their_events() {
    let f = fixture();
    let snapshot = rooms_fixture(&f);
    let (owner, member) = (f.owner.public_key(), f.member.public_key());
    let outsider = pubkey_of_nobody();
    let readers = |event: EventFacts<'_>| {
        [
            snapshot.can_receive(Some(&owner), event, NOW),
            snapshot.can_receive(Some(&member), event, NOW),
            snapshot.can_receive(Some(&outsider), event, NOW),
            snapshot.can_receive(None, event, NOW),
        ]
    };

    // Owner, member, outsider and anonymous reader, in that order.
    assert_eq!(readers(in_room(9, member, "open")), [true; 4]);
    assert_eq!(
        readers(in_room(9, member, "private")),
        [true, true, false, false]
    );
    assert_eq!(
        readers(in_room(room_kinds::METADATA, owner, "private")),
        [true; 4],
        "a private room shows outsiders its metadata"
    );
    assert_eq!(
        readers(in_room(room_kinds::MEMBERS, owner, "private")),
        [true, true, false, false]
    );
    assert_eq!(
        readers(in_room(room_kinds::METADATA, owner, "hidden")),
        [true, true, false, false],
        "a hidden room shows outsiders nothing"
    );
    assert_eq!(
        readers(in_room(9, member, "hidden")),
        [true, true, false, false]
    );

    // A room nobody created shows outsiders only its deletion.
    assert_eq!(
        readers(in_room(9, member, "ghost")),
        [true, false, false, false]
    );
    assert_eq!(
        readers(in_room(room_kinds::DELETE_GROUP, owner, "ghost")),
        [true; 4]
    );

    // Rooms that are off don't hide anything.
    let off = RelaySnapshot {
        groups_enabled: false,
        ..snapshot.clone()
    };
    assert!(off.can_receive(Some(&outsider), in_room(9, member, "hidden"), NOW));
}

#[test]
fn a_count_includes_only_what_the_reader_may_see() {
    let f = fixture();
    let snapshot = rooms_fixture(&f);
    let (owner, member) = (f.owner.public_key(), f.member.public_key());
    let outsider = pubkey_of_nobody();
    let group = |kind, author: &SecretKey, d: Option<&str>, h: Option<&str>, count| EventGroup {
        kind,
        pubkey: author.public_key(),
        d: d.map(str::to_string),
        h: h.map(str::to_string),
        count,
    };
    let groups = [
        group(1, &f.member, None, None, 7),
        group(9, &f.member, None, Some("open"), 2),
        group(9, &f.member, None, Some("private"), 3),
        group(room_kinds::METADATA, &f.relay, Some("private"), None, 1),
        group(9, &f.member, None, Some("hidden"), 4),
        group(room_kinds::CREATE_INVITE, &f.owner, None, Some("open"), 5),
        group(kinds::PUSH_SUBSCRIPTION, &f.member, Some("phone"), None, 1),
    ];
    let count = |authed: &[PublicKey]| snapshot.count_visible(authed, &groups, NOW);

    assert_eq!(count(std::slice::from_ref(&owner)), 17);
    assert_eq!(count(std::slice::from_ref(&member)), 18);
    assert_eq!(count(std::slice::from_ref(&outsider)), 10);
    assert_eq!(count(&[]), 10, "an anonymous reader counts as an outsider");
    assert_eq!(count(&[outsider, member]), 18);
}

#[test]
fn a_restricted_room_takes_posts_only_from_its_members() {
    let f = fixture();
    let snapshot = rooms_fixture(&f);
    let outsider = SecretKey::generate();
    let post = |author: &SecretKey, kind: u16, tags: &[&[&str]]| {
        snapshot.check_room_write(&sign_event(author, kind, "", tags, NOW))
    };

    assert_eq!(post(&f.member, 9, &[&["h", "restricted"]]), Ok(()));
    assert_eq!(post(&f.owner, 9, &[&["h", "restricted"]]), Ok(()));
    assert_eq!(
        post(&outsider, 9, &[&["h", "restricted"]]),
        Err(Refusal::restricted("you are not a member of that group"))
    );
    assert_eq!(
        post(&outsider, room_kinds::JOIN_REQUEST, &[&["h", "restricted"]]),
        Ok(())
    );

    // A closed room turns away joins without an invite, not posts.
    assert_eq!(post(&outsider, 9, &[&["h", "closed"]]), Ok(()));

    // Anyone may ask to join; the invite decides whether they get in.
    assert_eq!(
        post(&outsider, room_kinds::JOIN_REQUEST, &[&["h", "closed"]]),
        Ok(())
    );
    assert_eq!(
        post(
            &outsider,
            room_kinds::JOIN_REQUEST,
            &[&["h", "closed"], &["code", "sesame"]]
        ),
        Ok(())
    );

    // Posting needs a room that exists, and nobody moderates one but its moderators.
    assert_eq!(
        post(&f.member, 9, &[&["h", "nowhere"]]),
        Err(Refusal::invalid("group not found"))
    );
    assert_eq!(
        post(
            &f.member,
            room_kinds::EDIT_METADATA,
            &[&["h", "open"], &["name", "Mine"]]
        ),
        Err(Refusal::restricted(
            "you are not authorized to manage groups"
        ))
    );
    assert_eq!(
        post(&f.member, room_kinds::CREATE_GROUP, &[&["h", "mine"]]),
        Err(Refusal::restricted(
            "you are not authorized to manage groups"
        ))
    );
    assert_eq!(
        post(&f.owner, room_kinds::CREATE_GROUP, &[&["h", "mine"]]),
        Ok(())
    );
}

// zooid let a zap or gift wrap for a member into any room it named.
#[test]
fn a_gift_wrap_or_zap_for_a_member_still_answers_to_its_room() {
    let f = fixture();
    let snapshot = rooms_fixture(&f);
    let member = f.member.public_key();
    let zap = |room: &str| {
        let event = sign_event(
            &f.stranger,
            kinds::ZAP_RECEIPT,
            "",
            &[&["p", &member.to_hex()], &["h", room]],
            NOW,
        );
        snapshot.admit_write(&event, &[], NOW)
    };

    assert_eq!(zap("open"), Ok(()));
    assert_eq!(
        zap("restricted"),
        Err(Refusal::restricted("you are not a member of that group"))
    );
    assert_eq!(zap("hidden"), Err(Refusal::invalid("group not found")));
    assert_eq!(zap("nowhere"), Err(Refusal::invalid("group not found")));
}

// zooid created a room with an empty id from a 9007 like these, and signed its state.
#[test]
fn a_room_event_must_name_its_room() {
    let f = fixture();
    let snapshot = rooms_fixture(&f);
    let write = |author: &SecretKey, kind: u16, tags: &[&[&str]]| {
        let event = sign_event(author, kind, "", tags, NOW);
        snapshot.admit_write(&event, &[author.public_key()], NOW)
    };
    let missing = Err(Refusal::invalid("missing group id"));

    for kind in [
        room_kinds::CREATE_GROUP,
        room_kinds::EDIT_METADATA,
        room_kinds::PUT_USER,
        room_kinds::DELETE_GROUP,
    ] {
        assert_eq!(write(&f.owner, kind, &[]), missing, "{kind}");
        assert_eq!(write(&f.owner, kind, &[&["h", ""]]), missing, "{kind}");
        assert_eq!(write(&f.owner, kind, &[&["h"]]), missing, "{kind}");
    }
    assert_eq!(write(&f.member, room_kinds::JOIN_REQUEST, &[]), missing);

    // A post tagged into no room is refused, not published outside every room.
    assert_eq!(write(&f.member, 9, &[&["h", ""]]), missing);
    assert_eq!(write(&f.member, 9, &[]), Ok(()));
    assert_eq!(write(&f.member, 9, &[&["h", "open"]]), Ok(()));
}

#[test]
fn credentials_and_requests_are_never_served() {
    let f = fixture();
    let owner = f.owner.public_key();

    for kind in [
        kinds::RELAY_INVITE,
        caravel_util::nostr::kinds::rooms::CREATE_INVITE,
        kinds::RELAY_JOIN,
        kinds::RELAY_LEAVE,
        kinds::BLOSSOM_AUTH,
    ] {
        assert!(
            !f.snapshot
                .can_receive(Some(&owner), facts(kind, owner), NOW),
            "kind {kind}"
        );
    }

    // A push subscription comes back to its author and nobody else.
    let member = f.member.public_key();
    let subscription = facts(kinds::PUSH_SUBSCRIPTION, member);
    assert!(f.snapshot.can_receive(Some(&member), subscription, NOW));
    assert!(!f.snapshot.can_receive(Some(&owner), subscription, NOW));
}

#[test]
fn stripping_spares_whoever_manages_the_relay() {
    let f = fixture();
    let stripping = RelaySnapshot {
        strip_signatures: true,
        ..f.snapshot.clone()
    };

    assert!(stripping.strips_signature(&[f.member.public_key()]));
    assert!(stripping.strips_signature(&[]));
    assert!(!stripping.strips_signature(&[f.owner.public_key()]));
    assert!(!f.snapshot.strips_signature(&[f.member.public_key()]));
}

#[test]
fn ephemeral_kinds_are_not_stored() {
    assert!(!caravel_relays::policy::is_stored(20001));
    assert!(caravel_relays::policy::is_stored(1));
    assert!(caravel_relays::policy::is_stored(30023));
}

#[test]
fn relay_urls_name_their_host_without_scheme_port_or_path() {
    assert_eq!(url_host("ws://Relay.Example:8080/path"), "relay.example");
    assert_eq!(url_host("relay.example."), "relay.example");
}

// zooid stored a push subscription from anyone; one its author couldn't read
// through would never be pushed anything.
#[test]
fn a_push_subscription_is_admitted_like_a_subscription() {
    let f = fixture();
    let subscribe = |snapshot: &RelaySnapshot, author: &SecretKey| {
        let event = sign_event(author, kinds::PUSH_SUBSCRIPTION, "", &[], NOW);
        snapshot.admit_write(&event, &[author.public_key()], NOW)
    };

    assert_eq!(subscribe(&f.snapshot, &f.member), Ok(()));
    assert_eq!(
        subscribe(&f.snapshot, &f.stranger),
        Err(Refusal::restricted("you are not a member of this relay"))
    );

    let readable = RelaySnapshot {
        public_read: true,
        ..f.snapshot.clone()
    };
    assert_eq!(subscribe(&readable, &f.stranger), Ok(()));
}

#[test]
fn a_push_subscription_may_name_any_of_the_relays_hosts() {
    let author = SecretKey::generate();
    let hosts = ["relay.example".to_string(), "old.example".to_string()];
    let subscription = |relay: &str| {
        sign_event(
            &author,
            kinds::PUSH_SUBSCRIPTION,
            "",
            &[
                &["d", "phone"],
                &["relay", relay],
                &["filter", "{}"],
                &["callback", "https://push.example/"],
            ],
            NOW,
        )
    };

    for relay in [
        "wss://relay.example",
        "wss://Old.Example:443/",
        "old.example",
    ] {
        assert_eq!(
            caravel_relays::policy::check_push_subscription(&subscription(relay), &hosts, 0),
            Ok(()),
            "{relay}"
        );
    }
    assert!(
        caravel_relays::policy::check_push_subscription(
            &subscription("wss://other.example"),
            &hosts,
            0
        )
        .is_err()
    );
}

#[test]
fn a_push_subscription_says_what_is_wrong_with_it() {
    let author = SecretKey::generate();
    let hosts = ["relay.example".to_string()];
    let relay = ["relay", "wss://relay.example"];
    let filter = ["filter", "{\"kinds\":[1]}"];
    let callback = ["callback", "https://push.example/"];
    let check = |tags: &[&[&str]]| {
        let event = sign_event(&author, kinds::PUSH_SUBSCRIPTION, "", tags, NOW);
        caravel_relays::policy::check_push_subscription(&event, &hosts, 0)
            .map_err(|refusal| refusal.message())
    };

    assert_eq!(
        check(&[&relay, &filter, &callback]),
        Err("invalid: missing or empty d tag".into())
    );
    assert_eq!(
        check(&[&["d", ""], &relay, &filter, &callback]),
        Err("invalid: missing or empty d tag".into())
    );
    assert_eq!(
        check(&[&["d", "a"], &filter, &callback]),
        Err("invalid: missing relay tag".into())
    );
    assert_eq!(
        check(&[&["d", "a"], &relay, &callback]),
        Err("invalid: at least one filter tag is required".into())
    );
    assert!(
        check(&[&["d", "a"], &relay, &["filter", "{nope"], &callback])
            .unwrap_err()
            .starts_with("invalid: filter tag contains invalid JSON")
    );
    assert!(
        check(&[&["d", "a"], &relay, &filter, &["ignore", "[]"], &callback])
            .unwrap_err()
            .starts_with("invalid: filter tag contains invalid JSON")
    );
    assert_eq!(
        check(&[&["d", "a"], &relay, &filter]),
        Err("invalid: missing callback tag".into())
    );
    assert_eq!(
        check(&[&["d", "a"], &relay, &filter, &callback, &callback]),
        Err("invalid: too many callback tags".into())
    );
    assert_eq!(
        check(&[&["d", "a"], &relay, &filter, &["callback", ""]]),
        Err("invalid: empty callback tag".into())
    );
    assert_eq!(
        check(&[
            &["d", "a"],
            &relay,
            &filter,
            &["callback", "ftp://push.example/"]
        ]),
        Err("invalid: callback must be a valid HTTP or HTTPS URL".into())
    );
    assert_eq!(
        check(&[&["d", "a"], &relay, &filter, &["ignore", "{}"], &callback]),
        Ok(())
    );
}

use super::entry;
use super::service::{relay, valid_location};
use super::tests::{page, person, registry, FEATURE};
use super::Location;
use crate::fs::docs_root::DocsRoot;
use crate::plan_server::ids::{BrowserId, ConnCtx, ConnId, PublicId};
use crate::plan_server::live::frame;
use crate::plan_server::wire::live_presence::LivePresenceMessage;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_server::ws::PlanHub;

#[test]
fn test_relay_pointer_announces_rewritten_anchor_once() {
    let (registry, _) = registry();
    let sender = ConnId(1);
    let reader = ConnId(2);
    let hub = PlanHub::new();
    let text = hub.register(&ConnCtx {
        id: reader,
        person: None,
        sign_out_url: None,
        browser: BrowserId::mint().expect("browser id"),
        public_id: PublicId::mint(),
    });
    let pointers = hub.register_presence(reader).pointers;
    for (conn, name) in [(sender, "ada"), (reader, "bo")] {
        let doc = Location::document("product/alpha/index.md", false);
        registry.join(conn, &person(name), FEATURE, doc);
    }
    registry.register_anchor(sender, 5, "doc:product/alpha/index.md");
    let payload = [0, 5, 0, 7, 0, 0, 0, 0];
    let relay_pointer = || {
        relay(
            &hub,
            &registry,
            sender,
            FEATURE,
            frame::Kind::Pointer,
            &payload,
        )
    };
    relay_pointer();
    let anchors: PlanMessage = serde_json::from_str(&text.try_recv().unwrap()).unwrap();
    assert_eq!(
        anchors,
        PlanMessage::LivePresence(LivePresenceMessage::Anchors {
            feature: FEATURE.into(),
            anchors: vec![(0, "doc:product/alpha/index.md".into())],
        })
    );
    let bytes = pointers.try_recv().unwrap();
    let (kind, channel, stamped) = frame::decode(&bytes.bytes).unwrap();
    assert_eq!(
        (kind, channel, &stamped[2..]),
        (frame::Kind::Pointer, 0, &[0, 0, 0, 7, 0, 0, 0, 0][..])
    );
    relay_pointer();
    assert!(pointers.try_recv().is_ok());
    assert!(text.try_recv().is_err());
}

#[test]
fn test_replacing_announced_id_invalidates_queued_pointer() {
    let (registry, _) = registry();
    let hub = PlanHub::new();
    let sender = ConnId(10);
    let reader = ConnId(2);
    let _text = hub.register(&ConnCtx {
        id: reader,
        person: None,
        sign_out_url: None,
        browser: BrowserId::mint().unwrap(),
        public_id: PublicId::mint(),
    });
    let pointers = hub.register_presence(reader).pointers;
    registry.join(reader, &person("bo"), FEATURE, page());
    for tab in 0..16 {
        let conn = ConnId(10 + tab);
        registry.join(conn, &person("ada"), FEATURE, page());
        for local in 0..256 {
            registry.register_anchor(conn, local, &format!("{tab}/{local}"));
        }
    }
    let send = |payload: &[u8]| {
        relay(
            &hub,
            &registry,
            sender,
            FEATURE,
            frame::Kind::Pointer,
            payload,
        )
    };
    // A selection and a mouse position queue apart; a second one would replace the first.
    send(&[0x10, 7, 0, 1, 7, 0, 2]);
    registry.register_anchor(sender, 7, "replacement");
    send(&[0, 7, 0, 1, 0, 0, 0, 0]);
    let first = pointers.try_recv().unwrap();
    let second = pointers.try_recv().unwrap();
    // Both carry the same wide anchor after the frame header, slot and tag.
    assert_eq!(first.bytes[6..8], second.bytes[6..8]);
    assert!(!first.current());
    assert!(second.current());
}

#[test]
fn test_report_rejects_bad_document_paths_and_oversized_labels() {
    let oversized = "a".repeat(entry::MAX_LABEL_BYTES + 1);
    assert!(!valid_location(
        &Location::document("product/../secret.md", false),
        &DocsRoot::default()
    ));
    assert!(!valid_location(
        &Location::page(&oversized),
        &DocsRoot::default()
    ));
    assert!(!valid_location(
        &Location::chat(&oversized, "Chat"),
        &DocsRoot::default()
    ));
    assert!(!valid_location(
        &Location::chat("id", &oversized),
        &DocsRoot::default()
    ));
    assert!(valid_location(
        &Location::document("product/alpha/index.md", false),
        &DocsRoot::default()
    ));
}

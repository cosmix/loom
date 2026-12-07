use super::tests::{page, person, registry, FEATURE};
use super::{Location, PresenceRegistry};
use crate::plan_server::ids::ConnId;

const SEND: ConnId = ConnId(1);
const READ: ConnId = ConnId(2);
const KEY: &str = "doc:product/alpha/index.md";
const DOC: &str = "product/alpha/index.md";

/// The mouse 5 line heights right of and 2.5 below the character at offset 7.
fn pointer(local: u16) -> [u8; 8] {
    let [lo, hi] = local.to_le_bytes();
    [0, lo, hi, 7, 0xf4, 0x01, 0xfa, 0x00]
}

fn pair() -> PresenceRegistry {
    let (registry, _) = registry();
    registry.join(
        SEND,
        &person("ada"),
        FEATURE,
        Location::document(DOC, false),
    );
    registry.join(READ, &person("bo"), FEATURE, Location::document(DOC, false));
    registry.register_anchor(SEND, 5, KEY);
    registry
}

#[test]
fn test_pointer_uses_each_tabs_location_and_feature() {
    let (registry, _) = registry();
    let ada = person("ada");
    let bo = person("bo");
    let source = Location::document(DOC, false);
    registry.join(SEND, &ada, FEATURE, source.clone());
    registry.join(ConnId(9), &ada, FEATURE, source.clone());
    registry.join(ConnId(8), &ada, FEATURE, page());
    registry.join(ConnId(6), &bo, FEATURE, source.clone());
    registry.join(READ, &bo, FEATURE, Location::document(DOC, true));
    registry.join(ConnId(3), &bo, FEATURE, page());
    registry.join(ConnId(4), &bo, "beta", source);
    registry.join(
        ConnId(5),
        &person("cy"),
        FEATURE,
        Location::Document {
            path: DOC.into(),
            editing: false,
            summary: true,
            chat: None,
        },
    );
    registry.register_anchor(SEND, 5, KEY);

    let (recipients, _) = registry.relay_pointer(SEND, &pointer(5)).unwrap();
    assert_eq!(recipients, [READ, ConnId(6)]);
}

#[test]
fn test_share_pointer_is_per_connection() {
    let registry = pair();
    let other = ConnId(3);
    registry.join(
        other,
        &person("ada"),
        FEATURE,
        Location::document(DOC, false),
    );
    registry.register_anchor(other, 5, KEY);
    registry.take_dirty();
    registry.set_share_pointer(other, false);
    assert!(registry.list(FEATURE)[0].sharing);
    assert!(registry.relay_pointer(SEND, &pointer(5)).is_some());
    assert!(registry.relay_pointer(other, &pointer(5)).is_none());

    registry.leave(SEND);
    assert!(!registry.list(FEATURE)[0].sharing);
    assert_eq!(registry.take_dirty(), [FEATURE]);
}

#[test]
fn test_pointer_rejects_malformed_and_oversized_payloads() {
    let registry = pair();
    let mut overlong = vec![0, 5, 0];
    overlong.extend([0x80; 21]);
    let overflow = [&[0x10, 5, 0][..], &[0xff; 9], &[2, 5, 0, 2]].concat();
    for bad in [
        &[][..],
        &[0, 5],
        &[0, 5, 0],
        &[3, 5, 0, 0, 0, 0, 0, 0],
        &[4, 5, 0, 0, 0, 0, 0, 0],
        &[0x13, 5, 0, 1, 5, 0, 2],
        &[0x20, 5, 0, 1, 5, 0, 2],
        // A mouse record needs exactly four position bytes after its offset.
        &[0, 5, 0, 7],
        &[0, 5, 0, 7, 0, 0, 0],
        &[0, 5, 0, 7, 0, 0, 0, 0, 0],
        &[0, 5, 0, 0x80, 0, 0, 0, 0],
        // A selection needs exactly two anchored canonical offsets.
        &[0x10, 5, 0, 3],
        &[0x10, 5, 0, 1, 2],
        &[0x10, 5, 0, 3, 5, 0],
        &[0x10, 5, 0, 3, 5, 0, 0x80],
        &[0x10, 5, 0, 1, 5, 0, 2, 3],
        &[0x10, 5, 0, 0x80, 0, 5, 0, 1],
        &overflow,
        &[
            0x10, 5, 0, 128, 128, 128, 128, 128, 128, 128, 128, 1, 5, 0, 1,
        ],
        &overlong,
    ] {
        assert!(registry.relay_pointer(SEND, bad).is_none(), "{bad:?}");
    }

    let offset = [&[0xff; 7][..], &[1]].concat();
    let maximum = [&[0x12, 5, 0][..], &offset, &[5, 0], &offset].concat();
    let (_, relayed) = registry.relay_pointer(SEND, &maximum).unwrap();
    assert_eq!(&relayed[5..13], &maximum[3..11]);
    assert_eq!(&relayed[15..], &maximum[13..]);
    let oversized = [maximum, vec![0, 0, 0, 0]].concat();
    assert!(registry.relay_pointer(SEND, &oversized).is_none());
    let mouse = [&[2, 5, 0][..], &offset, &[0xff, 0x7f, 0x00, 0x80]].concat();
    let (_, relayed) = registry.relay_pointer(SEND, &mouse).unwrap();
    assert_eq!(
        &relayed[5..],
        &mouse[3..],
        "the position passes through unchanged"
    );
    assert!(registry.relay_pointer(SEND, &pointer(6)).is_none());
}

#[test]
fn test_a_selection_across_two_anchors_is_relayed_with_both_rewritten() {
    let registry = pair();
    let second = "concept:product/alpha/index.md#s2";
    registry.register_anchor(SEND, 6, second);
    let unseen = registry.take_unseen_anchors(READ);
    let wide = |key: &str| unseen.iter().find(|(_, named)| named == key).unwrap().0;
    let [a_lo, a_hi] = wide(KEY).to_le_bytes();
    let [b_lo, b_hi] = wide(second).to_le_bytes();

    let (to, relayed) = registry
        .relay_pointer(SEND, &[0x11, 5, 0, 0x82, 0x01, 6, 0, 4])
        .unwrap();
    assert_eq!(to, [READ]);
    assert_eq!(
        &relayed[2..],
        &[0x11, a_lo, a_hi, 0x82, 0x01, b_lo, b_hi, 4]
    );
    assert!(
        registry
            .relay_pointer(SEND, &[0x11, 5, 0, 1, 7, 0, 4])
            .is_none(),
        "every anchor must be registered"
    );
}

#[test]
fn test_a_selection_naming_another_document_is_dropped() {
    let registry = pair();
    registry.register_anchor(SEND, 6, "doc:product/beta/index.md");
    assert!(registry
        .relay_pointer(SEND, &[0x10, 5, 0, 1, 6, 0, 2])
        .is_none());
    assert!(registry
        .relay_pointer(SEND, &[0x10, 5, 0, 1, 5, 0, 2])
        .is_some());
}

#[test]
fn test_anchor_remap_and_unseen_table_on_late_join_or_move() {
    let registry = pair();
    let (wide, _) = registry.take_unseen_anchors(READ).pop().unwrap();
    assert!(registry.take_unseen_anchors(READ).is_empty());
    registry.register_anchor(SEND, 6, KEY);
    assert!(registry.take_unseen_anchors(READ).is_empty());
    registry.register_anchor(SEND, 5, "new");
    let (new, _) = registry.take_unseen_anchors(READ).pop().unwrap();
    assert_ne!(wide, new);
    let (_, bytes) = registry.relay_pointer(SEND, &pointer(5)).unwrap();
    assert_eq!(&bytes[3..5], &new.to_le_bytes());

    let bo = person("bo");
    registry.register_anchor(READ, 9, KEY);
    registry.join(READ, &bo, "beta", page());
    assert!(registry.take_unseen_anchors(READ).is_empty());
    registry.join(READ, &bo, FEATURE, page());
    assert_eq!(
        registry.take_unseen_anchors(READ),
        [(wide, KEY.to_owned()), (new, "new".to_owned())]
    );
    assert!(registry.relay_pointer(READ, &pointer(9)).is_none());

    let late = ConnId(7);
    registry.join(late, &person("cy"), FEATURE, page());
    assert_eq!(registry.take_unseen_anchors(late).len(), 2);
}

#[test]
fn test_anchor_key_and_local_id_caps_allow_reregistration() {
    let registry = pair();
    registry.register_anchor(SEND, 5, &"é".repeat(257));
    assert_eq!(registry.take_unseen_anchors(READ)[0].1, KEY);
    registry.register_anchor(SEND, 5, &"é".repeat(256));
    assert_eq!(registry.take_unseen_anchors(READ)[0].1.len(), 512);

    for id in 6..261 {
        registry.register_anchor(SEND, id, KEY);
    }
    registry.register_anchor(SEND, 261, "new id past the cap");
    assert!(registry.relay_pointer(SEND, &pointer(260)).is_some());
    assert!(registry.relay_pointer(SEND, &pointer(261)).is_none());
    assert!(registry.take_unseen_anchors(READ).is_empty());
    registry.register_anchor(SEND, 5, "updated");
    assert_eq!(registry.take_unseen_anchors(READ)[0].1, "updated");
}

#[test]
fn test_feature_anchor_cap_and_eviction() {
    let (registry, clock) = registry();
    let ada = person("ada");
    registry.register_anchor(SEND, 5, "unjoined");
    registry.join(SEND, &ada, FEATURE, page());
    assert!(registry.take_unseen_anchors(SEND).is_empty());
    for id in 0..4096 {
        registry.register_anchor(SEND, 5, &id.to_string());
    }
    registry.take_unseen_anchors(SEND);
    let bo = person("bo");
    registry.join(READ, &bo, FEATURE, page());
    registry.take_unseen_anchors(READ);
    registry.register_anchor(SEND, 5, "overflow");
    let (_, relayed) = registry.relay_pointer(SEND, &pointer(5)).unwrap();
    let wide = u16::from_le_bytes([relayed[3], relayed[4]]);
    for conn in [SEND, READ] {
        assert_eq!(
            registry.take_unseen_anchors(conn),
            [(wide, "overflow".into())]
        );
    }

    registry.leave(SEND);
    registry.leave(READ);
    clock.advance(30);
    registry.tick();
    registry.join(READ, &bo, FEATURE, page());
    assert!(registry.take_unseen_anchors(READ).is_empty());
    registry.register_anchor(READ, 5, "fresh");
    assert_eq!(registry.take_unseen_anchors(READ)[0].1, "fresh");
}

#[test]
fn test_failed_full_table_rebind_forgets_previous_anchor() {
    let (registry, _) = registry();
    for tab in 0..16 {
        let conn = ConnId(10 + tab);
        registry.join(conn, &person("ada"), FEATURE, page());
        for local in 0..256 {
            registry.register_anchor(conn, local, &format!("{tab}/{local}"));
        }
    }
    registry.join(READ, &person("bo"), FEATURE, page());
    registry.register_anchor(READ, 1, "0/1");
    registry.register_anchor(READ, 1, "extra");
    assert!(registry.relay_pointer(READ, &pointer(1)).is_none());
}

#[test]
fn test_background_reports_preserve_visible_presenter() {
    let registry = pair();
    let other = ConnId(3);
    let ada = person("ada");
    let second = Location::page("second");
    registry.join(other, &ada, FEATURE, second.clone());
    registry.follow(READ, &ada);
    registry.here(other, &ada, FEATURE, second.clone(), true, false);
    let shown = Location::document(DOC, false);
    assert_eq!(registry.list(FEATURE)[0].location, shown);
    assert!(registry.relay_view(SEND, b"view").is_some());
    registry.touch(SEND, shown);
    registry.here(other, &ada, FEATURE, second, false, false);
    assert!(registry.relay_view(other, b"view").is_none());
}

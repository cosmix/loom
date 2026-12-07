use super::tests::{person, registry, FEATURE};
use super::{Location, PresenceRegistry};
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::frame::{POINTER_GONE, POINTER_LEFT};
use crate::plan_server::wire::live_presence::ChatRef;

const ADA: ConnId = ConnId(1);
const BO: ConnId = ConnId(2);
const CY: ConnId = ConnId(3);
const KEY: &str = "doc:product/alpha/index.md";

fn doc() -> Location {
    Location::document("product/alpha/index.md", false)
}

fn other_doc() -> Location {
    Location::document("product/alpha/section_02.md", false)
}

/// Ada alone on the document with anchor 5 registered; returns her slot.
fn ada_alone() -> (PresenceRegistry, u16) {
    let (registry, _) = registry();
    registry.join(ADA, &person("ada"), FEATURE, doc());
    registry.register_anchor(ADA, 5, KEY);
    let slot = registry.slot_of(FEATURE, &person("ada"));
    (registry, slot)
}

fn arrive(registry: &PresenceRegistry, conn: ConnId, name: &str, at: Location) -> Vec<Vec<u8>> {
    registry
        .here(conn, &person(name), FEATURE, at, false, true)
        .replay
}

fn stamped(slot: u16, sample: &[u8]) -> Vec<u8> {
    [&slot.to_le_bytes()[..], sample].concat()
}

#[test]
fn test_late_arrival_gets_the_last_pointer_shared_with_nobody_watching() {
    let (registry, slot) = ada_alone();
    assert!(registry
        .relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0])
        .is_none());
    assert!(registry
        .relay_pointer(ADA, &[0, 5, 0, 9, 0, 0, 0, 0])
        .is_none());
    assert!(arrive(&registry, CY, "cy", other_doc()).is_empty());
    let replay = arrive(&registry, BO, "bo", doc());
    assert_eq!(replay, [stamped(slot, &[0, 0, 0, 9, 0, 0, 0, 0])]);
    assert_eq!(registry.take_unseen_anchors(BO), [(0, KEY.to_owned())]);
    assert!(
        arrive(&registry, BO, "bo", doc()).is_empty(),
        "no replay without a move"
    );
    assert!(
        arrive(&registry, ConnId(5), "ada", doc()).is_empty(),
        "a person's own pointer is not replayed to their other tab"
    );
}

/// A document-anchored sample sent before the tab's `Here` moved it to a page, a chat or another
/// document is neither relayed nor kept; on a summary of the same document it still counts.
#[test]
fn test_late_document_sample_after_a_move_off_the_document_is_dropped() {
    let summary = Location::Document {
        path: "product/alpha/index.md".into(),
        editing: false,
        summary: true,
        chat: None,
    };
    let diff = "diff:product/alpha/index.md:after";
    for (away, viewer) in [
        (Location::page("Plans"), Location::page("Plans")),
        (Location::chat("c1", "Chat"), Location::chat("c1", "Chat")),
        (other_doc(), other_doc()),
    ] {
        for key in [KEY, diff] {
            let (registry, _) = ada_alone();
            registry.register_anchor(ADA, 6, key);
            registry.join(BO, &person("bo"), FEATURE, viewer.clone());
            registry.here(ADA, &person("ada"), FEATURE, away.clone(), false, true);
            assert!(
                registry
                    .relay_pointer(ADA, &[0, 6, 0, 7, 0, 0, 0, 0])
                    .is_none(),
                "{key} on {away:?}"
            );
            assert!(
                arrive(&registry, CY, "cy", viewer.clone()).is_empty(),
                "{key} on {away:?} is not kept"
            );
        }
    }

    let (registry, _) = ada_alone();
    registry.join(BO, &person("bo"), FEATURE, summary.clone());
    registry.here(ADA, &person("ada"), FEATURE, summary, false, true);
    let (to, _) = registry
        .relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0])
        .expect("a summary of the same document takes its samples");
    assert_eq!(to, [BO]);
}

#[test]
fn test_selection_is_kept_beside_the_pointer_and_an_empty_one_clears_it() {
    let (registry, slot) = ada_alone();
    registry.relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0]);
    registry.relay_pointer(ADA, &[0x11, 5, 0, 2, 5, 0, 9]);
    assert_eq!(
        arrive(&registry, BO, "bo", doc()),
        [
            stamped(slot, &[0, 0, 0, 7, 0, 0, 0, 0]),
            stamped(slot, &[0x11, 0, 0, 2, 0, 0, 9])
        ]
    );
    let (to, cleared) = registry
        .relay_pointer(ADA, &[0x11, 5, 0, 4, 5, 0, 4])
        .unwrap();
    assert_eq!(
        (to, cleared),
        (vec![BO], stamped(slot, &[0x11, 0, 0, 4, 0, 0, 4]))
    );
    assert_eq!(
        arrive(&registry, CY, "cy", doc()),
        [stamped(slot, &[0, 0, 0, 7, 0, 0, 0, 0])]
    );
}

#[test]
fn test_gone_is_relayed_and_forgets_the_shared_pointer() {
    let (registry, slot) = ada_alone();
    arrive(&registry, BO, "bo", doc());
    registry.relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0]);
    registry.relay_pointer(ADA, &[0x11, 5, 0, 2, 5, 0, 9]);
    let (to, gone) = registry.relay_pointer(ADA, &[POINTER_GONE]).unwrap();
    assert_eq!((to, gone), (vec![BO], stamped(slot, &[POINTER_GONE])));
    assert!(arrive(&registry, CY, "cy", doc()).is_empty());
    for bad in [&[POINTER_GONE, 0][..], &[POINTER_GONE, 5, 0, 0], &[5]] {
        assert!(registry.relay_pointer(ADA, bad).is_none(), "{bad:?}");
    }
}

#[test]
fn test_share_off_hides_the_pointer_and_stops_every_replay() {
    let (registry, slot) = ada_alone();
    arrive(&registry, BO, "bo", doc());
    registry.relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0]);
    let gone = registry.set_share_pointer(ADA, false);
    assert_eq!(gone, Some((vec![BO], stamped(slot, &[POINTER_GONE]))));
    assert!(arrive(&registry, CY, "cy", doc()).is_empty());
    assert!(registry.set_share_pointer(ADA, true).is_none());
    assert!(arrive(&registry, ConnId(4), "dee", doc()).is_empty());
}

#[test]
fn test_leaving_the_page_or_the_socket_hides_the_pointer_at_once() {
    let (registry, slot) = ada_alone();
    arrive(&registry, BO, "bo", doc());
    registry.relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0]);
    let moved = registry.here(ADA, &person("ada"), FEATURE, other_doc(), false, true);
    assert_eq!(moved.gone, Some((vec![BO], stamped(slot, &[POINTER_GONE]))));
    assert!(arrive(&registry, CY, "cy", doc()).is_empty());

    registry.here(ADA, &person("ada"), FEATURE, doc(), false, true);
    registry.register_anchor(ADA, 5, KEY);
    registry.relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0]);
    let editing = Location::document("product/alpha/index.md", true);
    let moved = registry.here(ADA, &person("ada"), FEATURE, editing, false, true);
    assert!(
        moved.gone.is_none(),
        "editing the same document keeps the pointer"
    );
    let gone = registry.leave(ADA);
    assert_eq!(gone, Some((vec![BO, CY], stamped(slot, &[POINTER_GONE]))));
    assert!(arrive(&registry, ConnId(4), "dee", doc()).is_empty());
}

const OTHER_KEY: &str = "doc:product/alpha/section_02.md";
const ADA_2: ConnId = ConnId(9);

/// Ada's tab 1 on the document and tab 2 on another, each with anchor 5 on its own page.
fn ada_in_two_tabs(second: Location) -> (PresenceRegistry, u16) {
    let (registry, slot) = ada_alone();
    registry.join(ADA_2, &person("ada"), FEATURE, second.clone());
    let key = if second.same_page(&doc()) {
        KEY
    } else {
        OTHER_KEY
    };
    registry.register_anchor(ADA_2, 5, key);
    (registry, slot)
}

#[test]
fn test_share_off_in_one_tab_hides_its_pointer_after_another_tab_relayed_elsewhere() {
    let (registry, slot) = ada_in_two_tabs(other_doc());
    arrive(&registry, BO, "bo", doc());
    arrive(&registry, CY, "cy", other_doc());
    assert_eq!(
        registry
            .relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0])
            .unwrap()
            .0,
        [BO]
    );
    assert_eq!(
        registry
            .relay_pointer(ADA_2, &[0, 5, 0, 3, 0, 0, 0, 0])
            .unwrap()
            .0,
        [CY]
    );
    assert_eq!(
        arrive(&registry, ConnId(4), "dee", doc()),
        [stamped(slot, &[0, 0, 0, 7, 0, 0, 0, 0])],
        "a newcomer sees what Bo sees"
    );
    let gone = registry.set_share_pointer(ADA, false);
    assert_eq!(
        gone,
        Some((vec![BO, ConnId(4)], stamped(slot, &[POINTER_GONE])))
    );
    assert!(arrive(&registry, ConnId(5), "eve", doc()).is_empty());
    assert_eq!(
        arrive(&registry, ConnId(6), "fay", other_doc()),
        [stamped(slot, &[0, 1, 0, 3, 0, 0, 0, 0])],
        "the tab still sharing keeps its pointer"
    );
}

#[test]
fn test_left_is_relayed_and_forgets_only_the_mouse() {
    let (registry, slot) = ada_alone();
    arrive(&registry, BO, "bo", doc());
    registry.relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0]);
    registry.relay_pointer(ADA, &[0x11, 5, 0, 2, 5, 0, 9]);
    let (to, left) = registry.relay_pointer(ADA, &[POINTER_LEFT]).unwrap();
    assert_eq!((to, left), (vec![BO], stamped(slot, &[POINTER_LEFT])));
    assert_eq!(
        arrive(&registry, CY, "cy", doc()),
        [stamped(slot, &[0x11, 0, 0, 2, 0, 0, 9])],
        "a newcomer sees the selection the person still holds, with no mouse"
    );
    assert!(registry.relay_pointer(ADA, &[POINTER_LEFT, 0]).is_none());
}

#[test]
fn test_gone_from_one_tab_forgets_the_pointer_its_viewers_stop_showing() {
    let (registry, slot) = ada_in_two_tabs(doc());
    arrive(&registry, BO, "bo", doc());
    registry.relay_pointer(ADA_2, &[0, 5, 0, 3, 0, 0, 0, 0]);
    registry.relay_pointer(ADA_2, &[0x11, 5, 0, 2, 5, 0, 9]);
    let (to, gone) = registry.relay_pointer(ADA, &[POINTER_GONE]).unwrap();
    assert_eq!((to, gone), (vec![BO], stamped(slot, &[POINTER_GONE])));
    assert!(
        arrive(&registry, CY, "cy", doc()).is_empty(),
        "Bo shows nothing of Ada, so a newcomer gets nothing"
    );
}

#[test]
fn test_gone_on_one_page_keeps_the_pointer_another_tab_shares_elsewhere() {
    let (registry, slot) = ada_in_two_tabs(other_doc());
    arrive(&registry, BO, "bo", doc());
    registry.relay_pointer(ADA_2, &[0, 5, 0, 3, 0, 0, 0, 0]);
    assert_eq!(
        registry.relay_pointer(ADA, &[POINTER_GONE]).unwrap().0,
        [BO]
    );
    assert_eq!(
        arrive(&registry, CY, "cy", other_doc()),
        [stamped(slot, &[0, 1, 0, 3, 0, 0, 0, 0])]
    );
    assert!(
        registry.leave(ADA).is_none(),
        "tab 1 left nothing shown on its page"
    );
}

#[test]
fn test_a_sample_anchored_to_the_previous_document_is_neither_relayed_nor_kept() {
    let (registry, _) = ada_alone();
    arrive(&registry, BO, "bo", other_doc());
    registry.here(ADA, &person("ada"), FEATURE, other_doc(), false, true);
    assert!(registry
        .relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0])
        .is_none());
    assert!(arrive(&registry, CY, "cy", other_doc()).is_empty());
}

#[test]
fn test_samples_relay_beside_an_open_chat_and_in_summary_mode() {
    let (registry, slot) = ada_alone();
    let chat = ChatRef {
        id: "c1".into(),
        name: "Chat".into(),
    };
    let beside_chat = Location::Document {
        path: "product/alpha/index.md".into(),
        editing: false,
        summary: false,
        chat: Some(chat),
    };
    arrive(&registry, BO, "bo", doc());
    registry.here(ADA, &person("ada"), FEATURE, beside_chat, false, true);
    let relayed = registry.relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0]);
    assert_eq!(
        relayed,
        Some((vec![BO], stamped(slot, &[0, 0, 0, 7, 0, 0, 0, 0])))
    );

    let summary = Location::Document {
        path: "product/alpha/index.md".into(),
        editing: false,
        summary: true,
        chat: None,
    };
    arrive(&registry, CY, "cy", summary.clone());
    registry.here(ADA, &person("ada"), FEATURE, summary, false, true);
    registry.register_anchor(ADA, 6, "concept:product/alpha/section_02.md#s1");
    assert_eq!(
        registry
            .relay_pointer(ADA, &[0, 6, 0, 1, 0, 0, 0, 0])
            .unwrap()
            .0,
        [CY]
    );
}

#[test]
fn test_moving_to_another_feature_hides_the_pointer_in_the_old_one() {
    let (registry, slot) = ada_alone();
    arrive(&registry, BO, "bo", doc());
    registry.relay_pointer(ADA, &[0, 5, 0, 7, 0, 0, 0, 0]);
    let moved = registry.here(ADA, &person("ada"), "beta", doc(), false, true);
    assert_eq!(moved.gone, Some((vec![BO], stamped(slot, &[POINTER_GONE]))));
    assert!(moved.replay.is_empty());
}

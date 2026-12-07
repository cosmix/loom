use super::moves::FollowMove;
use super::tests::{page, person, registry, FEATURE};
use super::{Location, PresenceRegistry};
use crate::plan_server::ids::ConnId;

const ADA: ConnId = ConnId(1);
const BO: ConnId = ConnId(2);
const CY: ConnId = ConnId(3);
const KEY_A: &str = "doc:product/alpha/index.md";
const KEY_B: &str = "doc:product/beta/index.md";

fn followed_ada() -> PresenceRegistry {
    let (registry, _) = registry();
    for (conn, name) in [(ADA, "ada"), (BO, "bo"), (CY, "cy")] {
        registry.join(conn, &person(name), FEATURE, page());
    }
    registry.follow(BO, &person("ada"));
    registry.follow(CY, &person("ada"));
    registry.take_follow_notices();
    registry
}

fn moved_to_beta(follower: ConnId, name: &str) -> FollowMove {
    FollowMove {
        follower,
        person: person(name),
        feature: FEATURE.into(),
        target: person("ada"),
        to_feature: "beta".into(),
    }
}

#[test]
fn test_followers_move_with_their_target_and_get_no_stale_clear() {
    let registry = followed_ada();
    let moved = registry.here(ADA, &person("ada"), "beta", page(), false, true);
    assert_eq!(
        moved.follows,
        [moved_to_beta(BO, "bo"), moved_to_beta(CY, "cy")]
    );
    assert_eq!(registry.following(BO), None);
    assert_eq!(registry.following(CY), None);
    assert_eq!(registry.take_follow_notices(), []);

    // The follower's own move to beta and its new follow are ordinary.
    registry.join(BO, &person("bo"), "beta", page());
    assert_eq!(registry.take_follow_notices(), []);
    assert_eq!(registry.follow(BO, &person("ada")), Some(person("ada")));
}

#[test]
fn test_only_the_targets_preferred_tab_moves_followers() {
    let registry = followed_ada();
    let second = ConnId(9);
    registry.join(second, &person("ada"), FEATURE, page());
    let moved = registry.here(ADA, &person("ada"), "beta", page(), false, true);
    assert!(
        moved.follows.is_empty(),
        "an older tab leaving moves nobody"
    );
    assert_eq!(registry.following(BO), Some(person("ada")));

    let moved = registry.here(second, &person("ada"), FEATURE, page(), false, true);
    assert!(
        moved.follows.is_empty(),
        "staying in the feature moves nobody"
    );
    let moved = registry.here(
        second,
        &person("ada"),
        FEATURE,
        Location::page("Plans"),
        false,
        true,
    );
    assert!(
        moved.follows.is_empty(),
        "a page change within the feature moves nobody"
    );
}

/// A `Leave` ends the tab's membership, so a later `Here` elsewhere is an arrival with no place
/// to move followers from; the web therefore sends `Leave` only when a tab leaves features
/// altogether, and a feature switch is a bare `Here`.
#[test]
fn test_leave_then_here_moves_no_followers() {
    let registry = followed_ada();
    registry.leave(ADA);
    let moved = registry.here(ADA, &person("ada"), "beta", page(), false, true);
    assert!(moved.follows.is_empty());
    assert_eq!(registry.following(BO), Some(person("ada")));
}

/// The web registers a tab's anchors right after each `Here`; dispatch applies commands of one
/// socket in order on its thread, so every registration lands in the feature just entered.
#[test]
fn test_anchors_registered_after_each_feature_change_resolve_there() {
    let (registry, _) = registry();
    let doc_a = Location::document("product/alpha/index.md", false);
    let doc_b = Location::document("product/beta/index.md", false);
    registry.join(BO, &person("bo"), FEATURE, doc_a.clone());
    registry.join(CY, &person("cy"), "beta", doc_b.clone());
    let ada = person("ada");
    let mut known = Vec::new();
    for (feature, at, key, reader) in [
        (FEATURE, &doc_a, KEY_A, BO),
        ("beta", &doc_b, KEY_B, CY),
        (FEATURE, &doc_a, KEY_A, BO),
    ] {
        registry.here(ADA, &ada, feature, at.clone(), false, true);
        registry.register_anchor(ADA, 1, key);
        let (to, relayed) = registry
            .relay_pointer(ADA, &[0, 1, 0, 4, 0, 0, 0, 0])
            .expect("the pointer resolves in the feature just entered");
        assert_eq!(to, [reader], "{feature}");
        let wide = u16::from_le_bytes([relayed[3], relayed[4]]);
        known.extend(
            registry
                .take_unseen_anchors(reader)
                .into_iter()
                .map(|(id, key)| (reader, id, key)),
        );
        assert!(
            known.contains(&(reader, wide, key.to_owned())),
            "{feature}: the reader knows the key the pointer names"
        );
    }
}

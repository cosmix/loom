use super::tests::{page, person, registry, Clock, FEATURE};
use super::{FollowNotice, PresenceRegistry};
use crate::plan_server::ids::ConnId;
use crate::plan_server::wire::live_presence::LivePresenceMessage;

const ADA: ConnId = ConnId(1);
const BO: ConnId = ConnId(2);
const CY: ConnId = ConnId(3);
const DEE: ConnId = ConnId(4);
const EXTRA: ConnId = ConnId(5);

fn group() -> (PresenceRegistry, Clock) {
    let (registry, clock) = registry();
    for (conn, name) in [(ADA, "ada"), (BO, "bo"), (CY, "cy"), (DEE, "dee")] {
        registry.join(conn, &person(name), FEATURE, page());
    }
    (registry, clock)
}

fn reply(conn: ConnId, target: Option<&str>) -> FollowNotice {
    FollowNotice {
        recipients: vec![conn],
        message: LivePresenceMessage::Follow {
            feature: FEATURE.into(),
            target: target.map(str::to_owned),
        },
    }
}

fn count(recipients: &[ConnId], names: &[&str]) -> FollowNotice {
    FollowNotice {
        recipients: recipients.to_vec(),
        message: LivePresenceMessage::Following {
            feature: FEATURE.into(),
            count: names.len(),
            names: names.iter().map(|name| (*name).to_owned()).collect(),
        },
    }
}

#[test]
fn test_view_relays_only_from_latest_tab_to_followers_with_sharing_off() {
    let (registry, _) = group();
    let ada = person("ada");
    registry.join(EXTRA, &ada, FEATURE, page());
    registry.join(ConnId(6), &ada, "beta", page());
    registry.follow(CY, &ada);
    registry.follow(BO, &ada);
    registry.set_share_pointer(ADA, false);

    let limit = vec![b'x'; 8192];
    assert!(registry.relay_view(ADA, &limit).is_none());
    assert!(registry.relay_view(EXTRA, &[0; 8193]).is_none());
    let (recipients, relayed) = registry.relay_view(EXTRA, &limit).unwrap();
    assert_eq!(recipients, [BO, CY]);
    assert_eq!(relayed[..2], registry.slot_of(FEATURE, &ada).to_le_bytes());
    assert_eq!(relayed[2..], limit);

    registry.touch(ADA, page());
    assert!(registry.relay_view(EXTRA, b"view").is_none());
    let (recipients, _) = registry.relay_view(ADA, b"view").unwrap();
    assert_eq!(recipients, [BO, CY]);
    assert!(registry.relay_view(ConnId(6), b"view").is_none());
    assert!(registry.relay_view(ConnId(99), b"view").is_none());
}

#[test]
fn test_follow_retargets_existing_followers_and_resolves_chains() {
    let (registry, _) = group();
    registry.set_profile(CY, "Cy Lee", None);
    assert_eq!(registry.follow(CY, &person("bo")), Some(person("bo")));
    assert_eq!(
        registry.take_follow_notices(),
        [reply(CY, Some("bo")), count(&[BO], &["Cy Lee"])]
    );

    registry.follow(BO, &person("ada"));
    assert_eq!(registry.following(CY), Some(person("ada")));
    assert_eq!(registry.follow(DEE, &person("bo")), Some(person("ada")));
    let notices = registry.take_follow_notices();
    assert!(notices.contains(&reply(CY, Some("ada"))));
    assert!(notices.contains(&count(&[ADA], &["bo", "Cy Lee", "dee"])));
    assert!(notices.contains(&count(&[BO], &[])));
    assert!(registry.take_follow_notices().is_empty());
}

#[test]
fn test_follow_rejects_mutual_and_unavailable_targets() {
    let (registry, clock) = group();
    registry.follow(BO, &person("ada"));
    registry.take_follow_notices();
    assert_eq!(registry.follow(ADA, &person("bo")), None);
    assert_eq!(registry.following(BO), Some(person("ada")));
    assert_eq!(registry.take_follow_notices(), [reply(ADA, None)]);

    registry.claude_turn_started("turn", "chat", "Chat", FEATURE);
    assert_eq!(registry.follow(BO, &person("")), Some(person("ada")));
    assert_eq!(registry.follow(BO, &person("bo")), Some(person("ada")));
    registry.join(CY, &person("cy"), "beta", page());
    // Cy's old visit remains followable until the disconnect grace expires.
    clock.advance(30);
    registry.tick();
    assert_eq!(registry.follow(BO, &person("cy")), Some(person("ada")));
    assert_eq!(registry.follow(ConnId(99), &person("ada")), None);
}

#[test]
fn test_follow_grace_ends_only_after_target_visit_expires() {
    let (registry, clock) = group();
    registry.follow(BO, &person("ada"));
    registry.take_follow_notices();
    registry.leave(ADA);
    clock.advance(29);
    registry.tick();
    assert_eq!(registry.following(BO), Some(person("ada")));
    registry.join(EXTRA, &person("ada"), FEATURE, page());
    assert_eq!(registry.take_follow_notices(), [count(&[EXTRA], &["bo"])]);
    registry.leave(EXTRA);
    clock.advance(30);
    registry.tick();
    assert_eq!(registry.following(BO), None);
    assert_eq!(registry.take_follow_notices(), [reply(BO, None)]);
}

#[test]
fn test_follow_ends_when_follower_moves_or_leaves() {
    let (registry, _) = group();
    registry.follow(BO, &person("ada"));
    registry.follow(CY, &person("ada"));
    registry.take_follow_notices();
    registry.join(BO, &person("bo"), "beta", page());
    assert_eq!(registry.following(BO), None);
    assert_eq!(
        registry.take_follow_notices(),
        [reply(BO, None), count(&[ADA], &["cy"])]
    );

    registry.leave(CY);
    assert_eq!(registry.following(CY), None);
    assert_eq!(
        registry.take_follow_notices(),
        [reply(CY, None), count(&[ADA], &[])]
    );
}

#[test]
fn test_follow_notices_reply_again_and_update_counts_for_new_tabs_and_names() {
    let (registry, _) = group();
    let ada = person("ada");
    registry.follow(BO, &ada);
    registry.take_follow_notices();
    registry.follow(BO, &ada);
    assert_eq!(registry.take_follow_notices(), [reply(BO, Some("ada"))]);

    registry.join(EXTRA, &ada, FEATURE, page());
    assert_eq!(registry.take_follow_notices(), [count(&[EXTRA], &["bo"])]);
    registry.set_profile(BO, "Bo Lee", None);
    assert_eq!(
        registry.take_follow_notices(),
        [count(&[ADA, EXTRA], &["Bo Lee"])]
    );

    registry.unfollow(BO);
    assert_eq!(
        registry.take_follow_notices(),
        [reply(BO, None), count(&[ADA, EXTRA], &[])]
    );
}

/// A reconnect rejoins every tab of the person, in no particular order: the tab in use rejoins
/// with input, and an idle tab joining after it without input must not take the view from it.
#[test]
fn test_a_tab_joining_without_input_leaves_the_view_with_the_tab_in_use() {
    let (registry, _) = group();
    let ada = person("ada");
    registry.follow(BO, &ada);
    registry.here(EXTRA, &ada, FEATURE, page(), false, false);
    assert_eq!(
        registry.relay_view(ADA, b"view").map(|(to, _)| to),
        Some(vec![BO])
    );
    assert!(registry.relay_view(EXTRA, b"view").is_none());

    registry.leave(ADA);
    registry.leave(EXTRA);
    registry.here(ConnId(7), &ada, FEATURE, page(), false, true);
    registry.here(ConnId(8), &ada, FEATURE, page(), false, false);
    assert!(registry.relay_view(ConnId(7), b"view").is_some());
    assert!(registry.relay_view(ConnId(8), b"view").is_none());

    // Input in the idle tab makes it the one in use.
    registry.here(ConnId(8), &ada, FEATURE, page(), false, true);
    assert!(registry.relay_view(ConnId(8), b"view").is_some());
    assert!(registry.relay_view(ConnId(7), b"view").is_none());
}

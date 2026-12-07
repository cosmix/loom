use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::registry::MAX_CONNECTIONS;
use super::{colours, Location, PresenceRegistry};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;

pub(super) const FEATURE: &str = "alpha";
const FIRST: ConnId = ConnId(1);
const SECOND: ConnId = ConnId(2);

pub(super) struct Clock(Arc<Mutex<Instant>>);

impl Clock {
    pub(super) fn advance(&self, seconds: u64) {
        *self.0.lock().unwrap() += Duration::from_secs(seconds);
    }
}

pub(super) fn registry() -> (PresenceRegistry, Clock) {
    let now = Arc::new(Mutex::new(Instant::now()));
    let read = Arc::clone(&now);
    (
        PresenceRegistry::new(Arc::new(move || *read.lock().unwrap())),
        Clock(now),
    )
}

pub(super) fn person(id: &str) -> PersonId {
    PersonId(id.to_owned())
}

pub(super) fn page() -> Location {
    Location::page("Overview")
}

#[test]
fn test_grace_expires_at_thirty_seconds() {
    let (registry, clock) = registry();
    let ada = person("ada");
    registry.join(FIRST, &ada, FEATURE, page());
    registry.leave(FIRST);
    assert!(registry.list(FEATURE)[0].away);
    assert!(registry.connections_in(FEATURE).is_empty());

    clock.advance(29);
    assert!(registry.tick().is_empty());
    assert_eq!(registry.list(FEATURE)[0].person, ada);
    clock.advance(1);
    assert_eq!(registry.tick(), vec![ada]);
    assert!(registry.list(FEATURE).is_empty());
    assert!(!registry.lock().features.contains_key(FEATURE));
}

#[test]
fn test_reload_preserves_arrival_slot_and_colour() {
    let (registry, clock) = registry();
    let ada = person("ada");
    registry.join(FIRST, &ada, FEATURE, page());
    let before = registry.list(FEATURE).remove(0);
    registry.leave(FIRST);
    clock.advance(20);
    registry.join(FIRST, &person("bo"), FEATURE, page());
    registry.join(SECOND, &ada, FEATURE, page());

    clock.advance(10);
    assert!(registry.tick().is_empty());
    assert_eq!(registry.list(FEATURE)[0], before);
}

#[test]
fn test_idle_uses_input_and_records_threshold_time() {
    let (registry, clock) = registry();
    let ada = person("ada");
    registry.join(FIRST, &ada, FEATURE, page());
    clock.advance(299);
    registry.here(FIRST, &ada, FEATURE, Location::page("New"), false, false);
    assert!(!registry.list(FEATURE)[0].away);

    clock.advance(5);
    registry.tick();
    assert_eq!(
        registry.list(FEATURE)[0].away_for,
        Some(Duration::from_secs(4))
    );
    registry.touch(FIRST, page());
    assert!(!registry.list(FEATURE)[0].away);
}

#[test]
fn test_away_requires_every_tab_hidden() {
    let (registry, clock) = registry();
    let ada = person("ada");
    registry.join(FIRST, &ada, FEATURE, page());
    registry.join(SECOND, &ada, FEATURE, page());
    registry.here(FIRST, &ada, FEATURE, page(), true, false);
    assert!(!registry.list(FEATURE)[0].away);

    registry.here(SECOND, &ada, FEATURE, page(), true, false);
    clock.advance(7);
    assert_eq!(
        registry.list(FEATURE)[0].away_for,
        Some(Duration::from_secs(7))
    );
    registry.here(FIRST, &ada, FEATURE, page(), true, true);
    assert!(!registry.list(FEATURE)[0].away);
}

#[test]
fn test_display_uses_latest_tab_and_falls_back_when_it_leaves() {
    let (registry, _) = registry();
    let ada = person("ada");
    let other = Location::document("product/alpha/index.md", false);
    registry.join(FIRST, &ada, FEATURE, page());
    registry.set_profile(FIRST, "Ada", Some("https://example.com/ada.png"));
    registry.join(SECOND, &ada, FEATURE, other.clone());
    registry.set_profile(SECOND, "Ada Lovelace", None);
    assert_eq!(registry.list(FEATURE)[0].name, "Ada Lovelace");

    registry.touch(FIRST, page());
    let entry = &registry.list(FEATURE)[0];
    assert_eq!(entry.location, page());
    assert_eq!(entry.name, "Ada");
    assert_eq!(entry.avatar.as_deref(), Some("https://example.com/ada.png"));

    registry.leave(FIRST);
    assert_eq!(registry.list(FEATURE)[0].location, other);
    assert_eq!(registry.connections_in(FEATURE), vec![SECOND]);
}

#[test]
fn test_dirty_coalesces_changes_and_includes_empty_feature() {
    let (registry, clock) = registry();
    let ada = person("ada");
    registry.join(FIRST, &ada, FEATURE, page());
    registry.touch(FIRST, Location::page("New"));
    assert_eq!(registry.take_dirty(), vec![FEATURE]);
    registry.touch(FIRST, Location::page("New"));
    registry.tick();
    assert!(registry.take_dirty().is_empty());

    clock.advance(300);
    registry.tick();
    assert_eq!(registry.take_dirty(), vec![FEATURE]);
    registry.leave(FIRST);
    registry.take_dirty();
    clock.advance(30);
    registry.tick();
    assert_eq!(registry.take_dirty(), vec![FEATURE]);
    assert!(registry.take_dirty().is_empty());
}

#[test]
fn test_tick_returns_people_gone_from_all_features_once() {
    let (registry, clock) = registry();
    let ada = person("ada");
    let bo = person("bo");
    registry.join(FIRST, &ada, FEATURE, page());
    registry.join(FIRST, &ada, "beta", page());
    assert!(registry.connections_in(FEATURE).is_empty());
    assert_eq!(registry.feature_of(FIRST).as_deref(), Some("beta"));
    registry.join(SECOND, &bo, FEATURE, page());
    registry.join(SECOND, &bo, "beta", page());
    registry.leave(SECOND);

    clock.advance(30);
    assert_eq!(registry.tick(), vec![bo]);
    assert!(registry.list(FEATURE).is_empty());
    registry.leave(FIRST);
    clock.advance(30);
    assert_eq!(registry.tick(), vec![ada]);
    assert!(registry.tick().is_empty());
}

#[test]
fn test_claude_uses_latest_running_turn_and_leaves_immediately() {
    let (registry, _) = registry();
    registry.join(FIRST, &person("ada"), FEATURE, page());
    registry.claude_turn_started("t1", "c1", "Draft", FEATURE);
    registry.join(SECOND, &person("bo"), FEATURE, page());
    let list = registry.list(FEATURE);
    assert_eq!(
        list.iter()
            .map(|entry| entry.person.0.as_str())
            .collect::<Vec<_>>(),
        ["ada", "", "bo"]
    );
    assert!(list[1].claude);
    assert_eq!(list[1].name, "Claude");
    assert_eq!(list[1].colour, colours::CLAUDE);
    assert_eq!(list[1].location, Location::chat("c1", "Draft"));

    registry.claude_turn_started("t2", "c2", "Review", FEATURE);
    registry.claude_edited("t1", "draft.md");
    assert_eq!(
        registry.list(FEATURE)[1].location,
        Location::chat("c2", "Review")
    );
    registry.claude_edited("t2", "review.md");
    assert_eq!(
        registry.list(FEATURE)[1].location,
        Location::document("review.md", true)
    );
    registry.claude_turn_ended("t2");
    assert_eq!(
        registry.list(FEATURE)[1].location,
        Location::document("draft.md", true)
    );
    assert_eq!(registry.list(FEATURE)[1].slot, list[1].slot);
    registry.claude_turn_ended("t1");
    assert_eq!(registry.list(FEATURE).len(), 2);

    registry.take_dirty();
    registry.claude_edited("t1", "draft.md");
    registry.claude_turn_ended("unknown");
    assert!(registry.take_dirty().is_empty());
}

#[test]
fn test_claude_last_turn_removes_empty_feature() {
    let (registry, _) = registry();
    registry.claude_turn_started("t1", "c1", "Draft", FEATURE);
    registry.take_dirty();
    registry.claude_turn_ended("t1");
    assert!(!registry.lock().features.contains_key(FEATURE));
    assert_eq!(registry.take_dirty(), vec![FEATURE]);
    assert!(registry.tick().is_empty());
}

#[test]
fn test_slots_outlive_feature_eviction() {
    let (registry, clock) = registry();
    let ada = person("ada");
    let bo = person("bo");
    registry.join(FIRST, &ada, FEATURE, page());
    registry.join(SECOND, &bo, FEATURE, page());
    let ada_slot = registry.slot_of(FEATURE, &ada);
    let bo_slot = registry.slot_of(FEATURE, &bo);
    assert_ne!(ada_slot, bo_slot);
    registry.leave(FIRST);
    registry.leave(SECOND);
    clock.advance(30);
    registry.tick();
    assert_eq!(registry.slot_of(FEATURE, &ada), 0);
    registry.join(FIRST, &ada, FEATURE, page());
    let new_slot = registry.slot_of(FEATURE, &ada);
    assert_ne!(new_slot, ada_slot);
    assert_ne!(new_slot, bo_slot);
}

#[test]
fn test_twenty_visits_have_distinct_colours() {
    let (registry, _) = registry();
    let mut seen = Vec::new();
    for n in 0..20 {
        let who = person(&format!("p{n}"));
        registry.join(ConnId(n), &who, FEATURE, page());
        let colour = registry.colour_of(FEATURE, &who);
        assert!(!seen.contains(&colour), "p{n} repeats a colour");
        seen.push(colour);
    }
    let list = registry.list(FEATURE);
    for (i, a) in list.iter().take(6).enumerate() {
        for b in &list[i + 1..6] {
            assert!(colours::distance(a.colour, b.colour) >= colours::MIN_DISTANCE);
        }
    }
    let absent = person("absent");
    assert_eq!(
        registry.colour_of(FEATURE, &absent).hue,
        colours::hue_of("absent")
    );
}

#[test]
fn test_oversized_location_does_not_replace_valid_report() {
    let (registry, _) = registry();
    registry.join(FIRST, &person("ada"), FEATURE, page());
    registry.take_dirty();
    let oversized = "ä".repeat(4096);
    registry.touch(FIRST, Location::document(oversized, false));
    assert_eq!(registry.list(FEATURE)[0].location, page());
    assert!(registry.take_dirty().is_empty());
}

#[test]
fn test_connection_cap_allows_existing_tabs_to_move() {
    let (registry, _) = registry();
    let ada = person("ada");
    for n in 1..=MAX_CONNECTIONS {
        registry.join(ConnId(n as u64), &ada, FEATURE, page());
    }
    let extra = ConnId(MAX_CONNECTIONS as u64 + 1);
    registry.join(extra, &ada, FEATURE, page());
    assert_eq!(registry.feature_of(extra), None);
    assert_eq!(registry.connections_in(FEATURE).len(), MAX_CONNECTIONS);

    registry.join(FIRST, &ada, "beta", page());
    assert_eq!(registry.connections_in(FEATURE).len(), MAX_CONNECTIONS - 1);
    assert_eq!(registry.connections_in("beta"), vec![FIRST]);

    registry.leave(SECOND);
    registry.join(extra, &ada, FEATURE, page());
    assert_eq!(registry.feature_of(extra).as_deref(), Some(FEATURE));
}

#[test]
fn test_relay_access_reuses_decision_until_expiry_or_membership_change() {
    let (registry, clock) = registry();
    registry.join(FIRST, &person("ada"), FEATURE, page());
    let first = registry.check_relay(FIRST, |_| true).unwrap();
    assert!(registry
        .check_relay(FIRST, |_| panic!("uncached"))
        .is_some());
    clock.advance(1);
    assert!(!registry.permit_current(FIRST, &first));
    assert!(registry.check_relay(FIRST, |_| false).is_none());
    assert!(registry
        .check_relay(FIRST, |_| panic!("uncached denial"))
        .is_none());
    registry.membership_changed(FEATURE);
    let permit = registry.check_relay(FIRST, |_| true).unwrap();
    registry.membership_changed(FEATURE);
    assert!(!registry.permit_current(FIRST, &permit));
    let permit = registry.check_relay(FIRST, |_| true).unwrap();
    registry.leave(FIRST);
    registry.join(FIRST, &person("ada"), FEATURE, page());
    assert!(!registry.permit_current(FIRST, &permit));
    assert!(registry.check_relay(FIRST, |_| false).is_none());
}

#[test]
fn test_membership_change_during_relay_check_discards_result() {
    let (registry, _) = registry();
    registry.join(FIRST, &person("ada"), FEATURE, page());
    let permit = registry.check_relay(FIRST, |feature| {
        registry.membership_changed(feature);
        true
    });
    assert!(permit.is_none());
    assert!(registry.check_relay(FIRST, |_| false).is_none());
}

#[test]
fn test_hidden_input_never_displaces_a_visible_presenter() {
    let (registry, _) = registry();
    let ada = person("ada");
    registry.join(FIRST, &ada, FEATURE, page());
    registry.here(SECOND, &ada, FEATURE, Location::page("hidden"), true, true);
    assert_eq!(registry.list(FEATURE)[0].location, page());
}

#[test]
fn test_twenty_presenters_check_access_once_each_per_second() {
    let (registry, clock) = registry();
    for id in 0..20 {
        registry.join(ConnId(id), &person(&format!("p{id}")), FEATURE, page());
    }
    let mut checks = 0;
    for second in 1..=2 {
        for _ in 0..8 {
            for id in 0..20 {
                let conn = ConnId(id);
                let permit = registry
                    .check_relay(conn, |_| {
                        checks += 1;
                        true
                    })
                    .unwrap();
                assert!(registry.permit_current(conn, &permit));
            }
        }
        assert_eq!(checks, 20 * second);
        clock.advance(1);
    }
}

//! Unit and configured efforts reach the queue entry and its escalations.

use super::ends::{escalate, Escalation};
use super::fill::entry_for;
use crate::models::stage::units::{Lane, UnitSpec};
use crate::units::efforts::LaneEfforts;

fn unit(lane: &str, effort: Option<&str>) -> UnitSpec {
    let spec = serde_json::json!({
        "id": "u1", "owns": ["a"], "brief": "b.md", "lane": lane, "effort": effort,
    });
    serde_json::from_value(spec).unwrap()
}

fn configured() -> LaneEfforts {
    LaneEfforts::new(vec![(Lane::CodexAstra, "xhigh".into())], Some("max".into()))
}

fn climb(entry: &mut crate::units::queue::QueueEntry, to: Escalation) {
    escalate(entry, to, None, chrono::Utc::now(), &configured());
}

#[test]
fn a_unit_effort_stays_on_the_named_lane() {
    let mut entry = entry_for(&unit("codex sol", Some("low")), &configured());
    assert_eq!(entry.effort.as_deref(), Some("low"));
    climb(&mut entry, Escalation::RungUp(Lane::CodexAstra));
    assert_eq!(entry.effort.as_deref(), Some("xhigh"));
    climb(&mut entry, Escalation::Exception);
    assert_eq!(entry.effort.as_deref(), Some("max"));
}

#[test]
fn a_configured_lane_effort_applies_and_a_unit_effort_overrides_it() {
    let entry = entry_for(&unit("codex astra", None), &configured());
    assert_eq!(entry.effort.as_deref(), Some("xhigh"));
    let entry = entry_for(&unit("codex astra", Some("medium")), &configured());
    assert_eq!(entry.effort.as_deref(), Some("medium"));
    let entry = entry_for(&unit("codex astra", None), &LaneEfforts::default());
    assert_eq!(entry.effort.as_deref(), Some("high"));
}

#[test]
fn a_unit_moved_off_the_named_lane_takes_that_lanes_effort() {
    // A luna unit that is not mechanical starts on terra.
    let entry = entry_for(&unit("codex luna", Some("xhigh")), &configured());
    assert_eq!(
        (entry.lane, entry.effort.as_deref()),
        (Lane::CodexTerra, Some("high"))
    );
}

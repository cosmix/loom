//! Admission reads the lane efforts in force at that moment.

use chrono::Utc;

use super::{record, Decision};
use crate::models::stage::units::{Lane, UnitSpec};
use crate::units::decide::ends::{escalate, Escalation};
use crate::units::decide::fill::entry_for;
use crate::units::efforts::LaneEfforts;
use crate::units::queue::{QueueEntry, UnitQueue};

fn unit(lane: &str, effort: Option<&str>) -> UnitSpec {
    let spec = serde_json::json!({
        "id": "u1", "owns": ["a"], "brief": "b.md", "lane": lane, "effort": effort,
    });
    serde_json::from_value(spec).unwrap()
}

fn changed() -> LaneEfforts {
    LaneEfforts::new(vec![(Lane::CodexSol, "low".into())], Some("max".into()))
}

/// The effort of `entry` once it is admitted under `efforts`.
fn admitted(entry: QueueEntry, efforts: &LaneEfforts) -> Option<String> {
    let lane = entry.lane;
    let mut queue = UnitQueue {
        v: 1,
        stage_id: "s".into(),
        unscoped_review_queued: false,
        drained_at: None,
        units: vec![entry],
    };
    let decision = Decision::Admit { lane, shift: None };
    let starts = record(
        &mut queue,
        vec![("u1".into(), decision)],
        Utc::now(),
        efforts,
    );
    starts[0].entry.effort.clone()
}

#[test]
fn a_lane_effort_changed_after_the_fill_applies_at_admission() {
    let entry = entry_for(&unit("codex sol", None), &LaneEfforts::default());
    assert_eq!(admitted(entry, &changed()).as_deref(), Some("low"));
}

#[test]
fn a_plan_effort_still_wins_on_its_planned_lane() {
    let spec = unit("codex sol", Some("medium"));
    let entry = entry_for(&spec, &LaneEfforts::default());
    let efforts = changed().with_plan(std::slice::from_ref(&spec));
    assert_eq!(admitted(entry, &efforts).as_deref(), Some("medium"));
}

#[test]
fn an_exception_entry_takes_the_exception_effort_at_admission() {
    let spec = unit("opus", Some("low"));
    let mut entry = entry_for(&spec, &LaneEfforts::default());
    let efforts = LaneEfforts::default();
    escalate(
        &mut entry,
        Escalation::Exception,
        None,
        Utc::now(),
        &efforts,
    );
    let efforts = changed().with_plan(std::slice::from_ref(&spec));
    assert_eq!(admitted(entry, &efforts).as_deref(), Some("max"));
}

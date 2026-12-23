use std::fs;

use super::super::stage_pass::tests::{at, unit, Fx};
use super::*;
use crate::models::review::Finding;
use crate::models::stage::units::Lane;
use crate::models::stage::AcceptanceCriterion;
use crate::units::bind::ClaudeEnd;
use crate::units::queue::{AttemptEnd, AttemptRecord, UnitKind, UnitState, Verdict};
use crate::verify::review::store::{finding_id, write_round, RecordedFinding, ReviewRound};

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(ToString::to_string).collect()
}

/// The workers of `ids` return with success on the pass at `secs`.
fn succeed(fx: &mut Fx, ids: &[&str], secs: i64) {
    for id in ids {
        fx.start_claude(id);
    }
    let ends: Vec<_> = ids.iter().map(|id| (*id, ClaudeEnd::Returned)).collect();
    fx.end_claude(&ends);
    fx.pass(secs);
}

fn brief_of(fx: &Fx, id: &str) -> String {
    fs::read_to_string(fx.get(id).brief).unwrap()
}

fn two_units() -> Fx {
    Fx::new(vec![
        unit("u1", Lane::Haiku, &["src/a"]),
        unit("u2", Lane::Haiku, &["src/b"]),
    ])
}

#[test]
fn the_unscoped_review_is_queued_once_with_the_stray_paths() {
    let mut fx = two_units();
    *fx.ports.changed.borrow_mut() = strings(&["src/a", "src/z"]);
    succeed(&mut fx, &["u1", "u2"], 0);
    assert!(fx.queue().unscoped_review_queued);
    let ids: Vec<_> = fx.reviews().into_iter().map(|e| e.id).collect();
    assert_eq!(ids, ["review-final"]);
    assert!(brief_of(&fx, "review-final").contains("- src/z\n"));
    fx.pass(1);
    assert_eq!(fx.reviews().len(), 1);
}

#[test]
fn an_absent_stray_file_hides_no_stray_path() {
    let mut fx = two_units();
    *fx.ports.changed.borrow_mut() = strings(&["src/a", "src/z"]);
    *fx.ports.due.borrow_mut() = strings(&["src/a"]);
    succeed(&mut fx, &["u1", "u2"], 0);
    fs::remove_file(attempt::stray_path(&fx.work, &fx.stage.id).unwrap()).unwrap();
    // No writer ends on this tick, so nothing lists the stray paths again.
    succeed(&mut fx, &["review-1"], 1);
    assert!(brief_of(&fx, "review-final").contains("- src/z\n"));
}

const FAMILY: &str = "## Subagents of this unit\n\n1 ran.";

/// A unit that failed natively and runs on Claude as an exception.
fn escalated() -> Fx {
    let fx = Fx::new(vec![unit("u1", Lane::CodexAstra, &["src"])]);
    fx.edit("u1", |entry| {
        entry.kind = UnitKind::Lead;
        entry.lane = Lane::Opus;
        entry.attempt = 2;
        entry.attempts.push(AttemptRecord {
            attempt: 1,
            lane: Lane::CodexAstra.as_str().into(),
            started_at: Some(at(-600)),
            ended_at: at(-300),
            end: AttemptEnd::OwnFailure,
            evidence: None,
        });
    });
    let mut families = fx.ports.families.borrow_mut();
    families.insert("u1".into(), FAMILY.into());
    drop(families);
    fx
}

#[test]
fn a_family_survives_an_escalation_to_claude() {
    let mut fx = escalated();
    *fx.ports.due.borrow_mut() = strings(&["src/a"]);
    succeed(&mut fx, &["u1"], 0);
    assert!(brief_of(&fx, "review-1").contains(FAMILY));
    succeed(&mut fx, &["review-1"], 1);
    let unscoped = format!("Unit u1:\n{FAMILY}");
    assert!(brief_of(&fx, "review-final").contains(&unscoped));

    let mut fx = escalated();
    *fx.ports.due.borrow_mut() = (0..101).map(|n| format!("src/{n}")).collect();
    succeed(&mut fx, &["u1"], 0);
    assert_eq!(fx.reviews().len(), 1, "no scoped review");
    assert!(brief_of(&fx, "review-final").contains(&unscoped));
}

#[test]
fn no_review_is_queued_after_the_unscoped_one() {
    let mut fx = two_units();
    succeed(&mut fx, &["u1", "u2"], 0);
    succeed(&mut fx, &["review-final"], 1);
    assert_eq!(fx.queue().drained_at, Some(at(1)));

    fx.edit("u1", |entry| {
        entry.kind = UnitKind::Fix;
        entry.state = UnitState::Waiting;
        entry.verdict = None;
    });
    fx.pass(2);
    assert_eq!(fx.queue().drained_at, None);
    *fx.ports.due.borrow_mut() = strings(&["src/a"]);
    succeed(&mut fx, &["u1"], 3);
    assert_eq!(fx.get("u1").verdict, Some(Verdict::Passed));
    assert_eq!(fx.reviews().len(), 1);
    assert_eq!(fx.queue().drained_at, Some(at(3)));
}

fn finding(k: usize, file: &str) -> RecordedFinding {
    RecordedFinding {
        id: finding_id(1, k),
        finding: Finding {
            severity: "major".into(),
            file: file.into(),
            line: 7,
            claim: "loses\nan update".into(),
            scenario: None,
            rule: None,
        },
    }
}

#[test]
fn a_review_brief_carries_the_purpose_and_the_open_findings() {
    let mut fx = two_units();
    fx.stage.acceptance = vec![AcceptanceCriterion::Simple("make accept".into())];
    let round = ReviewRound {
        version: store::RECORD_VERSION,
        round: 1,
        agent_id: "agent-1".into(),
        harvested_at: at(-100),
        fingerprint: String::new(),
        base: String::new(),
        behaviour: Default::default(),
        files: Default::default(),
        scope: None,
        malformed: None,
        findings: vec![finding(1, "src/a"), finding(2, "src/b")],
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    };
    write_round(&fx.work, &fx.stage.id, &round).unwrap();
    *fx.ports.due.borrow_mut() = strings(&["src/a"]);
    succeed(&mut fx, &["u1", "u2"], 0);
    succeed(&mut fx, &["review-1"], 1);

    let first = "- F-1-1 (major) src/a:7: loses an update\n";
    let scoped = brief_of(&fx, "review-1");
    let unscoped = brief_of(&fx, "review-final");
    assert!(scoped.contains(first), "{scoped}");
    assert!(!scoped.contains("F-1-2"), "{scoped}");
    for part in [first, "- F-1-2 (major) src/b:7: loses an update\n"] {
        assert!(unscoped.contains(part), "{unscoped}");
    }
    for brief in [scoped, unscoped] {
        assert!(brief.contains("Keep carts whole."), "{brief}");
        assert!(brief.contains("make accept"), "{brief}");
    }
}

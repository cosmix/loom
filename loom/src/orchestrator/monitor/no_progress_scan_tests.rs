use std::path::Path;

use chrono::{DateTime, Utc};
use tempfile::TempDir;

use super::*;
use crate::models::review::{Finding, RulingKind};
use crate::verify::review::store::{
    finding_id, write_round, RecordedFinding, ReviewRound, Ruling, Rulings, RECORD_VERSION,
};

const COMMIT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SESSION: &str = "session-monitor";
const STAGE: &str = "stage-monitor";

#[test]
fn failed_runs_without_a_fingerprint_use_the_counter_fallback() {
    let mut stage = Stage::new("failed runs".to_string(), None);
    stage.retry.failed_runs = 8;
    stage.retry.failed_runs_fingerprint = None;

    let observation = failed_runs_observation(&stage, "session-monitor");

    assert_eq!(observation.fingerprint, "failed-runs");
    assert_eq!(observation.repeat_count, 8);
    assert_eq!(
        observation.escalation,
        Some(CompletionEscalation::NoProgress)
    );
}

struct Fx {
    temp: TempDir,
    stage: Stage,
    watch: CompletionBlockerWatch,
}

impl Fx {
    fn new() -> Self {
        let mut stage = Stage::new("completion monitor".to_string(), None);
        stage.id = STAGE.to_string();
        stage.status = StageStatus::Executing;
        stage.session = Some(SESSION.to_string());
        stage.plan_version = 2;
        Self {
            temp: TempDir::new().unwrap(),
            stage,
            watch: CompletionBlockerWatch::default(),
        }
    }

    fn work(&self) -> &Path {
        self.temp.path()
    }

    fn scan(&mut self) -> BlockerScan {
        self.scan_at(0)
    }

    fn scan_at(&mut self, seconds: i64) -> BlockerScan {
        self.watch.scan_with(
            std::slice::from_ref(&self.stage),
            self.temp.path(),
            at(seconds),
            |_| Some(COMMIT.to_string()),
        )
    }

    fn round(&self, round: ReviewRound) {
        write_round(self.work(), STAGE, &round).unwrap();
    }

    /// Rounds `1..=count`, unscoped, each raising one finding that stays open.
    fn open_rounds(&self, count: u32) {
        for number in 1..=count {
            self.round(finding_round(number));
        }
    }
}

fn at(seconds: i64) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-09-14T10:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
        + chrono::Duration::seconds(seconds)
}

fn empty_round(number: u32) -> ReviewRound {
    ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: "reviewer".into(),
        harvested_at: at(i64::from(number) * 60),
        fingerprint: "sha256:0000".into(),
        base: String::new(),
        behaviour: Default::default(),
        files: Default::default(),
        malformed: None,
        scope: None,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    }
}

fn finding_round(number: u32) -> ReviewRound {
    let mut round = empty_round(number);
    round.findings.push(RecordedFinding {
        id: finding_id(number, 1),
        finding: Finding {
            severity: "minor".into(),
            file: "src/a.rs".into(),
            line: 1,
            claim: "panics".into(),
            scenario: Some("empty input".into()),
            rule: None,
        },
    });
    round
}

/// A round that resolves the finding of every round in `raised`.
fn resolving_round(number: u32, raised: std::ops::RangeInclusive<u32>) -> ReviewRound {
    let mut round = empty_round(number);
    round.resolved = raised.map(|raised| finding_id(raised, 1)).collect();
    round
}

fn scoped(mut round: ReviewRound) -> ReviewRound {
    round.scope = Some(vec!["src/a.rs".into()]);
    round
}

fn review_cap_event(rounds: u32, last: u32) -> MonitorEvent {
    MonitorEvent::CompletionBlocked {
        stage_id: STAGE.into(),
        session_id: SESSION.into(),
        fingerprint: format!("review-round-{last}"),
        repeat_count: rounds,
        escalation: CompletionEscalation::ReviewNoProgress,
    }
}

#[test]
fn eight_failed_runs_emit_no_progress_once() {
    let mut fx = Fx::new();
    fx.stage.retry.failed_runs = 8;
    fx.stage.retry.failed_runs_fingerprint = Some("abc".into());

    let first = fx.scan();
    let second = fx.scan();

    let expected = MonitorEvent::CompletionBlocked {
        stage_id: STAGE.into(),
        session_id: SESSION.into(),
        fingerprint: "abc".into(),
        repeat_count: 8,
        escalation: CompletionEscalation::NoProgress,
    };
    assert_eq!(first.events, vec![expected]);
    assert!(first.owned_stage_ids.contains(STAGE));
    assert!(second.events.is_empty());
    assert!(second.owned_stage_ids.contains(STAGE));
}

#[test]
fn seven_failed_runs_emit_nothing() {
    let mut fx = Fx::new();
    fx.stage.retry.failed_runs = 7;

    let scan = fx.scan();

    assert!(scan.events.is_empty());
    assert!(scan.owned_stage_ids.is_empty());
}

#[test]
fn an_unreadable_checkpoint_does_not_hide_no_progress() {
    let mut fx = Fx::new();
    std::fs::write(fx.work().join("handoffs"), "not a directory").unwrap();
    assert!(load_trusted_session_checkpoint(STAGE, SESSION, fx.work()).is_err());
    fx.stage.retry.failed_runs = 8;

    let scan = fx.scan();

    assert!(matches!(
        scan.events.as_slice(),
        [MonitorEvent::CompletionBlocked {
            escalation: CompletionEscalation::NoProgress,
            ..
        }]
    ));
}

#[test]
fn four_open_full_rounds_emit_the_review_cap() {
    let mut fx = Fx::new();
    fx.open_rounds(3);
    assert!(fx.scan().events.is_empty());
    fx.round(finding_round(4));

    let scan = fx.scan();

    assert_eq!(scan.events, vec![review_cap_event(4, 4)]);
    assert!(scan.owned_stage_ids.contains(STAGE));
}

#[test]
fn a_fourth_round_that_resolves_everything_emits_nothing() {
    let mut fx = Fx::new();
    fx.open_rounds(3);
    fx.round(resolving_round(4, 1..=3));

    assert!(fx.scan().events.is_empty());
}

#[test]
fn scoped_rounds_count_for_the_file_they_review() {
    let mut fx = Fx::new();
    fx.round(scoped(finding_round(1)));
    fx.round(scoped(finding_round(2)));
    fx.round(finding_round(3));
    fx.round(finding_round(4));

    let scan = fx.scan();

    assert_eq!(scan.events, vec![review_cap_event(4, 4)]);
    assert!(scan.owned_stage_ids.contains(STAGE));
}

#[test]
fn rounds_before_the_release_stop_counting() {
    let mut fx = Fx::new();
    fx.open_rounds(4);
    fx.stage.retry.review_release_at = Some(finding_round(2).harvested_at);

    assert!(fx.scan().events.is_empty());
}

#[test]
fn a_plan_version_one_stage_never_emits_the_review_cap() {
    let mut fx = Fx::new();
    fx.open_rounds(4);
    fx.stage.plan_version = 1;

    assert!(fx.scan().events.is_empty());
}

#[test]
fn a_scoped_resolution_clears_a_standing_cap_on_the_next_scan() {
    let mut fx = Fx::new();
    fx.open_rounds(4);
    assert_eq!(fx.scan().events, vec![review_cap_event(4, 4)]);
    fx.round(scoped(resolving_round(5, 1..=4)));

    let scan = fx.scan();

    assert!(scan.events.is_empty());
    assert!(scan.owned_stage_ids.is_empty());
}

#[test]
fn an_escalation_is_emitted_again_until_the_cause_clears() {
    let mut fx = Fx::new();
    fx.open_rounds(4);
    assert_eq!(fx.scan_at(0).events, vec![review_cap_event(4, 4)]);
    assert!(fx.scan_at(29).events.is_empty());

    assert_eq!(fx.scan_at(30).events, vec![review_cap_event(4, 4)]);
    assert!(fx.scan_at(35).events.is_empty());
    fx.stage.retry.review_release_at = Some(at(3600));
    let released = fx.scan_at(90);

    assert!(released.events.is_empty());
    assert!(released.owned_stage_ids.is_empty());
}

#[test]
fn a_ruling_that_closes_the_last_finding_clears_a_standing_cap() {
    let mut fx = Fx::new();
    fx.open_rounds(4);
    assert_eq!(fx.scan().events, vec![review_cap_event(4, 4)]);
    let rulings = Rulings {
        rulings: (1..=4)
            .map(|round| Ruling {
                finding: finding_id(round, 1),
                ruling: RulingKind::Dismiss,
                target_stage: None,
                dispute: 1,
            })
            .collect(),
        ..Rulings::default()
    };
    let path = fx.work().join("reviews").join(STAGE).join("rulings.json");
    std::fs::write(path, serde_json::to_string(&rulings).unwrap()).unwrap();

    let scan = fx.scan();

    assert!(scan.events.is_empty());
    assert!(scan.owned_stage_ids.is_empty());
}

#[test]
fn churn_below_the_cap_is_not_reloaded_while_the_key_is_unchanged() {
    let mut fx = Fx::new();
    fx.open_rounds(3);
    fx.round(resolving_round(4, 1..=3));
    assert!(fx.scan().events.is_empty());
    let fourth = fx.work().join("reviews").join(STAGE).join("round-4.json");
    std::fs::remove_file(fourth).unwrap();
    fx.round(finding_round(4));

    let cached = fx.scan();
    fx.watch = CompletionBlockerWatch::default();
    let fresh = fx.scan();

    assert!(cached.events.is_empty());
    assert_eq!(fresh.events, vec![review_cap_event(4, 4)]);
}

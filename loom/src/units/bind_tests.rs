use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::PathBuf;
use std::time::SystemTime;

use chrono::Duration;
use serde_json::{json, Value};
use tempfile::TempDir;

use super::*;
use crate::models::stage::units::Lane;
use crate::units::queue::{UnitKind, QUEUE_VERSION};
use crate::units::token::{self, ClaimToken};

const STAGE: &str = "stage-a";
const SESSION: &str = "session-a";
const PARENT: &str = "parent-a";
const DEVELOPER: &str = "loom-software-developer";
const ENGINEER: &str = "loom-software-engineer";
const NO_UNIT: &str = "Carry on with the work.";

fn at(seconds: i64) -> DateTime<Utc> {
    let base: DateTime<Utc> = "2026-12-06T10:00:00Z".parse().unwrap();
    base + Duration::seconds(seconds)
}

fn head(unit: &str, attempt: u32) -> String {
    token::prompt_head(STAGE, unit, attempt, "briefs/unit.md")
}

fn entry(unit: &str) -> QueueEntry {
    QueueEntry {
        id: unit.into(),
        kind: UnitKind::Implement,
        lane: Lane::Haiku,
        agent_type: Some(DEVELOPER.into()),
        model: Some("haiku".into()),
        effort: Some("high".into()),
        brief: "briefs/unit.md".into(),
        plan_brief: "briefs/unit.md".into(),
        after: Vec::new(),
        owns: Vec::new(),
        check: Vec::new(),
        scope: None,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state: UnitState::Admitted,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: Vec::new(),
    }
}

fn started(unit: &str, worker: Worker) -> QueueEntry {
    QueueEntry {
        state: UnitState::Started,
        started_at: Some(at(0)),
        worker: Some(worker),
        ..entry(unit)
    }
}

fn claude(agent: &str) -> Worker {
    Worker::Claude {
        agent_id: agent.into(),
    }
}

fn unbound(since: i64) -> Worker {
    Worker::Unbound {
        agent_type: DEVELOPER.into(),
        since: at(since),
    }
}

fn unbound_start(unit: &str, since: i64) -> UnboundStart {
    UnboundStart {
        unit_id: unit.into(),
        agent_type: DEVELOPER.into(),
        since: at(since),
    }
}

fn binding(unit: &str, agent: &str, started_at: i64) -> Binding {
    Binding {
        unit_id: unit.into(),
        agent_id: agent.into(),
        started_at: at(started_at),
    }
}

fn queue_of(units: Vec<QueueEntry>) -> UnitQueue {
    UnitQueue {
        v: QUEUE_VERSION,
        stage_id: STAGE.into(),
        unscoped_review_queued: false,
        drained_at: None,
        units,
    }
}

struct Fixture {
    _dir: TempDir,
    work: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let work = dir.path().canonicalize().unwrap();
        Self { _dir: dir, work }
    }

    fn admit(&self, unit: &str, admitted_at: i64) {
        let token = ClaimToken {
            unit_id: unit.into(),
            attempt: 1,
            kind: UnitKind::Implement,
            agent_type: DEVELOPER.into(),
            model: Some("haiku".into()),
            effort: Some("high".into()),
            prompt_head: head(unit, 1),
            scope: None,
            admitted_at: at(admitted_at),
        };
        token::write(&self.work, STAGE, &token).unwrap();
    }

    /// Admits the unit at 0 and claims it at `claimed_at`.
    fn claim(&self, unit: &str, claimed_at: i64) {
        self.admit(unit, 0);
        token::claim(&self.work, STAGE, unit).unwrap().unwrap();
        let dir = token::claimed_dir(&self.work, STAGE).unwrap();
        let file = File::options()
            .write(true)
            .open(dir.join(format!("{unit}.json")))
            .unwrap();
        file.set_modified(SystemTime::from(at(claimed_at))).unwrap();
    }

    fn transcript(&self, agent: &str) -> PathBuf {
        let project = self.work.join("claude-project").join(PARENT);
        project
            .join("subagents")
            .join(format!("agent-{agent}.jsonl"))
    }

    fn write_transcript(&self, agent: &str, first_line: &str) {
        let path = self.transcript(agent);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let attachment = json!({
            "type": "attachment",
            "attachment": {"type": "queued_command", "prompt": "Execute the stage."},
            "isSidechain": true,
            "agentId": agent,
        });
        let content = format!("{first_line}\nDo the unit.");
        let prompt = json!({"type": "user", "message": {"role": "user", "content": content}});
        fs::write(path, format!("{attachment}\n{prompt}\n")).unwrap();
    }

    fn start_row(&self, agent: &str, agent_type: &str, session: &str, started: i64) {
        let dir = self.work.join("subagents").join(STAGE);
        fs::create_dir_all(&dir).unwrap();
        let ts = at(started).format("%Y-%m-%dT%H:%M:%S.000Z");
        let path = json!(self.transcript(agent));
        // agent_id first, as the start hook writes it.
        let row = format!(
            r#"{{"agent_id":"{agent}","agent_type":"{agent_type}","stage_id":"{STAGE}","parent_session_id":"{PARENT}","loom_session_id":"{session}","ts":"{ts}","worker_transcript_path":{path}}}"#
        );
        append(&dir.join("starts.jsonl"), &row);
    }

    /// A developer's start row in `SESSION` and its transcript.
    fn start(&self, agent: &str, started: i64, first_line: &str) {
        self.write_transcript(agent, first_line);
        self.start_row(agent, DEVELOPER, SESSION, started);
    }

    fn hand_back(&self, agent: &str) {
        let row: Value = json!({
            "type": "assistant",
            "message": {"content": [{
                "type": "tool_use",
                "id": "call-1",
                "name": "SubagentHandback",
                "input": {"message": "done"},
            }]},
        });
        append(&self.transcript(agent), &row.to_string());
    }

    fn bind(&self, queue: &UnitQueue, now: i64) -> BindReport {
        bind_starts(&self.work, STAGE, SESSION, queue, at(now)).unwrap()
    }
}

fn append(path: &Path, line: &str) {
    let file = OpenOptions::new().create(true).append(true).open(path);
    writeln!(file.unwrap(), "{line}").unwrap();
}

#[test]
fn two_units_of_one_type_bind_by_prompt_head() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.claim("u2", 10);
    fixture.start("a1", 11, &head("u2", 1));
    fixture.start("a2", 11, &head("u1", 1));
    let report = fixture.bind(&queue_of(vec![entry("u1"), entry("u2")]), 12);
    let expected = BindReport {
        bindings: vec![binding("u2", "a1", 11), binding("u1", "a2", 11)],
        ..BindReport::default()
    };
    assert_eq!(report, expected);
}

#[test]
fn a_start_older_than_the_admission_never_binds() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.start("a1", -1, &head("u1", 1));
    let report = fixture.bind(&queue_of(vec![entry("u1")]), 12);
    assert_eq!(report, BindReport::default());
}

#[test]
fn a_start_in_the_second_of_the_admission_binds() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    let mut token = token::claimed(&fixture.work, STAGE).unwrap().remove(0);
    token.admitted_at = at(10) + Duration::milliseconds(400);
    token::write(&fixture.work, STAGE, &token).unwrap();
    token::claim(&fixture.work, STAGE, "u1").unwrap().unwrap();
    // The hook wrote 10.9 as 10.000.
    fixture.start("a1", 10, &head("u1", 1));
    let report = fixture.bind(&queue_of(vec![entry("u1")]), 12);
    assert_eq!(report.bindings, [binding("u1", "a1", 10)]);
}

#[test]
fn a_start_of_another_agent_type_never_binds() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.write_transcript("a1", &head("u1", 1));
    fixture.start_row("a1", ENGINEER, SESSION, 11);
    let report = fixture.bind(&queue_of(vec![entry("u1")]), 12);
    assert_eq!(report, BindReport::default());
}

#[test]
fn an_agent_held_by_an_entry_is_not_bound_again() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.start("a1", 11, &head("u1", 1));
    let queue = queue_of(vec![entry("u1"), started("u2", claude("a1"))]);
    assert_eq!(fixture.bind(&queue, 12), BindReport::default());
}

#[test]
fn a_symlinked_transcript_leaves_the_entry_unbound() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.start("a1", 11, &head("u1", 1));
    let real = fixture.work.join("elsewhere.jsonl");
    fs::rename(fixture.transcript("a1"), &real).unwrap();
    std::os::unix::fs::symlink(&real, fixture.transcript("a1")).unwrap();
    // A second row of the type keeps the pairing out of the way.
    fixture.start("a2", 11, NO_UNIT);

    let queue = queue_of(vec![entry("u1")]);
    assert_eq!(fixture.bind(&queue, 12), BindReport::default());
    let expected = BindReport {
        unbound: vec![unbound_start("u1", 10)],
        unread_rows: vec!["a1".into(), "a2".into()],
        ..BindReport::default()
    };
    assert_eq!(fixture.bind(&queue, 131), expected);
}

#[test]
fn a_late_start_claims_the_token_given_back() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    assert!(token::give_back(&fixture.work, STAGE, "u1").unwrap());
    fixture.start("a1", 210, &head("u1", 1));
    let report = fixture.bind(&queue_of(vec![entry("u1")]), 211);
    assert_eq!(report.bindings, [binding("u1", "a1", 210)]);
    assert_eq!(token::claimed(&fixture.work, STAGE).unwrap().len(), 1);
    assert_eq!(token::claim(&fixture.work, STAGE, "u1").unwrap(), None);
}

#[test]
fn a_claim_with_no_start_is_given_back_after_the_grace() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    let queue = queue_of(vec![entry("u1")]);
    assert_eq!(fixture.bind(&queue, 129), BindReport::default());
    let expected = BindReport {
        give_backs: vec!["u1".into()],
        ..BindReport::default()
    };
    assert_eq!(fixture.bind(&queue, 131), expected);
}

#[test]
fn a_token_of_another_attempt_or_state_is_ignored() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    let retried = QueueEntry {
        attempt: 2,
        ..entry("u1")
    };
    let waiting = QueueEntry {
        state: UnitState::Waiting,
        ..entry("u1")
    };
    for unit in [retried, waiting] {
        assert_eq!(
            fixture.bind(&queue_of(vec![unit]), 131),
            BindReport::default()
        );
    }
}

#[test]
fn a_start_of_the_type_keeps_the_token_claimed() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.start_row("a1", DEVELOPER, SESSION, 11);
    let mut queue = queue_of(vec![entry("u1")]);
    let report = fixture.bind(&queue, 310);
    assert!(report.give_backs.is_empty());
    assert_eq!(report.unbound, [unbound_start("u1", 10)]);
    assert_eq!(report.unread_rows, ["a1"]);
    // The only entry and the only row of the type are paired in the same call.
    assert_eq!(report.bindings, [binding("u1", "a1", 11)]);
    apply_report(&mut queue, &report);
    assert_eq!(queue.units[0].worker, Some(claude("a1")));
}

#[test]
fn a_start_outside_the_window_does_not_hold_the_token() {
    let fixture = Fixture::new();
    fixture.claim("u1", 700);
    fixture.start("a1", 100, NO_UNIT);
    let report = fixture.bind(&queue_of(vec![entry("u1")]), 821);
    assert_eq!(report.give_backs, ["u1"]);
    assert!(report.unbound.is_empty());
}

#[test]
fn a_row_of_an_earlier_attempt_never_stands_in_for_another_unit() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    // u2's first attempt started in u1's window, failed and was requeued.
    fixture.start("a1", 11, &head("u2", 1));
    let retried = QueueEntry {
        attempt: 2,
        state: UnitState::Waiting,
        ..entry("u2")
    };
    let report = fixture.bind(&queue_of(vec![entry("u1"), retried]), 131);
    let expected = BindReport {
        give_backs: vec!["u1".into()],
        ..BindReport::default()
    };
    assert_eq!(report, expected);
}

#[test]
fn one_unbound_entry_and_one_unbound_row_are_paired() {
    let fixture = Fixture::new();
    fixture.start("a1", 11, NO_UNIT);
    let mut queue = queue_of(vec![entry("u1")]);
    let first = BindReport {
        unbound: vec![unbound_start("u1", 10)],
        ..BindReport::default()
    };
    apply_report(&mut queue, &first);
    assert_eq!(queue.units[0].worker, Some(unbound(10)));

    let report = fixture.bind(&queue, 140);
    let expected = BindReport {
        bindings: vec![binding("u1", "a1", 11)],
        ..BindReport::default()
    };
    assert_eq!(report, expected);
    apply_report(&mut queue, &report);
    assert_eq!(queue.units[0].worker, Some(claude("a1")));
    assert_eq!(queue.units[0].started_at, Some(at(11)));
}

#[test]
fn a_claim_inside_its_grace_holds_off_the_pairing() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.claim("u2", 20);
    // One worker started, and it may be either unit's.
    fixture.start("a1", 21, NO_UNIT);
    let mut queue = queue_of(vec![entry("u1"), entry("u2")]);

    let report = fixture.bind(&queue, 131);
    assert!(report.bindings.is_empty(), "{:?}", report.bindings);
    assert_eq!(report.unbound, [unbound_start("u1", 10)]);
    apply_report(&mut queue, &report);

    fixture.hand_back("a1");
    assert_eq!(fixture.bind(&queue, 132), BindReport::default());
    let report = fixture.bind(&queue, 141);
    assert!(report.bindings.is_empty() && report.give_backs.is_empty());
    assert_eq!(report.unbound, [unbound_start("u2", 20)]);
}

#[test]
fn two_unbound_entries_of_one_type_end_together() {
    let fixture = Fixture::new();
    fixture.start("a1", 11, NO_UNIT);
    fixture.start("a2", 11, NO_UNIT);
    let queue = queue_of(vec![started("u1", unbound(10)), started("u2", unbound(10))]);
    fixture.hand_back("a1");
    assert_eq!(fixture.bind(&queue, 140), BindReport::default());
    fixture.hand_back("a2");
    let expected = BindReport {
        ended: vec![
            ("u1".into(), ClaudeEnd::Returned),
            ("u2".into(), ClaudeEnd::Returned),
        ],
        ..BindReport::default()
    };
    assert_eq!(fixture.bind(&queue, 140), expected);
}

#[test]
fn an_unbound_entry_of_a_replaced_session_is_lost() {
    let fixture = Fixture::new();
    fixture.write_transcript("a1", NO_UNIT);
    fixture.start_row("a1", DEVELOPER, "old-session", 11);
    let report = fixture.bind(&queue_of(vec![started("u1", unbound(10))]), 140);
    let expected = BindReport {
        ended: vec![("u1".into(), ClaudeEnd::Lost)],
        ..BindReport::default()
    };
    assert_eq!(report, expected);
}

#[test]
fn a_started_entry_of_a_replaced_session_is_lost() {
    let fixture = Fixture::new();
    fixture.write_transcript("a1", &head("u1", 1));
    fixture.start_row("a1", DEVELOPER, "old-session", 11);
    let report = fixture.bind(&queue_of(vec![started("u1", claude("a1"))]), 12);
    assert_eq!(report.ended, [("u1".into(), ClaudeEnd::Lost)]);
}

#[test]
fn a_handed_back_worker_has_returned() {
    let fixture = Fixture::new();
    fixture.start("a1", 11, &head("u1", 1));
    fixture.hand_back("a1");
    let report = fixture.bind(&queue_of(vec![started("u1", claude("a1"))]), 12);
    assert_eq!(report.ended, [("u1".into(), ClaudeEnd::Returned)]);
}

#[test]
fn a_running_worker_has_not_ended() {
    let fixture = Fixture::new();
    fixture.start("a1", 11, &head("u1", 1));
    let report = fixture.bind(&queue_of(vec![started("u1", claude("a1"))]), 12);
    assert_eq!(report, BindReport::default());
}

#[test]
fn a_silent_worker_with_no_evidence_is_reported_failed() {
    let fixture = Fixture::new();
    fixture.start_row("a1", DEVELOPER, SESSION, 11);
    let day = 86_400;
    let report = fixture.bind(&queue_of(vec![started("u1", claude("a1"))]), day);
    assert!(
        matches!(report.ended.as_slice(), [(unit, ClaudeEnd::Failed(_))] if unit == "u1"),
        "{:?}",
        report.ended
    );
}

#[test]
fn an_unreadable_start_ledger_is_an_error() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    let queue = queue_of(vec![entry("u1"), started("u2", claude("a2"))]);
    fixture.start("a2", 11, &head("u2", 1));
    let ledger = fixture
        .work
        .join("subagents")
        .join(STAGE)
        .join("starts.jsonl");
    let real = fixture.work.join("real-starts.jsonl");
    fs::rename(&ledger, &real).unwrap();
    std::os::unix::fs::symlink(&real, &ledger).unwrap();
    // Read as "no rows", it would give u1 back and lose the running u2.
    let error = bind_starts(&fixture.work, STAGE, SESSION, &queue, at(131)).unwrap_err();
    assert!(error.to_string().contains("starts.jsonl"), "{error:#}");
}

#[test]
fn apply_report_starts_bound_and_unbound_entries() {
    let mut queue = queue_of(vec![entry("u1"), entry("u2")]);
    let report = BindReport {
        bindings: vec![binding("u1", "a1", 11)],
        unbound: vec![unbound_start("u2", 10)],
        ..BindReport::default()
    };
    apply_report(&mut queue, &report);
    let seen: Vec<_> = queue
        .units
        .iter()
        .map(|unit| (unit.state, unit.worker.clone(), unit.started_at))
        .collect();
    let expected = [
        (UnitState::Started, Some(claude("a1")), Some(at(11))),
        (UnitState::Started, Some(unbound(10)), Some(at(10))),
    ];
    assert_eq!(seen, expected);
}

#[test]
fn apply_report_ignores_an_entry_no_longer_admitted() {
    let ended = |unit: &str| QueueEntry {
        state: UnitState::Ended,
        ..entry(unit)
    };
    let before = queue_of(vec![ended("u1"), started("u2", claude("a2")), ended("u3")]);
    let mut queue = before.clone();
    let report = BindReport {
        bindings: vec![binding("u1", "a9", 11), binding("u2", "a9", 11)],
        unbound: vec![unbound_start("u2", 10), unbound_start("u3", 10)],
        ..BindReport::default()
    };
    apply_report(&mut queue, &report);
    assert_eq!(queue, before);
}

#[test]
fn a_start_naming_an_unbound_unit_binds_it_outside_the_window() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.start("a9", 60, NO_UNIT);
    fixture.start("a8", 61, NO_UNIT);
    fixture.start("a1", 200, &head("u1", 1));
    fixture.hand_back("a9");
    fixture.hand_back("a8");
    let mut queue = queue_of(vec![started("u1", unbound(10))]);

    let report = fixture.bind(&queue, 201);
    assert_eq!(report.bindings, [binding("u1", "a1", 200)]);
    assert!(report.ended.is_empty(), "{:?}", report.ended);
    apply_report(&mut queue, &report);
    assert_eq!(queue.units[0].worker, Some(claude("a1")));
}

#[test]
fn a_start_naming_a_unit_replaces_the_row_paired_by_elimination() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.start("a9", 60, NO_UNIT);
    fixture.start("a1", 200, &head("u1", 1));
    fixture.hand_back("a9");
    let mut queue = queue_of(vec![started("u1", claude("a9"))]);

    let report = fixture.bind(&queue, 201);
    assert!(report.ended.is_empty(), "{:?}", report.ended);
    apply_report(&mut queue, &report);
    assert_eq!(queue.units[0].worker, Some(claude("a1")));
    assert_eq!(queue.units[0].started_at, Some(at(200)));
}

#[test]
fn a_worker_bound_by_its_prompt_is_not_replaced() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.start("a1", 11, &head("u1", 1));
    fixture.start("a2", 60, &head("u1", 1));
    let queue = queue_of(vec![started("u1", claude("a1"))]);
    assert_eq!(fixture.bind(&queue, 61), BindReport::default());
}

#[test]
fn an_unreadable_start_later_than_the_window_still_explains_the_claim() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.start_row("a1", DEVELOPER, SESSION, 200);
    let report = fixture.bind(&queue_of(vec![entry("u1")]), 250);
    assert!(report.give_backs.is_empty(), "{:?}", report.give_backs);
    assert_eq!(report.unbound, [unbound_start("u1", 10)]);
    assert_eq!(report.bindings, [binding("u1", "a1", 200)]);
}

#[test]
fn late_unreadable_starts_keep_an_unbound_entry_running() {
    let fixture = Fixture::new();
    fixture.claim("u1", 10);
    fixture.start_row("a1", DEVELOPER, SESSION, 200);
    fixture.start_row("a2", DEVELOPER, SESSION, 201);
    let mut queue = queue_of(vec![entry("u1")]);
    let report = fixture.bind(&queue, 250);
    assert_eq!(report.unbound, [unbound_start("u1", 10)]);
    apply_report(&mut queue, &report);
    let next = fixture.bind(&queue, 260);
    assert!(next.ended.is_empty(), "{:?}", next.ended);
}

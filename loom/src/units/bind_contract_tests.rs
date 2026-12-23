//! Contracts of stage claude-units; written by its contract writer.
//! Binding Claude start rows to their queue entries: by prompt head for every
//! agent type, when the prompt row cannot be read, and across sessions.

use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use tempfile::TempDir;

use super::bind::{apply_report, bind_starts, BindReport, Binding, ClaudeEnd, UnboundStart};
use super::queue::{QueueEntry, UnitKind, UnitQueue, UnitState, Worker};
use super::token::{self, ClaimToken};
use crate::models::stage::units::Lane;

const STAGE: &str = "stage-a";
const SESSION: &str = "session-a";
const PARENT: &str = "parent-a";
const DEVELOPER: &str = "loom-software-developer";
const UNREADABLE: &str = "Carry on with the work.";

/// Seconds after the base time.
const CLAIM: i64 = 10;
const START: i64 = 11;
const IN_GRACE: i64 = 20;
const PAST_GRACE: i64 = CLAIM + 121;

fn at(offset_secs: i64) -> DateTime<Utc> {
    let base: DateTime<Utc> = "2026-12-01T10:00:00Z".parse().expect("a literal time");
    base + Duration::seconds(offset_secs)
}

fn brief(unit: &str) -> String {
    format!("briefs/{unit}.md")
}

fn head(unit: &str) -> String {
    token::prompt_head(STAGE, unit, 1, &brief(unit))
}

/// An admitted first attempt of a Claude unit.
fn entry(unit: &str, agent_type: &str, kind: UnitKind, lane: Lane) -> QueueEntry {
    QueueEntry {
        id: unit.to_owned(),
        kind,
        lane,
        agent_type: Some(agent_type.to_owned()),
        model: None,
        effort: None,
        brief: brief(unit),
        plan_brief: brief(unit),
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

fn developer(unit: &str) -> QueueEntry {
    entry(unit, DEVELOPER, UnitKind::Implement, Lane::Haiku)
}

fn queue_of(units: Vec<QueueEntry>) -> UnitQueue {
    UnitQueue {
        v: super::queue::QUEUE_VERSION,
        stage_id: STAGE.to_owned(),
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
        let dir = TempDir::new().expect("a temporary work directory");
        let work = dir.path().canonicalize().expect("a canonical work path");
        Self { _dir: dir, work }
    }

    /// Writes the entry's admitted token and claims it at `CLAIM`.
    fn claim(&self, unit: &QueueEntry, model: Option<&str>, effort: Option<&str>) {
        let admitted = ClaimToken {
            unit_id: unit.id.clone(),
            attempt: unit.attempt,
            kind: unit.kind,
            agent_type: unit.agent_type.clone().expect("a Claude entry"),
            model: model.map(str::to_owned),
            effort: effort.map(str::to_owned),
            prompt_head: head(&unit.id),
            scope: None,
            admitted_at: at(0),
        };
        token::write(&self.work, STAGE, &admitted).expect("the token is written");
        token::claim(&self.work, STAGE, &unit.id)
            .expect("the claim succeeds")
            .expect("the token was admitted");
        let claimed = token::claimed_dir(&self.work, STAGE)
            .expect("the claimed directory")
            .join(format!("{}.json", unit.id));
        let file = File::options().write(true).open(claimed);
        file.expect("the claimed file opens")
            .set_modified(std::time::SystemTime::from(at(CLAIM)))
            .expect("the claim time is set");
    }

    fn claim_developer(&self, unit: &str) -> QueueEntry {
        let entry = developer(unit);
        self.claim(&entry, Some("haiku"), Some("high"));
        entry
    }

    fn transcript(&self, agent: &str) -> PathBuf {
        self.work
            .join("claude-project")
            .join(PARENT)
            .join("subagents")
            .join(format!("agent-{agent}.jsonl"))
    }

    /// The start row of `agent` at `START`, and its transcript: the parent's
    /// queued instruction, then the prompt row beginning with `first_line`.
    fn start(&self, agent: &str, agent_type: &str, session: &str, first_line: &str) {
        let path = self.transcript(agent);
        fs::create_dir_all(path.parent().expect("a parent")).expect("transcript directory");
        let attachment = json!({
            "type": "attachment",
            "attachment": {
                "type": "queued_command",
                "prompt": "Read the signal file and execute the stage.",
            },
            "isSidechain": true,
            "agentId": agent,
        });
        let content = format!("{first_line}\n\nDo the unit.");
        let prompt = json!({"type": "user", "message": {"role": "user", "content": content}});
        fs::write(&path, format!("{attachment}\n{prompt}\n")).expect("the transcript");

        let starts = self.work.join("subagents").join(STAGE);
        fs::create_dir_all(&starts).expect("the starts directory");
        let ts = at(START).format("%Y-%m-%dT%H:%M:%S.000Z");
        let worker = json!(path.to_str().expect("a UTF-8 path"));
        let row = format!(
            "{{\"agent_id\":\"{agent}\",\"agent_type\":\"{agent_type}\",\
             \"stage_id\":\"{STAGE}\",\"parent_session_id\":\"{PARENT}\",\
             \"loom_session_id\":\"{session}\",\"ts\":\"{ts}\",\
             \"worker_transcript_path\":{worker}}}"
        );
        append(&starts.join("starts.jsonl"), &row);
    }

    fn hand_back(&self, agent: &str) {
        let row = json!({
            "type": "assistant",
            "message": {"role": "assistant", "content": [{
                "type": "tool_use",
                "id": "call-1",
                "name": "SubagentHandback",
                "input": {"message": "done"},
            }]},
        });
        append(&self.transcript(agent), &row.to_string());
    }

    fn bind(&self, session: &str, queue: &UnitQueue, now: i64) -> BindReport {
        bind_starts(&self.work, STAGE, session, queue, at(now)).expect("bind_starts")
    }

    /// The unit ids under `admitted/` and under `claimed/`.
    fn tokens(&self) -> (Vec<String>, Vec<String>) {
        let ids = |tokens: Vec<ClaimToken>| tokens.into_iter().map(|t| t.unit_id).collect();
        (
            ids(token::admitted(&self.work, STAGE).expect("admitted tokens")),
            ids(token::claimed(&self.work, STAGE).expect("claimed tokens")),
        )
    }
}

fn append(path: &Path, line: &str) {
    let file = OpenOptions::new().create(true).append(true).open(path);
    writeln!(file.expect("the file opens"), "{line}").expect("the line is appended");
}

fn binding(unit: &str, agent: &str) -> Binding {
    Binding {
        unit_id: unit.to_owned(),
        agent_id: agent.to_owned(),
        started_at: at(START),
    }
}

fn unbound_developer(unit: &str) -> UnboundStart {
    UnboundStart {
        unit_id: unit.to_owned(),
        agent_type: DEVELOPER.to_owned(),
        since: at(CLAIM),
    }
}

#[test]
fn same_type_units_bind_by_prompt_head() {
    let fixture = Fixture::new();
    let queue = queue_of(vec![
        fixture.claim_developer("u1"),
        fixture.claim_developer("u2"),
    ]);
    fixture.start("a1", DEVELOPER, SESSION, &head("u2"));
    fixture.start("a2", DEVELOPER, SESSION, &head("u1"));

    let report = fixture.bind(SESSION, &queue, IN_GRACE);

    let mut bindings = report.bindings;
    bindings.sort_by(|left, right| left.unit_id.cmp(&right.unit_id));
    assert_eq!(
        bindings,
        vec![binding("u1", "a2"), binding("u2", "a1")],
        "each unit binds to the start whose prompt names it, at the start's time"
    );
    assert!(report.give_backs.is_empty(), "a token was given back");
    assert!(report.unbound.is_empty(), "an entry was reported unbound");
    assert!(report.ended.is_empty(), "a worker was reported ended");
}

type AgentCase = (
    &'static str,
    UnitKind,
    Lane,
    Option<&'static str>,
    Option<&'static str>,
);

const AGENT_CASES: [AgentCase; 5] = [
    (
        DEVELOPER,
        UnitKind::Implement,
        Lane::Haiku,
        Some("haiku"),
        Some("high"),
    ),
    (
        "loom-software-engineer",
        UnitKind::Implement,
        Lane::Sonnet,
        Some("sonnet"),
        Some("medium"),
    ),
    (
        "loom-senior-software-engineer",
        UnitKind::Implement,
        Lane::Opus,
        Some("opus"),
        Some("medium"),
    ),
    (
        "loom-lead-engineer",
        UnitKind::Lead,
        Lane::Opus,
        Some("opus"),
        Some("medium"),
    ),
    (
        "loom-code-reviewer",
        UnitKind::Review,
        Lane::Opus,
        None,
        None,
    ),
];

#[test]
fn each_agent_type_binds_by_prompt_head() {
    for (agent_type, kind, lane, model, effort) in AGENT_CASES {
        let fixture = Fixture::new();
        let unit = entry("u1", agent_type, kind, lane);
        fixture.claim(&unit, model, effort);
        fixture.start("a1", agent_type, SESSION, &head("u1"));

        let report = fixture.bind(SESSION, &queue_of(vec![unit]), IN_GRACE);

        assert_eq!(
            report.bindings,
            vec![binding("u1", "a1")],
            "no binding by prompt head for agent type {agent_type}"
        );
    }
}

/// The call past the grace: both entries unbound, both tokens kept.
fn assert_both_unbound(fixture: &Fixture, report: &BindReport) {
    assert!(report.bindings.is_empty(), "bound: {:?}", report.bindings);
    assert!(
        report.give_backs.is_empty(),
        "a give-back would spawn the unit twice: {:?}",
        report.give_backs
    );
    let (admitted, claimed) = fixture.tokens();
    assert!(admitted.is_empty(), "back under admitted/: {admitted:?}");
    assert_eq!(claimed, ["u1", "u2"], "both tokens stay claimed");
    let mut unbound = report.unbound.clone();
    unbound.sort_by(|left, right| left.unit_id.cmp(&right.unit_id));
    assert_eq!(
        unbound,
        vec![unbound_developer("u1"), unbound_developer("u2")],
        "both entries become unbound since their claim"
    );
    let mut unread = report.unread_rows.clone();
    unread.sort();
    assert_eq!(unread, ["a1", "a2"], "both unread rows are listed");
    assert!(report.ended.is_empty(), "ended: {:?}", report.ended);
}

#[test]
fn an_unreadable_first_row_neither_stalls_nor_spawns_twice() {
    let fixture = Fixture::new();
    let mut queue = queue_of(vec![
        fixture.claim_developer("u1"),
        fixture.claim_developer("u2"),
    ]);
    fixture.start("a1", DEVELOPER, SESSION, UNREADABLE);
    fixture.start("a2", DEVELOPER, SESSION, UNREADABLE);

    let report = fixture.bind(SESSION, &queue, PAST_GRACE);
    assert_both_unbound(&fixture, &report);

    apply_report(&mut queue, &report);
    let unbound = Some(Worker::Unbound {
        agent_type: DEVELOPER.to_owned(),
        since: at(CLAIM),
    });
    for unit in &queue.units {
        assert_eq!(unit.state, UnitState::Started, "{} not started", unit.id);
        assert_eq!(unit.worker, unbound, "{} is not unbound", unit.id);
    }

    fixture.hand_back("a1");
    let one = fixture.bind(SESSION, &queue, PAST_GRACE + 5);
    assert!(
        one.ended.is_empty(),
        "ended while a worker of the type still runs: {:?}",
        one.ended
    );

    fixture.hand_back("a2");
    let mut ended = fixture.bind(SESSION, &queue, PAST_GRACE + 10).ended;
    ended.sort_by(|left, right| left.0.cmp(&right.0));
    assert_eq!(
        ended,
        vec![
            ("u1".to_owned(), ClaudeEnd::Returned),
            ("u2".to_owned(), ClaudeEnd::Returned),
        ],
        "both entries end once both workers have handed back"
    );
}

#[test]
fn a_symlinked_transcript_binds_nothing() {
    let fixture = Fixture::new();
    let queue = queue_of(vec![fixture.claim_developer("u1")]);
    fixture.start("a1", DEVELOPER, SESSION, &head("u1"));
    let linked = fixture.transcript("a1");
    let real = fixture.work.join("elsewhere.jsonl");
    fs::rename(&linked, &real).expect("the transcript moves");
    std::os::unix::fs::symlink(&real, &linked).expect("the symlink");
    // A lone unbound entry and a lone unbound row of its type are paired after
    // the grace. A second unreadable row of the type keeps that pairing out, so
    // only reading through the symlink could bind u1.
    fixture.start("a2", DEVELOPER, SESSION, UNREADABLE);

    let early = fixture.bind(SESSION, &queue, IN_GRACE);
    assert!(early.bindings.is_empty(), "bound: {:?}", early.bindings);
    assert!(early.unbound.is_empty(), "unbound inside the grace");

    let late = fixture.bind(SESSION, &queue, PAST_GRACE);
    assert!(late.bindings.is_empty(), "bound: {:?}", late.bindings);
    assert_eq!(
        late.unbound,
        vec![unbound_developer("u1")],
        "u1 becomes unbound after the grace"
    );
    assert!(late.give_backs.is_empty(), "u1's token was given back");
    let (admitted, claimed) = fixture.tokens();
    assert!(admitted.is_empty(), "back under admitted/: {admitted:?}");
    assert_eq!(claimed, ["u1"], "u1's token stays claimed");
}

#[test]
fn a_replaced_session_loses_its_workers() {
    let fixture = Fixture::new();
    let mut unit = developer("u1");
    unit.state = UnitState::Started;
    unit.started_at = Some(at(START));
    unit.worker = Some(Worker::Claude {
        agent_id: "a1".to_owned(),
    });
    let queue = queue_of(vec![unit]);
    fixture.start("a1", DEVELOPER, "session-old", &head("u1"));

    let replaced = fixture.bind("session-new", &queue, IN_GRACE);
    assert_eq!(
        replaced.ended,
        vec![("u1".to_owned(), ClaudeEnd::Lost)],
        "the worker of a replaced session is lost"
    );

    let held = fixture.bind("session-old", &queue, IN_GRACE);
    assert!(
        held.ended.is_empty(),
        "a running worker of the holding session ended: {:?}",
        held.ended
    );
}

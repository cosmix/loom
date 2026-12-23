//! Contracts of stage dispatch; written by its contract writer.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use chrono::{Duration, Utc};
use tempfile::TempDir;

use crate::models::stage::units::Lane;
use crate::models::stage::{AcceptanceCriterion, Implementer, Stage, StageStatus};
use crate::units::queue::{
    self, AttemptEnd, AttemptRecord, QueueEntry, StartRefusal, UnitKind, UnitQueue, UnitState,
    Verdict, Worker,
};
use crate::units::request::{request_unit, FixRequest};
use crate::utils::sha256_hex;

const STAGE: &str = "dispatch-unit";
const SESSION: &str = "session-lead";
const BRIEF: &[u8] = b"Fix the failing parser check.\n";

struct Fx {
    _tmp: TempDir,
    work: PathBuf,
    brief: PathBuf,
    stage: Stage,
}

fn fx() -> Fx {
    let tmp = TempDir::new().expect("temp dir");
    let repo = tmp.path().canonicalize().expect("canonical").join("repo");
    let work = repo.join(".loom").join("work");
    let worktree = repo.join(".worktrees").join(STAGE);
    fs::create_dir_all(&work).expect("work dir");
    fs::create_dir_all(&worktree).expect("worktree");
    let brief = worktree.join("fix-brief.md");
    fs::write(&brief, BRIEF).expect("brief file");
    let stage = Stage {
        id: STAGE.to_string(),
        worktree: Some(STAGE.to_string()),
        status: StageStatus::Executing,
        session: Some(SESSION.to_string()),
        ..Stage::default()
    };
    Fx {
        _tmp: tmp,
        work,
        brief,
        stage,
    }
}

fn commands(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("cargo test case_{n}")).collect()
}

fn criteria(check: &[String]) -> Vec<AcceptanceCriterion> {
    check
        .iter()
        .map(|command| AcceptanceCriterion::Simple(command.clone()))
        .collect()
}

impl Fx {
    fn request(&self, unit: &str) -> FixRequest {
        FixRequest {
            unit_id: unit.to_string(),
            brief_path: self.brief.clone(),
            brief_sha256: sha256_hex(BRIEF),
            mechanical: false,
            check: commands(2),
        }
    }

    fn call(&self, request: &FixRequest) -> Result<String, String> {
        request_unit(&self.work, &self.stage, SESSION, request)
    }

    fn seed(&self, units: Vec<QueueEntry>) {
        queue::update(&self.work, STAGE, |q| {
            q.units = units;
            q.drained_at = Some(Utc::now());
            Ok(())
        })
        .expect("seed the queue");
    }

    fn queue(&self) -> UnitQueue {
        queue::load(&self.work, STAGE)
            .expect("readable queue")
            .expect("a queue file")
    }

    fn entry(&self, id: &str) -> QueueEntry {
        let mut found: Vec<_> = self.queue().units;
        found.retain(|entry| entry.id == id);
        assert_eq!(found.len(), 1, "exactly one entry of id {id}");
        found.remove(0)
    }

    fn queue_bytes(&self) -> Vec<u8> {
        let dir = queue::stage_dir(&self.work, STAGE).expect("stage dir");
        fs::read(dir.join("queue.json")).expect("queue.json")
    }

    fn attempts_dir(&self) -> PathBuf {
        queue::stage_dir(&self.work, STAGE)
            .expect("stage dir")
            .join("attempts")
    }
}

fn entry(id: &str, kind: UnitKind) -> QueueEntry {
    QueueEntry {
        id: id.to_string(),
        kind,
        lane: Lane::Sonnet,
        agent_type: None,
        model: None,
        effort: None,
        brief: format!("briefs/{id}.md"),
        plan_brief: format!("briefs/{id}.md"),
        after: Vec::new(),
        owns: Vec::new(),
        check: Vec::new(),
        scope: None,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state: UnitState::Waiting,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: Vec::new(),
    }
}

fn ended(id: &str, kind: UnitKind, verdict: Verdict) -> QueueEntry {
    let mut ended = entry(id, kind);
    ended.state = UnitState::Ended;
    ended.verdict = Some(verdict);
    ended
}

fn refused_for(seconds: i64) -> Option<StartRefusal> {
    Some(StartRefusal {
        since: Utc::now() - Duration::seconds(seconds),
        text: "the native start is refused".to_string(),
    })
}

fn assert_brief_copy(fx: &Fx, queued: &QueueEntry, case: &str) {
    assert_eq!(
        queued.brief, queued.plan_brief,
        "{case}: brief == plan_brief"
    );
    let path = fx
        .work
        .join(&queued.brief)
        .canonicalize()
        .unwrap_or_else(|error| panic!("{case}: brief copy missing: {error}"));
    let work = fx.work.canonicalize().expect("canonical work dir");
    assert!(
        path.starts_with(work),
        "{case}: brief lies under the work dir"
    );
    let bytes = fs::read(path).expect("brief copy");
    assert_eq!(bytes, BRIEF, "{case}: brief copy holds the request's bytes");
}

fn assert_fix_on_claude(queued: &QueueEntry, lane: Lane, case: &str) {
    let (agent, model) = match lane {
        Lane::Haiku => ("loom-software-developer", "haiku"),
        _ => ("loom-software-engineer", "sonnet"),
    };
    assert_eq!(queued.kind, UnitKind::Fix, "{case}: kind");
    assert_eq!(queued.lane, lane, "{case}: lane");
    assert_eq!(
        queued.lane.provider(),
        Implementer::Claude,
        "{case}: provider"
    );
    assert_eq!(
        queued.agent_type.as_deref(),
        Some(agent),
        "{case}: agent type"
    );
    assert_eq!(queued.model.as_deref(), Some(model), "{case}: model");
    assert_eq!(queued.state, UnitState::Waiting, "{case}: state");
}

fn new_unit_case(mechanical: bool, lane: Lane, case: &str) {
    let fx = fx();
    fx.seed(vec![ended("other", UnitKind::Implement, Verdict::Passed)]);
    let mut request = fx.request("fix-1");
    request.mechanical = mechanical;
    request.check = commands(8);
    assert_eq!(fx.call(&request), Ok("fix-1".to_string()), "{case}: id");
    let queued = fx.entry("fix-1");
    assert_fix_on_claude(&queued, lane, case);
    assert_eq!(queued.mechanical, mechanical, "{case}: mechanical");
    assert_eq!(queued.attempt, 1, "{case}: attempt");
    assert_eq!(queued.check, criteria(&request.check), "{case}: checks");
    assert_brief_copy(&fx, &queued, case);
    assert_eq!(fx.queue().drained_at, None, "{case}: drained_at cleared");
}

fn takeover_case(seeded: QueueEntry, others: Vec<QueueEntry>, case: &str) {
    let fx = fx();
    let mut units = vec![seeded.clone()];
    units.extend(others.clone());
    fx.seed(units);
    let request = fx.request("w1");
    assert_eq!(fx.call(&request), Ok("w1".to_string()), "{case}: id");
    let queued = fx.entry("w1");
    assert_fix_on_claude(&queued, Lane::Sonnet, case);
    assert_eq!(queued.attempt, seeded.attempt + 1, "{case}: attempt");
    assert_eq!(queued.owns, seeded.owns, "{case}: owns kept");
    assert_eq!(queued.after, seeded.after, "{case}: after kept");
    assert_eq!(queued.attempts, seeded.attempts, "{case}: attempts kept");
    assert_eq!(queued.same_rung_requeues, 0, "{case}: same_rung_requeues");
    assert_eq!(queued.verdict, None, "{case}: verdict cleared");
    assert_eq!(queued.worker, None, "{case}: worker cleared");
    assert_eq!(queued.started_at, None, "{case}: started_at cleared");
    assert_eq!(queued.ready_since, None, "{case}: ready_since cleared");
    assert_eq!(queued.refused, None, "{case}: refused cleared");
    assert_eq!(queued.check, criteria(&request.check), "{case}: checks");
    assert_brief_copy(&fx, &queued, case);
    let after = fx.queue();
    assert_eq!(after.drained_at, None, "{case}: drained_at cleared");
    assert_eq!(after.units.len(), others.len() + 1, "{case}: entry count");
    for other in &others {
        assert_eq!(&fx.entry(&other.id), other, "{case}: other entry unchanged");
    }
}

fn undecided_codex_entry() -> QueueEntry {
    let mut seeded = ended("w1", UnitKind::Implement, Verdict::Undecided);
    seeded.lane = Lane::CodexTerra;
    seeded.attempt = 2;
    seeded.same_rung_requeues = 1;
    seeded.after = vec!["w0".to_string()];
    seeded.owns = vec!["src/parser.rs".to_string()];
    seeded.worker = Some(Worker::Native {
        invocation_id: "invocation-1".to_string(),
    });
    seeded.started_at = Some(Utc::now() - Duration::seconds(300));
    seeded.ready_since = Some(Utc::now() - Duration::seconds(400));
    seeded.attempts = vec![AttemptRecord {
        attempt: 1,
        lane: "codex terra".to_string(),
        started_at: None,
        ended_at: Utc::now() - Duration::seconds(600),
        end: AttemptEnd::OwnFailure,
        evidence: None,
    }];
    seeded
}

fn takeover_cases() {
    let exhausted = ended("w1", UnitKind::Implement, Verdict::Exhausted);
    takeover_case(exhausted, Vec::new(), "exhausted takeover");

    let mut dependent = entry("w2", UnitKind::Implement);
    dependent.after = vec!["w1".to_string()];
    let prior = ended("w0", UnitKind::Implement, Verdict::Passed);
    takeover_case(
        undecided_codex_entry(),
        vec![prior, dependent],
        "undecided codex takeover",
    );

    let mut stuck = entry("w1", UnitKind::Implement);
    stuck.lane = Lane::CodexTerra;
    stuck.refused = refused_for(120);
    takeover_case(stuck, Vec::new(), "long refused takeover");
}

fn assert_refused(seeded: QueueEntry, edit: impl FnOnce(&mut FixRequest), case: &str) {
    let fx = fx();
    fx.seed(vec![seeded]);
    let before = fx.queue_bytes();
    let mut request = fx.request("w1");
    edit(&mut request);
    let outcome = fx.call(&request);
    assert!(outcome.is_err(), "{case}: must be refused, got {outcome:?}");
    assert_eq!(fx.queue_bytes(), before, "{case}: queue.json unchanged");
    let written = fs::read_dir(fx.attempts_dir()).map_or(0, |dir| dir.count());
    assert_eq!(written, 0, "{case}: no attempt file written");
}

fn refused_entry_cases() {
    let fresh = entry("w1", UnitKind::Implement);
    assert_refused(fresh.clone(), |_| {}, "waiting without refusal");
    let mut recent = fresh.clone();
    recent.refused = refused_for(5);
    assert_refused(recent, |_| {}, "waiting, refused 5 seconds ago");
    let mut started = fresh;
    started.state = UnitState::Started;
    started.started_at = Some(Utc::now());
    assert_refused(started, |_| {}, "started");
    let passed = ended("w1", UnitKind::Implement, Verdict::Passed);
    assert_refused(passed, |_| {}, "passed");
    let review = entry("w1", UnitKind::Review);
    assert_refused(review, |_| {}, "waiting review");
    let reviewed = ended("w1", UnitKind::Review, Verdict::Passed);
    assert_refused(reviewed, |_| {}, "passed review");
}

/// Each request is refused for its own content: the entry could be taken over.
fn refused_input_cases() {
    let takeable = ended("w1", UnitKind::Implement, Verdict::Exhausted);
    assert_refused(takeable.clone(), |r| r.check = commands(9), "nine checks");
    assert_refused(
        takeable.clone(),
        |r| r.check = vec!["cargo test\ncargo build".to_string()],
        "check with a newline",
    );
    assert_refused(
        takeable.clone(),
        |r| r.brief_sha256 = sha256_hex(b"other bytes"),
        "sha256 mismatch",
    );
    assert_refused(takeable, |r| r.unit_id = "A/b".to_string(), "unit id A/b");
}

#[test]
fn fix_request_queues_a_fix_entry_on_claude() {
    new_unit_case(false, Lane::Sonnet, "new unit");
    new_unit_case(true, Lane::Haiku, "new mechanical unit");
    takeover_cases();
    refused_entry_cases();
    refused_input_cases();
}

#[test]
fn a_fix_brief_is_never_written_through_a_symlink() {
    let control = fx();
    control.seed(Vec::new());
    let outcome = control.call(&control.request("fix-1"));
    assert_eq!(outcome, Ok("fix-1".to_string()), "control: no link");

    let fx = fx();
    fx.seed(Vec::new());
    let attempts = fx.attempts_dir();
    if attempts.symlink_metadata().is_ok() {
        fs::remove_dir_all(&attempts).expect("remove attempts dir");
    }
    let target = TempDir::new().expect("target dir");
    symlink(target.path(), &attempts).expect("symlink");
    let before = fx.queue_bytes();

    let outcome = fx.call(&fx.request("fix-1"));
    assert!(outcome.is_err(), "linked attempts dir: got {outcome:?}");
    let written = fs::read_dir(target.path()).expect("target").count();
    assert_eq!(written, 0, "linked attempts dir: target stays empty");
    let kind = attempts.symlink_metadata().expect("link").file_type();
    assert!(kind.is_symlink(), "linked attempts dir: link stays a link");
    assert_eq!(fx.queue_bytes(), before, "linked attempts dir: queue.json");
}

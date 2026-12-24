use std::cell::{Cell, RefCell};

use anyhow::bail;
use chrono::Duration;
use tempfile::TempDir;

use super::super::fake_ports::{ended_result, FakePorts};
use super::super::ports::{ClaudeWorker, NativeStart};
use super::*;
use crate::host_verify::test_jobs::{TestResult, TestState};
use crate::models::stage::units::{Lane, UnitFacts, UnitSpec};
use crate::models::stage::{Implementers, StageStatus, TruthCheck};
use crate::native_worker::admission::AdmissionOutcome;
use crate::native_worker::model::{CancelRequest, NativeUnitState};
use crate::quota::{ProviderQuota, QuotaSnapshot};
use crate::units::admission::{AdmissionState, Ceilings, ProviderAdmission, TickFacts};
use crate::units::attempt::{load_check_run, load_evidence, save_check_run, Rerun};
use crate::units::bind::BindReport;
use crate::units::decide::fill::{entry_for, LEAD_AGENT};
use crate::units::place::{PlaceView, Placement, ProviderView};
use crate::units::queue::{self, AttemptEnd, AttemptRecord, UnitKind, REFUSED_GRACE_SECS};
use crate::units::throttle::ClaudeRead;

const STAGE: &str = "checks";
const SCRIPT: &str = "./check.sh";
const RUNNER: &str = "cargo test --lib";
const BY_NAME: &str = "cargo test -- --exact tests::beta_fails";
const FAIL: (i32, &str, &str) = (1, "boom\n", "");
const PASS: (i32, &str, &str) = (0, "", "");

fn at(secs: i64) -> DateTime<Utc> {
    DateTime::UNIX_EPOCH + Duration::days(20_000) + Duration::seconds(secs)
}

macro_rules! cargo_output {
    ($exit:literal, $scenario:literal) => {
        (
            $exit,
            include_str!(concat!(
                "../../../testrun/fixtures/cargo-test/",
                $scenario,
                ".stdout"
            )),
            include_str!(concat!(
                "../../../testrun/fixtures/cargo-test/",
                $scenario,
                ".stderr"
            )),
        )
    };
}

/// (exit code, stdout, stderr) of a recorded `cargo test` run.
fn recorded(scenario: &str) -> (i32, &'static str, &'static str) {
    match scenario {
        "no-match" => cargo_output!(0, "no-match"),
        "one-pass" => cargo_output!(0, "one-pass"),
        "one-fail.nocolor" => cargo_output!(101, "one-fail.nocolor"),
        "build-error" => cargo_output!(101, "build-error"),
        other => panic!("no recorded run {other}"),
    }
}

fn simple(command: &str) -> AcceptanceCriterion {
    AcceptanceCriterion::Simple(command.to_string())
}

fn mapped(yaml: &str) -> AcceptanceCriterion {
    let check: TruthCheck = crate::yaml::from_str(yaml).unwrap();
    AcceptanceCriterion::Extended(check)
}

/// A writer that started at `since` and owns `src/<id>.rs`.
fn writer(id: &str, since: i64) -> QueueEntry {
    let mut entry = entry_for(
        &UnitSpec {
            id: id.to_string(),
            owns: vec![format!("src/{id}.rs")],
            creates: Vec::new(),
            changes: Vec::new(),
            brief: format!("briefs/{id}.md"),
            after: Vec::new(),
            lane: Lane::Haiku,
            effort: None,
            facts: UnitFacts::default(),
            check: Vec::new(),
            why: String::new(),
        },
        &Default::default(),
    );
    entry.state = UnitState::Started;
    entry.started_at = Some(at(since));
    entry
}

/// A writer whose worker returned and whose check has not run.
fn returned(id: &str, since: i64, check: Vec<AcceptanceCriterion>) -> QueueEntry {
    let mut entry = writer(id, since);
    entry.check = check;
    to_check(&mut entry);
    entry
}

fn to_check(entry: &mut QueueEntry) {
    entry.state = UnitState::Ended;
    entry.verdict = Some(Verdict::Checking);
}

fn pass_entry(entry: &mut QueueEntry, ended: i64) {
    entry.state = UnitState::Ended;
    entry.verdict = Some(Verdict::Passed);
    entry.attempts.push(AttemptRecord {
        attempt: entry.attempt,
        lane: entry.lane.as_str().to_string(),
        started_at: entry.started_at,
        ended_at: at(ended),
        end: AttemptEnd::Passed,
        evidence: None,
    });
}

struct Fx {
    root: TempDir,
    work: PathBuf,
    stage: Stage,
    ports: FakePorts,
}

impl Fx {
    fn new(entries: Vec<QueueEntry>) -> Self {
        let root = TempDir::new().unwrap();
        let work = root.path().join(".loom/work");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(root.path().join(".worktrees").join(STAGE).join("web")).unwrap();
        let mut stage = Stage::new(STAGE.to_string(), None);
        stage.id = STAGE.to_string();
        stage.worktree = Some(STAGE.to_string());
        stage.status = StageStatus::Executing;
        let fx = Self {
            root,
            work,
            stage,
            ports: FakePorts::default(),
        };
        fx.add(entries);
        fx
    }

    fn add(&self, entries: Vec<QueueEntry>) {
        queue::update(&self.work, STAGE, |queue| {
            queue.units.extend(entries);
            Ok(())
        })
        .unwrap();
    }

    fn edit(&self, id: &str, change: impl FnOnce(&mut QueueEntry)) {
        queue::update(&self.work, STAGE, |queue| {
            change(queue.units.iter_mut().find(|entry| entry.id == id).unwrap());
            Ok(())
        })
        .unwrap();
    }

    fn get(&self, id: &str) -> QueueEntry {
        let queue = queue::load(&self.work, STAGE).unwrap().unwrap();
        queue.units.into_iter().find(|e| e.id == id).unwrap()
    }

    fn verdict(&self, id: &str) -> Option<Verdict> {
        self.get(id).verdict
    }

    /// The stored check run of the entry's first attempt.
    fn run(&self, id: &str) -> CheckRun {
        load_check_run(&self.work, STAGE, id, 1).unwrap().unwrap()
    }

    fn drive_on(&self, ports: &dyn UnitPorts, secs: i64) -> Vec<String> {
        // A fresh set per pass: nothing in memory outlives a tick.
        let mut warned = HashSet::new();
        let (root, now) = (self.root.path(), at(secs));
        queue::update(&self.work, STAGE, |queue| {
            drive_checks(
                ports,
                &mut warned,
                &self.work,
                &self.stage,
                root,
                queue,
                now,
            )
        })
        .unwrap()
    }

    /// One pass; what it submits then runs until `finish` or `cancel`.
    fn drive(&self, secs: i64) -> Vec<String> {
        let finished = self.drive_on(&self.ports, secs);
        self.mark_running();
        finished
    }

    fn mark_running(&self) {
        let mut results = self.ports.results.borrow_mut();
        for (id, _) in self.ports.submitted.borrow().iter() {
            results.entry(id.clone()).or_insert_with(|| {
                let mut result = ended_result(TestState::Running, None, at(0), at(0));
                result.finished_at = None;
                result
            });
        }
    }

    fn submissions(&self) -> usize {
        self.ports.submitted.borrow().len()
    }

    fn command(&self, index: usize) -> String {
        self.ports.submitted.borrow()[index].1.command.clone()
    }

    fn job_id(&self, index: usize) -> String {
        self.ports.submitted.borrow()[index].0.clone()
    }

    fn put(&self, index: usize, result: TestResult, stdout: &str, stderr: &str) {
        let id = self.job_id(index);
        let streams = (stdout.to_string(), stderr.to_string());
        let log = format!("{stdout}{stderr}");
        self.ports.results.borrow_mut().insert(id.clone(), result);
        self.ports.streams.borrow_mut().insert(id.clone(), streams);
        self.ports.logs.borrow_mut().insert(id, log);
    }

    /// Submission `index` exited with (exit code, stdout, stderr).
    fn finish(&self, index: usize, (exit, out, err): (i32, &str, &str), span: (i64, i64)) {
        let result = ended_result(TestState::Exited, Some(exit), at(span.0), at(span.1));
        self.put(index, result, out, err);
    }

    fn finish_recorded(&self, index: usize, scenario: &str, span: (i64, i64)) {
        self.finish(index, recorded(scenario), span);
    }

    fn cancel(&self, index: usize, reason: &str) {
        let mut result = ended_result(TestState::Cancelled, None, at(0), at(0));
        result.reason = Some(reason.to_string());
        self.put(index, result, "", "");
    }

    /// `u1` with the whole command failed once already and `rerun` to submit.
    fn store_rerun(&self, command: &str, expected: u64) {
        let run = CheckRun {
            unit_id: "u1".to_string(),
            attempt: 1,
            commands: vec![CheckCommand {
                job_id: None,
                result: None,
                rerun: Some(Rerun {
                    command: command.to_string(),
                    expected,
                }),
            }],
            confirming: true,
            void_confirmations: 0,
            first_failure: Some("boom".to_string()),
            worker_ended_at: at(0),
            lost_runs: 0,
            contract_writer_seen: false,
        };
        save_check_run(&self.work, STAGE, &run).unwrap();
    }

    fn own_failures(&self, id: &str) -> usize {
        let attempts = self.get(id).attempts;
        let own = attempts.iter().filter(|a| a.end == AttemptEnd::OwnFailure);
        own.count()
    }

    fn assert_escalated(&self, id: &str) {
        let entry = self.get(id);
        assert_eq!(self.own_failures(id), 1, "{:?}", entry.attempts);
        assert_eq!(entry.state, UnitState::Waiting);
        assert_eq!((entry.lane, entry.attempt), (Lane::Sonnet, 2));
    }
}

fn one(command: &str) -> Fx {
    Fx::new(vec![returned("u1", -60, vec![simple(command)])])
}

#[test]
fn the_check_is_submitted_as_the_twelve_job_limit_allows() {
    let eight = || (0..8).map(|n| simple(&format!("./c{n}.sh"))).collect();
    let fx = Fx::new(vec![
        returned("u1", -60, eight()),
        returned("u2", -60, eight()),
    ]);
    fx.drive(0);
    assert_eq!(fx.submissions(), 12);
    fx.drive(1);
    assert_eq!(fx.submissions(), 12, "no room while the twelve run");
    for index in 0..12 {
        fx.finish(index, PASS, (1, 2));
    }
    assert_eq!(fx.drive(3), ["u1"]);
    assert_eq!(fx.submissions(), 16);
}

#[test]
fn a_check_runs_from_the_stages_working_directory() {
    for (working_dir, expected) in [(Some("web"), "web"), (None, ".")] {
        let mut fx = one(SCRIPT);
        fx.stage.working_dir = working_dir.map(str::to_string);
        fx.drive(0);
        let request = fx.ports.submitted.borrow()[0].1.clone();
        assert_eq!(request.dir, Path::new(expected));
        assert_eq!(request.stage_id, STAGE);
        assert_eq!(request.timeout_secs, 300);
        assert_eq!(request.tag.as_deref(), Some("unit u1 attempt 1"));
        assert!(!request.exclusive);
    }
}

#[test]
fn a_map_checks_timeout_and_exclusive_mark_reach_the_request() {
    let check = mapped("command: ./check.sh\ntimeout_secs: 900\nexclusive: true\n");
    let fx = Fx::new(vec![returned("u1", -60, vec![check])]);
    fx.drive(0);
    fx.finish(0, FAIL, (1, 2));
    fx.drive(3);
    fx.drive(4);
    for (_, request) in fx.ports.submitted.borrow().iter() {
        assert_eq!((request.timeout_secs, request.exclusive), (900, true));
    }
    assert_eq!(fx.submissions(), 2, "the rerun keeps the mark");
}

#[test]
fn a_passed_check_passes_the_unit_and_a_refused_one_too() {
    let fx = Fx::new(vec![
        returned("u1", -60, vec![simple(SCRIPT)]),
        returned("u2", -50, vec![simple("./all.sh")]),
    ]);
    fx.drive(0);
    fx.finish(0, PASS, (1, 5));
    let mut refused = ended_result(TestState::Refused, None, at(1), at(1));
    refused.reason = Some("the command is a full run".to_string());
    fx.put(1, refused, "", "");
    assert_eq!(fx.drive(10), ["u1", "u2"]);
    for (id, summary) in [("u1", "check passed"), ("u2", "the command is a full run")] {
        let entry = fx.get(id);
        assert_eq!(entry.verdict, Some(Verdict::Passed));
        let [record] = entry.attempts.as_slice() else {
            panic!("one record: {:?}", entry.attempts);
        };
        assert_eq!(record.end, AttemptEnd::Passed);
        assert_eq!(
            record.ended_at,
            at(0),
            "the worker's end, not the verdict's"
        );
        let evidence = load_evidence(&fx.work, record.evidence.as_deref().unwrap());
        assert!(evidence.unwrap().unwrap().summary.contains(summary));
    }
    assert!(fx.drive(11).is_empty());
}

#[test]
fn a_run_that_selects_no_test_does_not_pass() {
    let fx = one(RUNNER);
    fx.drive(0);
    fx.finish_recorded(0, "no-match", (1, 2));
    fx.drive(3);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Unconfirmed));
    fx.drive(4);
    assert_eq!(fx.command(1), RUNNER);
    fx.finish_recorded(1, "no-match", (5, 6));
    fx.drive(7);
    fx.assert_escalated("u1");
}

#[test]
fn a_first_failure_alone_is_rerun_before_it_is_charged() {
    for rerun_passes in [false, true] {
        let fx = one(SCRIPT);
        fx.drive(0);
        fx.finish(0, FAIL, (1, 5));
        assert!(fx.drive(10).is_empty());
        let entry = fx.get("u1");
        assert_eq!(entry.verdict, Some(Verdict::Unconfirmed));
        assert!(entry.attempts.is_empty());
        assert_eq!(fx.submissions(), 1);

        fx.drive(20);
        assert_eq!(fx.submissions(), 2);
        assert_eq!(fx.verdict("u1"), Some(Verdict::Checking));
        assert_eq!(fx.run("u1").first_failure.as_deref(), Some("boom\n"));
        fx.finish(1, if rerun_passes { PASS } else { FAIL }, (21, 25));
        let finished = fx.drive(30);
        if rerun_passes {
            assert_eq!(finished, ["u1"]);
            assert_eq!(fx.verdict("u1"), Some(Verdict::Passed));
            assert_eq!(fx.own_failures("u1"), 0);
            assert_eq!(fx.get("u1").attempts.len(), 1);
        } else {
            fx.assert_escalated("u1");
            assert_eq!(fx.get("u1").attempts[0].ended_at, at(0));
        }
    }
}

#[test]
fn a_rerun_by_name_that_cannot_be_judged_falls_back_to_the_whole_command() {
    let two = "cargo test -- --exact tests::alpha_passes tests::beta_fails";
    for (command, expected, scenario) in [
        (BY_NAME, 1, "build-error"),
        (BY_NAME, 1, "timeout"),
        (BY_NAME, 1, "no-match"),
        (two, 2, "one-pass"),
    ] {
        let fx = one(RUNNER);
        fx.store_rerun(command, expected);
        fx.drive(0);
        assert_eq!(fx.command(0), command, "{scenario}");
        if scenario == "timeout" {
            let result = ended_result(TestState::TimedOut, None, at(1), at(2));
            fx.put(0, result, "", "");
        } else {
            fx.finish_recorded(0, scenario, (1, 2));
        }
        fx.add(vec![writer("w1", 2)]);
        fx.drive(3);
        let run = fx.run("u1");
        assert_eq!(run.commands, [unsubmitted()], "{scenario}");
        assert_eq!((run.void_confirmations, run.lost_runs), (0, 0));
        assert_eq!(fx.submissions(), 1, "{scenario}: a writer is out");

        fx.edit("w1", |entry| pass_entry(entry, 4));
        fx.drive(5);
        assert_eq!(fx.submissions(), 2, "{scenario}");
        assert_eq!(fx.command(1), RUNNER, "{scenario}");
        assert!(fx.get("u1").attempts.is_empty(), "{scenario}");
    }
}

#[test]
fn a_rerun_by_name_is_what_is_submitted() {
    let check = mapped("command: cargo test --lib\nstdout_contains: [never printed]\n");
    let fx = Fx::new(vec![returned("u1", -60, vec![check])]);
    fx.store_rerun(BY_NAME, 1);
    fx.drive(0);
    assert_eq!(fx.command(0), BY_NAME);
    fx.finish_recorded(0, "one-pass", (1, 2));
    assert_eq!(fx.drive(3), ["u1"]);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Passed));
}

#[test]
fn a_failure_while_another_writer_ran_is_unconfirmed_then_run_again_when_quiet() {
    let fx = Fx::new(vec![
        returned("u1", -60, vec![simple(RUNNER)]),
        writer("w1", -50),
    ]);
    fx.drive(0);
    fx.finish_recorded(0, "one-fail.nocolor", (1, 5));
    fx.drive(10);
    fx.drive(11);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Unconfirmed));
    assert_eq!(fx.submissions(), 1, "w1 is out");

    fx.edit("w1", |entry| pass_entry(entry, 15));
    fx.drive(20);
    assert_eq!(fx.submissions(), 2);
    assert!(fx.command(1).contains("tests::beta_fails"));
    assert!(fx.run("u1").confirming);

    // w2 writes inside the rerun's span and has no attempt record yet.
    fx.add(vec![returned("w2", 22, vec![simple(SCRIPT)])]);
    fx.drive(25);
    fx.finish_recorded(1, "one-fail.nocolor", (21, 30));
    fx.drive(35);
    let entry = fx.get("u1");
    assert_eq!(entry.verdict, Some(Verdict::Unconfirmed));
    assert!(entry.attempts.is_empty());

    fx.drive(40);
    assert_eq!(fx.submissions(), 4, "u1 twice more, w2's check once");
    fx.finish_recorded(3, "one-fail.nocolor", (41, 45));
    fx.drive(50);
    fx.assert_escalated("u1");
}

#[test]
fn another_units_check_does_not_void_a_rerun() {
    let fx = one(SCRIPT);
    fx.drive(0);
    fx.finish(0, FAIL, (1, 2));
    fx.add(vec![returned("w1", -50, vec![simple("./w1.sh")])]);
    fx.drive(3);
    fx.drive(10);
    assert_eq!(fx.command(2), SCRIPT);
    fx.finish(2, FAIL, (11, 20));
    fx.finish(1, PASS, (4, 15));
    fx.drive(25);
    assert_eq!(fx.verdict("w1"), Some(Verdict::Passed));
    fx.assert_escalated("u1");
}

#[test]
fn a_contract_writer_holds_the_rerun_and_voids_it() {
    let fx = one(SCRIPT);
    fx.ports.writer_out.set(true);
    fx.drive(0);
    fx.finish(0, FAIL, (1, 2));
    fx.drive(3);
    fx.drive(4);
    assert_eq!(fx.submissions(), 1);
    fx.ports.writer_out.set(false);
    fx.drive(5);
    assert_eq!(fx.submissions(), 2);
    fx.ports.writer_out.set(true);
    fx.finish(1, FAIL, (6, 7));
    fx.drive(8);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Unconfirmed));
    assert_eq!(fx.run("u1").void_confirmations, 1);
    assert_eq!(fx.own_failures("u1"), 0);
}

#[test]
fn an_admitted_writer_holds_the_rerun_once_it_may_write() {
    let mut claude = writer("w1", -50);
    claude.state = UnitState::Admitted;
    claude.started_at = None;
    let mut native = claude.clone();
    native.lane = Lane::CodexTerra;
    for (admitted, claimed, held) in [
        (claude.clone(), false, false),
        (claude, true, true),
        (native, false, true),
    ] {
        let fx = one(SCRIPT);
        fx.drive(0);
        fx.finish(0, FAIL, (1, 2));
        fx.drive(3);
        fx.add(vec![admitted]);
        if claimed {
            let claims = &fx.ports.claimed;
            claims.borrow_mut().insert("w1".to_string(), at(3));
        }
        fx.drive(4);
        assert_eq!(fx.submissions(), if held { 1 } else { 2 });
    }
}

#[test]
fn three_void_confirmations_end_the_entry_undecided() {
    let fx = Fx::new(vec![
        returned("u1", -60, vec![simple(SCRIPT)]),
        writer("w0", -50),
    ]);
    fx.drive(0);
    fx.finish(0, FAIL, (1, 5));
    fx.drive(6);
    fx.edit("w0", |entry| pass_entry(entry, 7));
    for round in 1..=3_i64 {
        let base = round * 100;
        fx.drive(base);
        let index = usize::try_from(round).unwrap();
        assert_eq!(fx.submissions(), index + 1);
        let id = format!("w{round}");
        fx.add(vec![writer(&id, base + 2)]);
        fx.drive(base + 3);
        assert_eq!(fx.get(&id).state, UnitState::Started, "no writer is held");
        fx.edit(&id, |entry| pass_entry(entry, base + 5));
        fx.finish(index, (1, "later\n", ""), (base + 1, base + 8));
        let finished = fx.drive(base + 10);
        assert_eq!(finished.len(), usize::from(round == 3));
    }
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Ended);
    assert_eq!(entry.verdict, Some(Verdict::Undecided));
    assert_eq!((entry.lane, entry.attempt), (Lane::Haiku, 1));
    let run = fx.run("u1");
    let [record] = entry.attempts.as_slice() else {
        panic!("one record: {:?}", entry.attempts);
    };
    assert_eq!(record.end, AttemptEnd::Lost);
    assert_eq!(record.started_at, entry.started_at);
    assert_eq!(record.ended_at, run.worker_ended_at);
    assert_eq!(run.first_failure.as_deref(), Some("boom\n"));
    assert_eq!(run.void_confirmations, 3);
    assert!(matches!(&run.commands[0].result,
        Some(CommandResult::Failed { output_tail, .. }) if output_tail == "later\n"));
    fx.drive(500);
    assert_eq!(fx.submissions(), 4);
}

#[test]
fn a_void_rerun_is_counted_once() {
    let fx = one(SCRIPT);
    fx.drive(0);
    fx.finish(0, FAIL, (1, 2));
    fx.drive(3);
    fx.drive(4);
    fx.add(vec![writer("w1", 5)]);
    fx.finish(1, FAIL, (5, 8));
    for secs in 10..15 {
        fx.drive(secs);
        assert_eq!(fx.run("u1").void_confirmations, 1);
        assert_eq!(fx.verdict("u1"), Some(Verdict::Unconfirmed));
        assert_eq!(fx.submissions(), 2);
    }
    fx.edit("w1", |entry| pass_entry(entry, 15));
    fx.drive(16);
    assert_eq!(fx.submissions(), 3);
}

/// `FakePorts` whose `submit_test` checks that the id it is given is on disk,
/// then errs when `fails` is set. Delegates what `drive_checks` calls.
struct Stored<'a> {
    fx: &'a Fx,
    fails: Cell<bool>,
    on_disk: RefCell<Vec<bool>>,
}

impl UnitPorts for Stored<'_> {
    fn submit_test(&self, work: &Path, id: &str, request: TestRequest) -> Result<SubmitAnswer> {
        let run = self.fx.run("u1");
        let stored = run.commands.iter().any(|c| c.job_id.as_deref() == Some(id));
        self.on_disk.borrow_mut().push(stored);
        let answer = self.fx.ports.submit_test(work, id, request);
        if self.fails.get() {
            bail!("the daemon stops here");
        }
        answer
    }
    fn load_test(&self, work: &Path, stage: &str, id: &str) -> Result<Option<TestResult>> {
        self.fx.ports.load_test(work, stage, id)
    }
    fn contract_writer_out(&self, _: &Path, _: &Stage) -> bool {
        false
    }
    fn held_units(&self, _: &Path, _: &str) -> Result<HashSet<String>> {
        unreachable!()
    }
    fn effective_units(&self, _: &Path, _: &Stage) -> Result<Vec<UnitSpec>> {
        unreachable!()
    }
    fn bind_starts(
        &self,
        _: &Path,
        _: &str,
        _: &str,
        _: &UnitQueue,
        _: DateTime<Utc>,
    ) -> Result<BindReport> {
        unreachable!()
    }
    fn apply_report(&self, _: &mut UnitQueue, _: &BindReport) {
        unreachable!()
    }
    fn give_back(&self, _: &Path, _: &str, _: &str) -> Result<bool> {
        unreachable!()
    }
    fn claimed_at(&self, _: &Path, _: &str, _: &str) -> Result<Option<DateTime<Utc>>> {
        unreachable!()
    }
    fn claude_worker(&self, _: &Path, _: &str, _: &str, _: &str) -> Option<ClaudeWorker> {
        unreachable!()
    }
    fn claude_rows(&self, _: &ClaudeWorker, _: &str, _: u64) -> Result<ClaudeRead> {
        unreachable!()
    }
    fn native_unit(
        &self,
        _: &Path,
        _: &str,
        _: &str,
    ) -> Result<Option<(NativeUnitState, Option<CancelRequest>)>> {
        unreachable!()
    }
    fn report_tail(&self, _: &Path, _: &str, _: &str, _: &QueueEntry) -> Option<String> {
        unreachable!()
    }
    fn native_since(&self, _: &Path, _: &str, _: &str, _: DateTime<Utc>) -> Result<Option<String>> {
        unreachable!()
    }
    fn test_log_tail(
        &self,
        _: &Path,
        _: &str,
        _: &str,
        _: &TestResult,
        _: usize,
    ) -> Result<String> {
        unreachable!()
    }
    fn test_streams(&self, _: &Path, _: &str, _: &str) -> Result<Option<(String, String)>> {
        unreachable!()
    }
    fn due_files(&self, _: &Path, _: &Stage) -> Result<Vec<String>> {
        unreachable!()
    }
    fn family_record(&self, _: &Path, _: &Stage, _: &QueueEntry, _: &[String]) -> Option<String> {
        unreachable!()
    }
    fn changed_paths(&self, _: &Path, _: &Stage) -> Result<Vec<String>> {
        unreachable!()
    }
    fn admit_unit(&self, _: &Path, _: &Stage, _: &NativeStart) -> Result<AdmissionOutcome, String> {
        unreachable!()
    }
    fn lanes_available(&self) -> (bool, bool) {
        unreachable!()
    }
    fn quota(&self, _: &Path) -> QuotaSnapshot {
        unreachable!()
    }
    fn provider_view(
        &self,
        _: Option<&ProviderQuota>,
        _: i64,
        _: f64,
        _: bool,
        _: usize,
        _: &ProviderAdmission,
    ) -> ProviderView {
        unreachable!()
    }
    fn place(&self, _: &QueueEntry, _: &Implementers, _: &PlaceView) -> Placement {
        unreachable!()
    }
    fn fresh_admission(&self, _: &Ceilings) -> AdmissionState {
        unreachable!()
    }
    fn apply_ceilings(&self, _: &AdmissionState, _: &Ceilings) -> AdmissionState {
        unreachable!()
    }
    fn apply_tick(&self, _: &AdmissionState, _: &TickFacts) -> AdmissionState {
        unreachable!()
    }
}

#[test]
fn an_id_is_stored_before_its_job_is_submitted() {
    for job_exists in [true, false] {
        let fx = one(SCRIPT);
        let ports = Stored {
            fx: &fx,
            fails: Cell::new(true),
            on_disk: RefCell::default(),
        };
        fx.drive_on(&ports, 0);
        assert_eq!(fx.verdict("u1"), Some(Verdict::Checking));
        assert_eq!(
            fx.run("u1").commands[0].job_id.as_deref(),
            Some(fx.job_id(0).as_str())
        );
        ports.fails.set(false);
        if job_exists {
            fx.mark_running();
        }
        fx.drive_on(&ports, 1);
        fx.mark_running();
        fx.drive_on(&ports, 2);
        assert_eq!(fx.submissions(), if job_exists { 1 } else { 2 });
        assert!(ports.on_disk.borrow().iter().all(|stored| *stored));
    }
}

#[test]
fn an_output_assertion_reads_the_streams() {
    let check = mapped("command: ./check.sh\nstderr_empty: true\n");
    let fx = Fx::new(vec![returned("u1", -60, vec![check])]);
    fx.drive(0);
    fx.finish(0, (0, "", "warning"), (1, 2));
    assert!(fx.drive(3).is_empty());
    assert_eq!(fx.verdict("u1"), Some(Verdict::Unconfirmed));
}

#[test]
fn a_check_that_cannot_run_ends_undecided_with_its_reason() {
    let broken = "cannot start verify-host: no such file";
    let stopped = [
        "the stage has no live session",
        "stage agents taken down",
        "daemon restarted during the run",
        "the stage completed",
        "daemon stopped",
    ];
    for (reason, counted) in [(broken, true)]
        .into_iter()
        .chain(stopped.map(|reason| (reason, false)))
    {
        let fx = one(SCRIPT);
        fx.drive(0);
        let mut finished = Vec::new();
        for index in 0..3 {
            assert_eq!(fx.submissions(), index + 1, "{reason}");
            fx.cancel(index, reason);
            finished = fx.drive(10 + index as i64);
        }
        let entry = fx.get("u1");
        assert_eq!(entry.attempts.len(), usize::from(counted), "{reason}");
        if counted {
            assert_eq!(finished, ["u1"]);
            assert_eq!(entry.verdict, Some(Verdict::Undecided));
            assert_eq!(fx.run("u1").first_failure.as_deref(), Some(broken));
            assert_eq!(fx.submissions(), 3);
        } else {
            assert_eq!(entry.verdict, Some(Verdict::Checking), "{reason}");
            assert_eq!(fx.submissions(), 4, "{reason}");
            assert_eq!(fx.run("u1").lost_runs, 0, "{reason}");
        }
    }
}

#[test]
fn a_failure_naming_another_units_file_becomes_a_lead_entry() {
    let mut other = writer("w1", -50);
    pass_entry(&mut other, -40);
    let fx = Fx::new(vec![returned("u1", -60, vec![simple(SCRIPT)]), other]);
    let named = (1, "error in src/w1.rs:3\n", "");
    fx.drive(0);
    fx.finish(0, named, (1, 2));
    fx.drive(3);
    fx.drive(4);
    fx.finish(1, named, (5, 6));
    fx.drive(7);
    let entry = fx.get("u1");
    assert_eq!(entry.kind, UnitKind::Lead);
    assert_eq!(entry.agent_type.as_deref(), Some(LEAD_AGENT));
    let evidence = entry.attempts[0].evidence.as_deref().unwrap();
    let evidence = load_evidence(&fx.work, evidence).unwrap().unwrap();
    assert_eq!(
        evidence.summary,
        "its check failed and names files of unit w1: src/w1.rs"
    );
    assert_eq!(evidence.output_tail.as_deref(), Some(named.1));
}

#[test]
fn job_ids_survive_a_restart() {
    let fx = one(SCRIPT);
    fx.drive(0);
    fx.finish(0, PASS, (1, 2));
    // `drive` keeps nothing between passes, as a daemon that just started.
    assert_eq!(fx.drive(3), ["u1"]);
    assert_eq!(fx.submissions(), 1);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Passed));
}

#[test]
fn a_full_answer_is_retried_next_tick() {
    let fx = Fx::new(vec![returned(
        "u1",
        -60,
        vec![simple("./a.sh"), simple("./b.sh")],
    )]);
    fx.ports.answers.borrow_mut().push_back(SubmitAnswer::Full);
    fx.drive(0);
    assert_eq!(fx.submissions(), 1, "nothing after a full answer");
    assert_eq!(fx.run("u1").commands, [unsubmitted(), unsubmitted()]);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Checking));
    fx.drive(1);
    assert_eq!(fx.submissions(), 3);
}

#[test]
fn a_refusal_at_submission_is_a_refused_command() {
    let fx = one(SCRIPT);
    let refusal = SubmitAnswer::Refused("full run".to_string());
    fx.ports.answers.borrow_mut().push_back(refusal);
    assert_eq!(fx.drive(0), ["u1"]);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Passed));
    let run = fx.run("u1");
    assert_eq!(run.commands[0].job_id, None);
    assert_eq!(
        run.commands[0].result,
        Some(CommandResult::Refused {
            reason: "full run".to_string()
        })
    );
}

#[test]
fn an_unreadable_record_leaves_its_entry_and_not_the_others() {
    let fx = Fx::new(vec![
        returned("u1", -60, vec![simple(SCRIPT)]),
        returned("u2", -60, vec![simple("./u2.sh")]),
    ]);
    fx.drive(0);
    let record = fx.work.join(attempt::check_run_path(STAGE, "u1", 1));
    std::fs::write(record, "{").unwrap();
    fx.finish(0, PASS, (1, 2));
    fx.finish(1, PASS, (1, 2));
    assert_eq!(fx.drive(3), ["u2"]);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Checking));
    assert_eq!(fx.submissions(), 2);
}

#[test]
fn a_contract_writer_seen_during_a_rerun_voids_it_after_it_left() {
    let fx = one(SCRIPT);
    fx.drive(0);
    fx.finish(0, FAIL, (1, 2));
    fx.drive(3);
    fx.drive(4);
    assert_eq!(fx.submissions(), 2);
    fx.ports.writer_out.set(true);
    fx.drive(5);
    fx.ports.writer_out.set(false);
    fx.finish(1, FAIL, (6, 7));
    fx.drive(8);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Unconfirmed));
    assert_eq!(fx.run("u1").void_confirmations, 1);
    assert_eq!(fx.own_failures("u1"), 0);
    // The next rerun runs alone and is final.
    fx.drive(9);
    fx.finish(2, FAIL, (10, 11));
    fx.drive(12);
    fx.assert_escalated("u1");
}

#[test]
fn a_refused_rerun_is_undecided_and_never_a_pass() {
    for at_submission in [true, false] {
        let fx = one(SCRIPT);
        fx.drive(0);
        fx.finish(0, FAIL, (1, 2));
        fx.drive(3);
        if at_submission {
            let refusal = SubmitAnswer::Refused("full run".to_string());
            fx.ports.answers.borrow_mut().push_back(refusal);
            assert_eq!(fx.drive(4), ["u1"]);
        } else {
            fx.drive(4);
            let mut refused = ended_result(TestState::Refused, None, at(5), at(5));
            refused.reason = Some("full run".to_string());
            fx.put(1, refused, "", "");
            assert_eq!(fx.drive(6), ["u1"]);
        }
        assert_eq!(
            fx.verdict("u1"),
            Some(Verdict::Undecided),
            "{at_submission}"
        );
        assert_eq!(fx.own_failures("u1"), 0);
        let kept = fx.run("u1").first_failure.unwrap();
        assert!(kept.contains("boom"), "{kept}");
        assert!(kept.contains("full run"), "{kept}");
    }
}

/// Drives `u1` once, then tears its check-run record; the bytes it held.
fn tear_record(fx: &Fx) -> (PathBuf, Vec<u8>) {
    fx.drive(0);
    let path = fx.work.join(attempt::check_run_path(STAGE, "u1", 1));
    let whole = std::fs::read(&path).unwrap();
    std::fs::write(&path, "{").unwrap();
    (path, whole)
}

#[test]
fn a_record_that_stays_unreadable_releases_its_entry() {
    let fx = one(SCRIPT);
    tear_record(&fx);
    assert!(fx.drive(3).is_empty());
    let refused = fx.get("u1").refused.expect("a standing refusal");
    assert_eq!(refused.since, at(3));

    fx.drive(3 + REFUSED_GRACE_SECS);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Checking));
    assert_eq!(fx.drive(4 + REFUSED_GRACE_SECS), ["u1"]);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Undecided));
    assert_eq!(fx.get("u1").attempts[0].end, AttemptEnd::Lost);
}

#[test]
fn a_record_that_reads_again_clears_its_refusal() {
    let fx = one(SCRIPT);
    let (path, whole) = tear_record(&fx);
    fx.drive(3);
    assert!(fx.get("u1").refused.is_some());
    std::fs::write(path, whole).unwrap();
    fx.drive(4);
    assert_eq!(fx.get("u1").refused, None);
    assert_eq!(fx.verdict("u1"), Some(Verdict::Checking));
}

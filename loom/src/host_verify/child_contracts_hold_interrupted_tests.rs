//! A failed contract ends its hold at once: a job stopped before its last
//! contract, and the remembered full check, leave no pass that stands for a
//! newer failure.

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;

use super::*;
use crate::host_verify::digest;
use crate::host_verify::submit::recorded::{last_full_check, load_recorded, remember_run};
use crate::host_verify::submit::{cancel, submit, submit_contracts, Submission, SubmitRequest};

/// A contract that passes, and that waits for `go` once `arm` exists.
struct Blocking(TempDir);

impl Blocking {
    fn gate() -> (Gate, Self) {
        let dir = TempDir::new().unwrap();
        let at = dir.path().display();
        let command = format!(
            "if test -e {at}/arm; then touch {at}/started; \
             while test ! -e {at}/go; do sleep 0.05; done; fi"
        );
        (Gate::new(&[("b", &command)]), Self(dir))
    }

    fn signal(&self, name: &str) {
        fs::write(self.0.path().join(name), "").unwrap();
    }

    /// Run `record` on another thread, call `stop` while the contract waits,
    /// then let the job end.
    fn interrupt(&self, gate: &Gate, record: &JobRecord, stop: impl FnOnce()) -> JobResult {
        self.signal("arm");
        let started = self.0.path().join("started");
        thread::scope(|scope| {
            let job = scope.spawn(|| gate.job(record));
            let since = Instant::now();
            while !started.exists() && since.elapsed() < Duration::from_secs(60) {
                thread::sleep(Duration::from_millis(20));
            }
            let reached = started.exists();
            if reached {
                stop();
            }
            self.signal("go");
            let result = job.join().unwrap();
            assert!(reached, "the second contract never started: {result:?}");
            result
        })
    }
}

fn commit(worktree: &Path, file: &str, message: &str) {
    git(worktree, &["add", file]);
    git(worktree, &["commit", "-q", "-m", message]);
}

/// What `loom check` (`kind` a check) or `loom stage complete` submits on the
/// tree as it is; `contracts` makes it `loom check --contracts`.
fn submitted(gate: &Gate, kind: JobKind, contracts: bool) -> Submission {
    let head = digest::head(&gate.fx.worktree).unwrap();
    let tree_digest = digest::tree_digest(&gate.fx.worktree).unwrap();
    let request = SubmitRequest {
        stage_id: STAGE,
        session_id: "session-a",
        request_id: "r",
        kind,
        head: &head,
        tree_digest: &tree_digest,
        cache: CachePolicy::Use,
        criteria: None,
    };
    let work_dir = &gate.fx.work_dir;
    if contracts {
        submit_contracts(work_dir, &request, &[], Utc::now()).unwrap()
    } else {
        submit(work_dir, &request, Utc::now()).unwrap()
    }
}

/// Run a queued job as the daemon does: started, ended and remembered.
fn drive(gate: &Gate, submission: Submission) -> JobResult {
    let Submission::Queued(mut record) = submission else {
        panic!("the request must queue a run: {submission:?}");
    };
    let work_dir = &gate.fx.work_dir;
    record.state = JobState::Running;
    record.started_at = Some(Utc::now());
    store::save_current(work_dir, &record).unwrap();
    let result = gate.job(&record);
    record.state = if result.passed {
        JobState::Passed
    } else {
        JobState::Failed
    };
    record.finished_at = Some(Utc::now());
    store::save_current(work_dir, &record).unwrap();
    remember_run(work_dir, &record).unwrap();
    result
}

/// The next plain check executes contract `a` and sees it fail.
fn next_check_runs_a(gate: &Gate) {
    let ran = gate.runs();
    let next = gate.job(&gate.fx.job(false, &[]));
    assert!(!outcome(&next, CONTRACT).passed, "{next:?}");
    assert_eq!(gate.runs(), ran + 1, "the next check runs the contract");
}

#[test]
#[serial]
fn a_contracts_job_cancelled_before_its_end_ends_the_hold_of_what_failed() {
    let (gate, blocking) = Blocking::gate();
    let recorded = gate.record_contracts();
    gate.break_a();
    let contracts = gate.fx.job(true, &[]);
    let mut while_b_runs = None;

    blocking.interrupt(&gate, &contracts, || {
        while_b_runs = gate.results();
        cancel(&gate.fx.work_dir, STAGE, "superseded").unwrap();
    });

    let expected = without(recorded, &[CONTRACT]);
    assert_eq!(while_b_runs, Some(expected), "dropped before `b` ends");
    next_check_runs_a(&gate);
}

#[test]
#[serial]
fn a_completion_cancelled_before_its_end_drops_every_contract() {
    let (gate, blocking) = Blocking::gate();
    commit(&gate.fx.worktree, CONTRACT_FILE, "done");
    let recorded = gate.record_contracts();
    gate.break_a();
    let completion = JobRecord {
        kind: JobKind::Complete,
        ..gate.fx.job(false, &[])
    };
    store::save_current(&gate.fx.work_dir, &completion).unwrap();
    let mut while_b_runs = None;

    blocking.interrupt(&gate, &completion, || {
        while_b_runs = gate.results();
        cancel(&gate.fx.work_dir, STAGE, "daemon stopped").unwrap();
    });

    let expected = without(recorded, &[CONTRACT, "contract:b"]);
    assert_eq!(while_b_runs, Some(expected), "dropped before `b` ends");
    next_check_runs_a(&gate);
}

#[test]
#[serial]
fn a_contracts_job_that_dies_partway_ends_the_hold_of_what_failed() {
    let gate = Gate::new(&[("b", "true")]);
    let recorded = gate.record_contracts();
    gate.break_a();
    // Past the argument limit of Linux (128 KiB each) and of macOS (1 MiB in
    // all): `b` cannot be spawned.
    update_stage(STAGE, &gate.fx.work_dir, |stage| {
        stage.contracts[1].test = Some(format!("true #{}", "x".repeat(2 * 1024 * 1024)));
        Ok(())
    })
    .unwrap();

    let result = gate.job(&gate.fx.job(true, &[]));

    let error = result.error.as_deref().unwrap_or_default();
    assert!(error.contains("contract 'b'"), "{result:?}");
    assert_eq!(gate.results(), Some(without(recorded, &[CONTRACT])));
}

/// A gate whose contract `a` fails while the worktree holds `broken.txt`, with
/// a full check remembered on a tree that holds it: `a` was held there.
fn remembered_over_a_failure() -> Gate {
    let gate = Gate::new(&[]);
    let worktree = &gate.fx.worktree;
    update_stage(STAGE, &gate.fx.work_dir, |stage| {
        stage.contracts[0].test = Some("test ! -e broken.txt".into());
        Ok(())
    })
    .unwrap();
    commit(worktree, CONTRACT_FILE, "one");
    let first = drive(&gate, submitted(&gate, JobKind::Check, false));
    assert!(first.passed, "{first:?}");
    fs::write(worktree.join("broken.txt"), "x\n").unwrap();
    commit(worktree, "broken.txt", "two");
    let second = drive(&gate, submitted(&gate, JobKind::Check, false));
    assert_eq!(outcome(&second, CONTRACT).origin, Some(RunOrigin::Kept));
    let answer = submitted(&gate, JobKind::Check, false);
    assert!(matches!(answer, Submission::Joined(_)), "{answer:?}");
    gate
}

#[test]
#[serial]
fn a_contract_failure_ends_the_remembered_full_check() {
    for (kind, contracts, label) in [
        (JobKind::Check, true, CONTRACT),
        (JobKind::Complete, false, "contracts"),
    ] {
        let gate = remembered_over_a_failure();
        let failed = drive(&gate, submitted(&gate, kind, contracts));
        assert!(!outcome(&failed, label).passed, "{failed:?}");
        let work_dir = &gate.fx.work_dir;
        assert_eq!(last_full_check(work_dir, STAGE).unwrap(), None, "{label}");

        let next = drive(&gate, submitted(&gate, JobKind::Check, false));

        assert!(!outcome(&next, CONTRACT).passed, "{next:?}");
        let answer = submitted(&gate, JobKind::Check, false);
        assert!(matches!(answer, Submission::Joined(_)), "{answer:?}");
        let complete = load_recorded(work_dir, STAGE, "complete").unwrap();
        assert_eq!(complete.is_some(), kind == JobKind::Complete);
    }
}

#[test]
#[serial]
fn a_failing_trial_keeps_the_remembered_full_check() {
    let gate = Gate::new(&[("reads", &format!("grep -q rejects_x {CONTRACT_FILE}"))]);
    let checked = drive(&gate, submitted(&gate, JobKind::Check, false));
    assert!(checked.passed, "{checked:?}");
    let trial = JobRecord {
        submission_order: 2,
        ..gate.fx.job(true, &[(CONTRACT_FILE, "other\n")])
    };
    store::save_current(&gate.fx.work_dir, &trial).unwrap();

    let result = gate.job(&trial);

    assert!(!outcome(&result, "contract:reads").passed, "{result:?}");
    let remembered = last_full_check(&gate.fx.work_dir, STAGE).unwrap();
    assert_eq!(remembered.unwrap().record.submission_order, 1);
}

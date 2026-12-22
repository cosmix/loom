//! The host-job runner with `/bin/sh` standing in for `verify-host`: results,
//! failures, queued jobs starting together, the deadline and its slot-wait
//! extension, cancellation, criterion groups, the child's environment, and
//! recovery after a restart.

use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use tempfile::TempDir;

use super::runner::{fail_queued, HostJobRunner, RunnerConfig};
use super::slot_wait::{save_slot_wait, SlotWait};
use super::store::{load_current, save_current, start_guarded_group};
use super::submit::{cancel, submit, Submission, SubmitRequest};
use super::tests_runner_group::require_guardians;
use super::{JobKind, JobRecord, JobState};
use crate::models::stage::{Stage, StageStatus};
use crate::verify::criteria::{CachePolicy, GroupAnchor};

pub(super) const STAGE: &str = "stage-a";
/// Writes a passing `result.json` for the job the runner named.
pub(super) const PASS: &str = r#"printf '{"job_id":"%s","head":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","passed":true,"criteria":[],"error":null}' "$3" > "$LOOM_WORK_DIR/verification/$1/$3/result.json""#;

pub(super) fn write_stage(work: &Path, stage_id: &str) {
    let stage = Stage {
        id: stage_id.to_string(),
        name: stage_id.to_string(),
        status: StageStatus::Executing,
        ..Stage::default()
    };
    crate::fs::stage_store::save_stage(&stage, work).unwrap();
}

/// `<temp>/.loom/work` holding stage-a's file.
pub(super) fn state_root() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let work = dir.path().join(".loom").join("work");
    std::fs::create_dir_all(&work).unwrap();
    write_stage(&work, STAGE);
    (dir, work)
}

pub(super) fn shell(script: &str) -> RunnerConfig {
    RunnerConfig {
        program: PathBuf::from("/bin/sh"),
        args_prefix: vec!["-c".into(), script.into(), "sh".into()],
    }
}

pub(super) fn queue(work: &Path, stage_id: &str, at: DateTime<Utc>) -> JobRecord {
    let request = SubmitRequest {
        stage_id,
        session_id: "session-a",
        request_id: "r1",
        kind: JobKind::Check,
        head: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        tree_digest: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        cache: CachePolicy::Use,
        criteria: None,
    };
    match submit(work, &request, at).unwrap() {
        Submission::Queued(record) => record,
        other => panic!("expected a queued job, got {other:?}"),
    }
}

/// Tick until the stage's current record satisfies `done`, at most 20 s.
pub(super) fn tick_until(
    runner: &mut HostJobRunner,
    work: &Path,
    stage_id: &str,
    done: impl Fn(&JobRecord) -> bool,
) -> JobRecord {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        runner.tick().unwrap();
        if let Some(record) = load_current(work, stage_id).unwrap().filter(&done) {
            return record;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("stage {stage_id}'s job never reached the expected state");
}

pub(super) fn running(record: &JobRecord) -> bool {
    record.state == JobState::Running && record.pid.is_some()
}

/// Whether `pid` names no process at all (a zombie still counts).
fn gone(pid: u32) -> bool {
    let pid = nix::unistd::Pid::from_raw(i32::try_from(pid).unwrap());
    nix::sys::signal::kill(pid, None) == Err(nix::errno::Errno::ESRCH)
}

/// A stand-in criterion with its own group for stranger and legacy cases.
/// Guarded host-job criteria use [`guarded_criterion`].
pub(super) struct Criterion(pub(super) Child);

impl Criterion {
    pub(super) fn spawn() -> Self {
        let child = Command::new("sleep")
            .arg("600")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        Self(child)
    }

    /// Whether it was killed by SIGKILL within 5 s.
    pub(super) fn killed(&mut self) -> bool {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status.signal() == Some(libc::SIGKILL);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }
}

impl Drop for Criterion {
    fn drop(&mut self) {
        // A sandbox that refuses the kill leaves `sleep 600` running: never wait.
        if self.0.kill().is_ok() {
            let _ = self.0.wait();
        }
    }
}

pub(super) fn guarded_criterion(work: &Path, record: &JobRecord) -> (GroupAnchor, Criterion) {
    let (leader, address) = start_guarded_group(work, &record.stage_id, &record.id).unwrap();
    let anchor = GroupAnchor::new(leader, Box::new(move || address.signal()));
    let child = Command::new("sleep")
        .arg("600")
        .process_group(i32::try_from(anchor.pgid()).unwrap())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    (anchor, Criterion(child))
}

#[test]
fn a_child_that_writes_a_passing_result_turns_passed() {
    let (_dir, work) = state_root();
    let mut runner = HostJobRunner::new(work.clone(), shell(PASS));
    let job = queue(&work, STAGE, Utc::now());

    let ended = tick_until(&mut runner, &work, STAGE, |r| r.state.is_terminal());

    assert_eq!(ended.id, job.id);
    assert_eq!(ended.state, JobState::Passed, "{ended:?}");
    assert!(ended.started_at.is_some() && ended.finished_at.is_some());
}

#[test]
fn a_child_that_exits_without_a_result_fails_with_its_log_tail() {
    let (_dir, work) = state_root();
    let script = r#"i=0; while [ $i -lt 200 ]; do echo "line $i"; i=$((i+1)); done; exit 1"#;
    let mut runner = HostJobRunner::new(work.clone(), shell(script));
    queue(&work, STAGE, Utc::now());

    let ended = tick_until(&mut runner, &work, STAGE, |r| r.state.is_terminal());

    assert_eq!(ended.state, JobState::Failed);
    let detail = ended.detail.unwrap_or_default();
    assert!(
        detail.starts_with("verify-host exited 1 without a result"),
        "{detail}"
    );
    assert!(detail.ends_with("line 198\nline 199"), "{detail}");
    assert!(detail.len() <= 512, "{} bytes", detail.len());
}

#[test]
fn a_job_whose_stage_cannot_be_loaded_fails_without_starting() {
    let (_dir, work) = state_root();
    let mut runner = HostJobRunner::new(work.clone(), shell(PASS));
    queue(&work, "no-such-stage", Utc::now());

    let ended = runner.tick().unwrap();

    assert_eq!(ended.len(), 1, "{ended:?}");
    assert_eq!(ended[0].state, JobState::Failed);
    assert_eq!(ended[0].pid, None);
    let detail = ended[0].detail.clone().unwrap_or_default();
    assert!(
        detail.contains(
            "cannot calculate the host job budget: Stage file not found for: no-such-stage"
        ),
        "{detail}"
    );
}

#[test]
fn every_queued_job_starts_on_one_tick() {
    let (_dir, work) = state_root();
    write_stage(&work, "stage-b");
    let mut runner = HostJobRunner::new(work.clone(), shell("sleep 0.3"));
    queue(&work, STAGE, Utc::now() - chrono::Duration::seconds(1));
    queue(&work, "stage-b", Utc::now());

    runner.tick().unwrap();
    let a = load_current(&work, STAGE).unwrap().unwrap();
    let b = load_current(&work, "stage-b").unwrap().unwrap();
    assert_eq!(a.state, JobState::Running, "{a:?}");
    assert_eq!(b.state, JobState::Running, "{b:?}");

    tick_until(&mut runner, &work, STAGE, |r| r.state.is_terminal());
    tick_until(&mut runner, &work, "stage-b", |r| r.state.is_terminal());
}

#[test]
fn a_slot_wait_extends_the_deadline() {
    let (_dir, work) = state_root();
    let script = format!("sleep 2; {PASS}");
    let mut runner = HostJobRunner::new(work.clone(), shell(&script))
        .with_deadline_override(Duration::from_secs(1));
    let job = queue(&work, STAGE, Utc::now());
    tick_until(&mut runner, &work, STAGE, running);
    let wait = SlotWait {
        waited_ms: 0,
        waiting_since: Some(Utc::now()),
    };
    save_slot_wait(&work, JobKind::Check, STAGE, &job.id, &wait).unwrap();

    let ended = tick_until(&mut runner, &work, STAGE, |r| r.state.is_terminal());

    assert_eq!(ended.state, JobState::Passed, "{ended:?}");
}

#[test]
fn a_job_past_its_deadline_fails_and_its_child_and_criteria_die() {
    require_guardians!("a_job_past_its_deadline_fails_and_its_child_and_criteria_die");
    let (_dir, work) = state_root();
    let mut runner = HostJobRunner::new(work.clone(), shell("sleep 600"))
        .with_deadline_override(Duration::from_secs(1));
    let job = queue(&work, STAGE, Utc::now());
    let started = tick_until(&mut runner, &work, STAGE, running);
    let (_anchor, mut criterion) = guarded_criterion(&work, &job);
    std::thread::sleep(Duration::from_millis(1_200));

    let ended = runner.tick().unwrap();

    let failed = ended
        .iter()
        .find(|r| r.id == job.id)
        .expect("the job ended");
    assert_eq!(failed.state, JobState::Failed);
    assert_eq!(failed.detail.as_deref(), Some("deadline of 1 s passed"));
    assert!(
        gone(started.pid.unwrap()),
        "the child was not killed and reaped"
    );
    assert!(
        criterion.killed(),
        "the job's criterion outlived its deadline"
    );
}

#[test]
fn cancelling_a_running_job_kills_its_child_and_criteria() {
    require_guardians!("cancelling_a_running_job_kills_its_child_and_criteria");
    let (_dir, work) = state_root();
    let mut runner = HostJobRunner::new(work.clone(), shell("sleep 600"));
    let job = queue(&work, STAGE, Utc::now());
    let started = tick_until(&mut runner, &work, STAGE, running);
    let (_anchor, mut criterion) = guarded_criterion(&work, &job);

    cancel(&work, STAGE, "takedown").unwrap();
    let ended = runner.tick().unwrap();

    assert!(ended
        .iter()
        .any(|r| r.id == job.id && r.state == JobState::Cancelled));
    assert!(
        gone(started.pid.unwrap()),
        "the child was not killed and reaped"
    );
    assert!(
        criterion.killed(),
        "the job's criterion outlived the cancel"
    );
}

#[test]
fn a_record_cancelled_while_its_child_runs_stays_cancelled_after_the_reap() {
    let (_dir, work) = state_root();
    let script = format!("sleep 0.2; {PASS}");
    let mut runner = HostJobRunner::new(work.clone(), shell(&script));
    let job = queue(&work, STAGE, Utc::now());
    tick_until(&mut runner, &work, STAGE, running);

    cancel(&work, STAGE, "operator stop").unwrap();
    std::thread::sleep(Duration::from_millis(600));
    let ended = runner.tick().unwrap();

    let current = load_current(&work, STAGE).unwrap().unwrap();
    assert_eq!(current.state, JobState::Cancelled);
    assert_eq!(current.detail.as_deref(), Some("operator stop"));
    assert!(ended
        .iter()
        .any(|r| r.id == job.id && r.state == JobState::Cancelled));
}

#[test]
fn a_failed_start_pass_still_returns_the_records_already_settled() {
    use std::os::unix::fs::PermissionsExt;
    // SAFETY: `geteuid` has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        return; // root lists any directory, so the failure cannot be injected
    }
    require_guardians!("a_failed_start_pass_still_returns_the_records_already_settled");
    let (_dir, work) = state_root();
    let mut runner = HostJobRunner::new(work.clone(), shell("sleep 30"));
    let job = queue(&work, STAGE, Utc::now());
    tick_until(&mut runner, &work, STAGE, running);
    cancel(&work, STAGE, "operator stop").unwrap();
    // Traversable but not listable: `start_queued` fails listing the stages.
    // The cancelled record stays readable only where the store opens a path
    // in one kernel lookup (Linux `openat2`), which needs search permission
    // alone. The portable openat walk (macOS, or Linux without `openat2`)
    // opens each directory `O_RDONLY`, which needs read permission, so there
    // `check_held` cannot read the record either and the two passes cannot be
    // told apart by permissions.
    let verification = work.join("verification");
    std::fs::set_permissions(&verification, std::fs::Permissions::from_mode(0o111)).unwrap();
    if load_current(&work, STAGE).is_err() {
        std::fs::set_permissions(&verification, std::fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }

    // Every tick runs the failing start pass; under load the cancelled child
    // can take more than one tick to be reaped, so tick until it is returned.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let returned = loop {
        let found = runner
            .tick()
            .map(|ended| {
                ended
                    .iter()
                    .any(|r| r.id == job.id && r.state == JobState::Cancelled)
            })
            .map_err(|err| format!("{err:#}"));
        if !matches!(found, Ok(false)) || std::time::Instant::now() > deadline {
            break found;
        }
        std::thread::sleep(Duration::from_millis(100));
    };

    std::fs::set_permissions(&verification, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(returned.unwrap(), "the cancelled record was never returned");
}

#[test]
fn a_child_killed_mid_run_takes_its_criteria_with_it() {
    require_guardians!("a_child_killed_mid_run_takes_its_criteria_with_it");
    let (_dir, work) = state_root();
    let mut runner = HostJobRunner::new(work.clone(), shell("kill -9 $$"));
    let job = queue(&work, STAGE, Utc::now());
    let (_anchor, mut criterion) = guarded_criterion(&work, &job);

    let ended = tick_until(&mut runner, &work, STAGE, |r| r.state.is_terminal());

    assert_eq!(ended.state, JobState::Failed, "{ended:?}");
    let detail = ended.detail.unwrap_or_default();
    assert!(
        detail.starts_with("verify-host exited on signal 9"),
        "{detail}"
    );
    assert!(
        criterion.killed(),
        "a criterion of a child killed mid-run survived it"
    );
}

#[test]
fn failing_queued_jobs_ends_each_with_the_reason_and_no_other() {
    let (_dir, work) = state_root();
    let queued = queue(&work, STAGE, Utc::now());
    let mut running = queue(&work, "stage-b", Utc::now());
    running.state = JobState::Running;
    save_current(&work, &running).unwrap();

    let failed = fail_queued(&work, "no verify-host runner: gone").unwrap();

    assert_eq!(failed.len(), 1, "{failed:?}");
    let current = load_current(&work, STAGE).unwrap().unwrap();
    assert_eq!(current.id, queued.id);
    assert_eq!(current.state, JobState::Failed);
    assert_eq!(
        current.detail.as_deref(),
        Some("no verify-host runner: gone")
    );
    assert!(current.finished_at.is_some());
    assert_eq!(failed[0], current);
    assert_eq!(load_current(&work, "stage-b").unwrap(), Some(running));
}

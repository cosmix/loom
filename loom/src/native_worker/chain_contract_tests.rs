//! Contracts of stage codex-lane (plan Decision 7): a unit started with
//! `--after` is admitted queued, the daemon's runner starts it once every
//! predecessor succeeded and released, exactly once and only into a free slot
//! of the per-stage cap, cancels it naming a predecessor that did not succeed,
//! and admission refuses a predecessor that does not exist or is not a unit id.
//!
//! The runner fixture is copied from `runner_tests.rs` and the admission
//! fixture from `ingress_contract_tests.rs`; both are private there.

use crate::native_worker::model::Provider;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};

use super::admission::{admit_start, AdmissionOutcome, StartRequest};
use super::ids::{mint_invocation_id, MAX_ACTIVE_PER_STAGE};
use super::index::unit_state;
use super::model::{
    NativeEvent, NativeManifest, NativeUnitState, Outcome, Ownership, Phase, Predecessor,
};
use super::runner::NativeRunner;
use super::store::{create_invocation, create_queued_invocation, read_events, stage_dir, EventLog};
use crate::models::stage::{Implementer, Implementers, Stage};
use crate::utils::sha256_hex;

const STAGE: &str = "chain-contract";
const OWNER: &str = "session-lead";
const MODEL: &str = "gpt-6.1-terra";
const EFFORT: &str = "xhigh";
const BRIEF: &[u8] = b"brief";

/// Writes `supervisor.json` like the real supervisor, then waits up to 10 s
/// for `control/cancel.json`. Reads `/proc`, so only the Linux test uses it.
#[cfg(target_os = "linux")]
const CLAIM_AND_WAIT: &str = r#"start=$(cut -d' ' -f22 /proc/$$/stat)
printf '{"pid":%s,"start":"%s"}' "$$" "$start" > "$4/supervisor.json"
i=0
while [ ! -e "$4/control/cancel.json" ] && [ "$i" -lt 100 ]; do sleep 0.1; i=$((i+1)); done
"#;

struct Fx {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    work: PathBuf,
}

fn fx() -> Fx {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let root = tmp.path().canonicalize().expect("canonical");
    let work = root.join("repo").join(".loom").join("work");
    fs::create_dir_all(&work).expect("work dir");
    Fx {
        _tmp: tmp,
        root,
        work,
    }
}

impl Fx {
    /// A 0755 stand-in that logs `$*` and then runs `body`.
    fn program(&self, body: &str) -> PathBuf {
        let path = self.root.join("supervise.sh");
        let calls = self.calls_path();
        let script = format!("#!/bin/sh\necho \"$*\" >> '{}'\n{body}", calls.display());
        fs::write(&path, script).expect("script");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
        path
    }

    fn calls_path(&self) -> PathBuf {
        self.root.join("calls.log")
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.calls_path())
            .map(|text| text.lines().map(str::to_string).collect())
            .unwrap_or_default()
    }

    fn manifest(&self, unit: &str, created_at: DateTime<Utc>) -> NativeManifest {
        NativeManifest {
            provider: Provider::Codex,
            v: 1,
            stage_id: STAGE.to_string(),
            unit_id: unit.to_string(),
            invocation_id: mint_invocation_id().expect("id"),
            owner_session_id: OWNER.to_string(),
            workspace_root: self.root.clone(),
            brief_path: self.root.join("brief.md"),
            brief_sha256: sha256_hex(BRIEF),
            model: MODEL.to_string(),
            effort: EFFORT.to_string(),
            deadline_secs: 1500,
            created_at,
        }
    }

    fn record(&self, unit: &str, created_at: DateTime<Utc>) -> (String, PathBuf) {
        let manifest = self.manifest(unit, created_at);
        let dir = create_invocation(&self.work, &manifest, BRIEF).expect("record");
        (manifest.invocation_id, dir)
    }

    /// `unit` admitted queued after the predecessor `after`.
    fn queued(&self, unit: &str, created_at: DateTime<Utc>, after: Predecessor) -> PathBuf {
        let manifest = self.manifest(unit, created_at);
        create_queued_invocation(&self.work, &manifest, BRIEF, &[after]).expect("queued record")
    }

    fn state(&self, unit: &str) -> NativeUnitState {
        unit_state(&self.work, STAGE, unit)
            .expect("state")
            .expect("unit admitted")
    }

    fn runner(&self, program: PathBuf) -> NativeRunner {
        NativeRunner::new(self.work.clone()).with_program(program)
    }

    /// `unit` admitted and settled `outcome` with ownership released.
    fn settled(&self, unit: &str, outcome: Outcome, reason: &str) -> Predecessor {
        let (invocation_id, dir) = self.record(unit, Utc::now() - chrono::Duration::seconds(60));
        let mut log = EventLog::open(&dir).expect("event log");
        let reason = reason.to_string();
        log.append(NativeEvent::Terminal { outcome, reason })
            .expect("terminal event");
        let by = "supervisor".to_string();
        log.append(NativeEvent::OwnershipReleased { by })
            .expect("release event");
        Predecessor {
            provider: Provider::Codex,
            unit_id: unit.to_string(),
            invocation_id,
        }
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn dequeued_records(dir: &Path) -> usize {
    read_events(dir)
        .expect("events")
        .iter()
        .filter(|record| matches!(record.event, NativeEvent::Dequeued))
        .count()
}

fn supervise_line(dir: &Path) -> String {
    format!("subagents supervise --dir {}", dir.display())
}

#[test]
#[serial_test::serial]
fn a_queued_unit_starts_once_its_predecessor_succeeded() {
    let fx = fx();
    let a = fx.settled("unit-a", Outcome::Succeeded, "turn completed");
    let b_dir = fx.queued("unit-b", Utc::now(), a.clone());
    let before = fx.state("unit-b");
    assert_eq!(before.phase, Phase::Queued, "not admitted queued");
    assert_eq!(before.after, vec![a]);
    let mut runner = fx.runner(fx.program("exit 0\n"));
    runner.tick();
    wait_until("the queued unit's spawn", || !fx.calls().is_empty());
    assert_eq!(fx.calls(), vec![supervise_line(&b_dir)]);
    assert_eq!(dequeued_records(&b_dir), 1, "no Dequeued record");
    runner.cancel_all();
}

// The claim stand-in reads its start time from /proc, which macOS lacks.
#[cfg(target_os = "linux")]
#[test]
#[serial_test::serial]
fn a_ready_unit_is_spawned_once_across_ticks() {
    let fx = fx();
    let a = fx.settled("unit-a", Outcome::Succeeded, "turn completed");
    let b_dir = fx.queued("unit-b", Utc::now(), a);
    let program = fx.program(CLAIM_AND_WAIT);
    let mut first = fx.runner(program.clone());
    first.tick();
    wait_until("the claim", || b_dir.join("supervisor.json").exists());
    first.tick();
    let mut second = fx.runner(program);
    second.tick();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(fx.calls(), vec![supervise_line(&b_dir)], "spawned twice");
    assert_eq!(dequeued_records(&b_dir), 1, "Dequeued appended twice");
    first.cancel_all();
    second.cancel_all();
}

#[test]
#[serial_test::serial]
fn a_timed_out_predecessor_cancels_the_queued_unit() {
    let fx = fx();
    let a = fx.settled("unit-a", Outcome::TimedOut, "deadline expired");
    let a_invocation = a.invocation_id.clone();
    let b_dir = fx.queued("unit-b", Utc::now(), a);
    let mut runner = fx.runner(fx.program("exit 0\n"));
    runner.tick();
    std::thread::sleep(Duration::from_millis(300));
    let state = fx.state("unit-b");
    assert_eq!(state.phase, Phase::Terminal, "still queued");
    assert_eq!(state.outcome, Some(Outcome::Cancelled));
    assert_eq!(state.ownership, Ownership::Released);
    let expected =
        format!("predecessor codex:unit-a ({a_invocation}) ended timed_out: deadline expired");
    assert_eq!(state.outcome_reason.as_deref(), Some(expected.as_str()));
    assert!(
        !b_dir.join("boundary.pending").exists(),
        "a cancelled queued unit created a boundary"
    );
    assert!(fx.calls().is_empty(), "the successor was started");
    runner.cancel_all();
}

/// A record that holds a slot: its `supervisor.json` names this live process.
fn active_record(fx: &Fx, unit: &str) {
    let (_, dir) = fx.record(unit, Utc::now() - chrono::Duration::seconds(60));
    let own = std::process::id();
    let start = crate::process::process_start_time(own).expect("start time");
    let claim = format!("{{\"pid\":{own},\"start\":\"{start}\"}}");
    fs::write(dir.join("supervisor.json"), claim).expect("claim");
}

#[test]
#[serial_test::serial]
fn a_queued_unit_holds_no_slot_of_the_cap() {
    let fx = fx();
    for n in 1..MAX_ACTIVE_PER_STAGE {
        active_record(&fx, &format!("unit-{n}"));
    }
    let p = fx.settled("unit-p", Outcome::Succeeded, "turn completed");
    let q1_dir = fx.queued("q1", Utc::now() - chrono::Duration::seconds(5), p.clone());
    let q2_dir = fx.queued("q2", Utc::now(), p);
    let mut runner = fx.runner(fx.program("exit 0\n"));
    runner.tick();
    wait_until("a spawn", || !fx.calls().is_empty());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(fx.calls(), vec![supervise_line(&q1_dir)]);
    assert_eq!(fx.state("q2").phase, Phase::Queued, "q2 left the queue");
    assert_eq!(dequeued_records(&q2_dir), 0);
    runner.cancel_all();
}

struct Admission {
    _tmp: tempfile::TempDir,
    work: PathBuf,
    worktree: PathBuf,
    stage: Stage,
}

fn admission() -> Admission {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let repo = tmp
        .path()
        .canonicalize()
        .expect("canonical temp dir")
        .join("repo");
    let work = repo.join(".loom").join("work");
    let worktree = repo.join(".worktrees").join(STAGE);
    fs::create_dir_all(&work).expect("work dir");
    fs::create_dir_all(&worktree).expect("worktree");
    let stage = Stage {
        id: STAGE.to_string(),
        worktree: Some(STAGE.to_string()),
        implementers: Implementers::new(vec![Implementer::Codex, Implementer::Claude]),
        ..Stage::default()
    };
    Admission {
        _tmp: tmp,
        work,
        worktree,
        stage,
    }
}

impl Admission {
    /// Writes `BRIEF` at `<worktree>/brief.md`; a start of `unit` after `after`.
    fn start(&self, unit: &str, after: &str) -> StartRequest {
        let path = self.worktree.join("brief.md");
        fs::write(&path, BRIEF).expect("brief");
        StartRequest {
            provider: Provider::Codex,
            unit_id: unit.to_string(),
            brief_path: path,
            brief_sha256: sha256_hex(BRIEF),
            model: MODEL.to_string(),
            effort: EFFORT.to_string(),
            after: vec![format!("codex:{after}")],
        }
    }

    fn admit(&self, request: &StartRequest) -> Result<AdmissionOutcome, String> {
        admit_start(&self.work, &self.stage, OWNER, request)
    }

    fn invocations(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(stage_dir(&self.work, STAGE)) else {
            return Vec::new();
        };
        entries
            .map(|entry| {
                let entry = entry.expect("dir entry");
                entry.file_name().to_string_lossy().into_owned()
            })
            .collect()
    }
}

fn refused(result: Result<AdmissionOutcome, String>, what: &str) -> String {
    match result {
        Ok(AdmissionOutcome::Admitted { invocation_id })
        | Ok(AdmissionOutcome::AlreadyAdmitted { invocation_id }) => {
            panic!("{what}: accepted as {invocation_id}, expected a refusal")
        }
        Err(text) => text,
    }
}

#[test]
fn an_unknown_predecessor_is_refused() {
    let fx = admission();
    let text = refused(fx.admit(&fx.start("unit-b", "ghost")), "after ghost");
    let expected = format!("--after codex:ghost names a unit never admitted in stage '{STAGE}'");
    assert!(text.contains(&expected), "{text}");
    assert!(fx.invocations().is_empty(), "a refused start left a record");
}

#[test]
fn a_predecessor_id_with_a_path_component_is_refused() {
    let fx = admission();
    refused(
        fx.admit(&fx.start("unit-b", "../unit-a")),
        "after ../unit-a",
    );
    assert!(fx.invocations().is_empty(), "a refused start left a record");
    let beside = stage_dir(&fx.work, STAGE)
        .parent()
        .expect("stage dir parent")
        .join("unit-a");
    assert!(!beside.exists(), "the id reached the filesystem");
}

//! End-to-end host verification: an in-session `loom stage complete`, the
//! real `loom-relay.sh` hook, `Orchestrator::drain_session_inboxes`, then the
//! production `Orchestrator::tick_host_jobs` running the built loom binary's
//! `stage verify-host` and applying its result, and the session's next
//! `loom stage complete` reading the outcome. A freeze job whose contract
//! never ends is stopped by the job deadline. No socket is opened.

#[path = "integration/helpers.rs"]
#[allow(dead_code)]
mod helpers;
#[path = "daemon_completion_contracts/support.rs"]
#[allow(dead_code)]
mod support;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use chrono::Utc;
use loom::fs::session_files::{load_session_exact, save_session};
use loom::fs::stage_store::{load_stage, save_stage, update_stage};
use loom::git::worktree::WorktreeGit;
use loom::handoff::generator::load_trusted_session_checkpoint;
use loom::handoff::schema::CompletionPhase;
use loom::host_verify::runner::{HostJobRunner, RunnerConfig};
use loom::host_verify::store::{
    load_current, load_groups, load_job_file, load_job_record, load_result,
};
use loom::host_verify::submit::{submit, Submission, SubmitRequest};
use loom::host_verify::{digest, JobKind, JobRecord, JobState, RunOrigin};
use loom::models::session::{Session, SessionType};
use loom::models::stage::{AcceptanceCriterion, CommandConfinement, Stage, StageStatus};
use loom::orchestrator::{Orchestrator, OrchestratorConfig};
use loom::plan::schema::ContractSpec;
use loom::process::sandbox_probe::{
    confined_commands_runnable, skip_unless, skip_without_group_signals,
};
use loom::verify::contracts::refusal::daemon_refusal;
use loom::verify::criteria::CachePolicy;
use loom::verify::review::fingerprint::compute_local;
use loom::verify::review::store::{next_round, write_round, ReviewRound, RECORD_VERSION};
use serial_test::serial;
use tempfile::TempDir;

use support::{build_fixture, isolate_git, Fixture, SESSION, STAGE};

/// The longest a job may take to run and be applied.
const JOB_BUDGET: Duration = Duration::from_secs(120);

/// True (after reporting the skip) when loom's confinement cannot start
/// here, or a tool the relay hook needs is missing.
fn skip(test_name: &str) -> bool {
    if skip_unless(
        confined_commands_runnable(),
        test_name,
        "loom's confinement cannot start here",
    ) {
        return true;
    }
    let present = ["jq", "bash", "git"]
        .iter()
        .all(|tool| helpers::tool_available(tool));
    skip_unless(present, test_name, "jq, bash or git was not found on PATH")
        || skip_without_group_signals(test_name)
}

/// The environment the daemon's child inherits: a scratch user directory
/// with the update check off.
struct DaemonEnv {
    _home: TempDir,
    _guard: helpers::EnvVarGuard,
}

fn daemon_env() -> DaemonEnv {
    let home = TempDir::new().expect("create scratch LOOM_HOME");
    std::fs::write(home.path().join("config.toml"), "[update]\ncheck = false\n")
        .expect("write scratch user config");
    let guard = helpers::EnvVarGuard::set("LOOM_HOME", home.path());
    DaemonEnv {
        _home: home,
        _guard: guard,
    }
}

/// The `tool_use_id` of every hook call here; `loom hook run
/// loom-relay-guard` writes `.pre-<id>` before a control call, and the relay
/// refuses a control ticket without it.
const TOOL_USE_ID: &str = "toolu_e2e";

/// `loom stage complete stage-a` as the stage session.
fn complete_in_session(fx: &Fixture) -> Output {
    std::fs::write(fx.scratch_dir.join(format!(".pre-{TOOL_USE_ID}")), b"")
        .expect("write the call marker");
    fx.session_loom()
        .args(["stage", "complete", STAGE])
        .stdin(Stdio::null())
        .output()
        .expect("spawn loom stage complete")
}

fn first_line(output: &Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout.lines().next().unwrap_or_default().to_string()
}

/// Run the real `loom-relay.sh` on the Bash call that printed `output`, as a
/// direct child of this process, so its `loom hook relay` grandchild sits
/// inside the recorded session process tree.
fn run_hook(fx: &Fixture, output: &Output) -> Output {
    let payload = serde_json::json!({
        "tool_name": "Bash",
        "tool_use_id": TOOL_USE_ID,
        "tool_input": {"command": format!("loom stage complete {STAGE}")},
        "tool_response": {
            "stdout": String::from_utf8_lossy(&output.stdout),
            "stderr": String::from_utf8_lossy(&output.stderr),
        },
    })
    .to_string();
    let hook_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../loom-hooks/loom-relay.sh");
    let real_path = std::env::var_os("PATH").unwrap_or_default();
    let mut command = Command::new("bash");
    helpers::clear_relay_env(&mut command);
    command
        .arg(&hook_path)
        .env("LOOM_SESSION_ID", SESSION)
        .env("LOOM_STAGE_ID", STAGE)
        .env("LOOM_SCRATCH_DIR", &fx.scratch_dir)
        .env("LOOM_WORK_DIR", &fx.work_dir)
        .env("XDG_RUNTIME_DIR", &fx.xdg)
        .env("HOME", &fx.home)
        .env_remove("XDG_CACHE_HOME")
        .env("LOOM_BIN", helpers::loom_bin_path())
        .env("LOOM_HOOK_PATH", &real_path)
        .env("PATH", &real_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    isolate_git(&mut command);
    let mut child = command.spawn().expect("spawn loom-relay.sh");
    let stdin = child.stdin.take().expect("child stdin is piped");
    { stdin }
        .write_all(payload.as_bytes())
        .expect("write hook payload");
    child.wait_with_output().expect("wait for loom-relay.sh")
}

/// One in-process orchestrator over the fixture's state root, kept for the
/// whole test, whose runner starts the built loom binary.
fn orchestrator(fx: &Fixture, deadline: Option<Duration>) -> Orchestrator {
    let repo_root: PathBuf = fx.work_dir.parent().and_then(Path::parent).unwrap().into();
    let config = OrchestratorConfig {
        work_dir: fx.work_dir.clone(),
        repo_root,
        manual_mode: true,
        enable_skill_routing: false,
        ..Default::default()
    };
    let graph = helpers::build_test_graph(vec![(STAGE, vec![])]);
    let mut orchestrator = Orchestrator::new(config, graph).expect("construct orchestrator");
    let runner_config = RunnerConfig {
        program: PathBuf::from(helpers::loom_bin_path()),
        args_prefix: vec!["stage".to_string(), "verify-host".to_string()],
    };
    let runner = HostJobRunner::new(fx.work_dir.clone(), runner_config);
    let runner = match deadline {
        Some(deadline) => runner.with_deadline_override(deadline),
        None => runner,
    };
    orchestrator.set_host_job_runner(runner);
    orchestrator
}

/// Tick the production host-job pass every 200 ms until `job` carries its
/// `applied` marker; returns the job's final record.
fn tick_until_applied(fx: &Fixture, orchestrator: &mut Orchestrator, job: &str) -> JobRecord {
    let start = Instant::now();
    while start.elapsed() < JOB_BUDGET {
        orchestrator.tick_host_jobs();
        let marker = load_job_file(&fx.work_dir, STAGE, job, "applied").expect("read marker");
        if marker.is_some() {
            let record = load_job_record(&fx.work_dir, STAGE, job)
                .expect("read job record")
                .expect("the job keeps its record");
            println!("e2e: ran {:?}", record.state);
            println!("e2e: applied");
            return record;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    panic!("host job {job} was not applied within {JOB_BUDGET:?}");
}

/// Commit a change, request the completion in the session, relay it, drain
/// once and run the job to its application. Returns the orchestrator.
fn relay_and_run_completion(fx: &Fixture) -> Orchestrator {
    fx.commit_change("a.txt");
    request_and_run_completion(fx).0
}

/// Request the completion for HEAD and run it to its application, as
/// `relay_and_run_completion` does after its commit; also returns the job id.
fn request_and_run_completion(fx: &Fixture) -> (Orchestrator, String) {
    let requested = complete_in_session(fx);
    let stdout = String::from_utf8_lossy(&requested.stdout).into_owned();
    assert_eq!(requested.status.code(), Some(0), "{stdout}");
    let first = first_line(&requested);
    assert!(
        first.starts_with("Host job: requested (complete, "),
        "{stdout}"
    );
    let last = stdout.lines().next_back().unwrap_or_default();
    assert!(last.starts_with("LOOM_RELAY_V1"), "{stdout}");

    let hook = run_hook(fx, &requested);
    let hook_stderr = String::from_utf8_lossy(&hook.stderr);
    assert!(
        hook.status.success(),
        "loom-relay.sh must exit 0: {hook_stderr}"
    );

    let mut orchestrator = orchestrator(fx, None);
    orchestrator.drain_session_inboxes();
    let job = load_current(&fx.work_dir, STAGE)
        .expect("read the current job")
        .expect("the drain queued a host job");
    assert_eq!(job.kind, JobKind::Complete);
    println!("e2e: queued {}", job.id);
    tick_until_applied(fx, &mut orchestrator, &job.id);
    (orchestrator, job.id)
}

#[test]
#[serial]
fn a_passing_host_completion_completes_the_stage() {
    if skip("a_passing_host_completion_completes_the_stage") {
        return;
    }
    let _env = daemon_env();
    let fx = build_fixture(&["true"]);
    let _orchestrator = relay_and_run_completion(&fx);

    let stage = load_stage(STAGE, &fx.work_dir).expect("load stage");
    assert_eq!(stage.status, StageStatus::Completed);
    let outcome = complete_in_session(&fx);
    let first = first_line(&outcome);
    assert!(first.starts_with("Host job: completed"), "{first}");
    assert_eq!(outcome.status.code(), Some(0));
}

#[test]
#[serial]
fn a_failing_host_completion_leaves_the_stage_executing() {
    if skip("a_failing_host_completion_leaves_the_stage_executing") {
        return;
    }
    let _env = daemon_env();
    let fx = build_fixture(&["false"]);
    let _orchestrator = relay_and_run_completion(&fx);

    let stage = load_stage(STAGE, &fx.work_dir).expect("load stage");
    assert_eq!(stage.status, StageStatus::Executing);
    let attempt = load_trusted_session_checkpoint(STAGE, SESSION, &fx.work_dir)
        .expect("read the checkpoint")
        .expect("a trusted completion checkpoint")
        .latest
        .expect("a latest completion attempt");
    assert_eq!(attempt.phase, CompletionPhase::ToolFailed);
    let outcome = complete_in_session(&fx);
    let first = first_line(&outcome);
    assert!(first.starts_with("Host job: failed"), "{first}");
    assert_eq!(outcome.status.code(), Some(1));
}

/// Make stage-a a version 2 standard stage with unconfined acceptance criteria.
fn held_pass_stage(fx: &Fixture, checks: &[&str]) {
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.plan_version = 2;
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
        stage.acceptance = checks
            .iter()
            .map(|check| AcceptanceCriterion::Simple((*check).to_string()))
            .collect();
        Ok(())
    })
    .expect("make stage-a a version 2 standard stage");
}

/// The origin the job's result records for `label`.
fn origin_of(fx: &Fixture, job: &str, label: &str) -> Option<RunOrigin> {
    let result = load_result(&fx.work_dir, STAGE, job)
        .expect("read the job result")
        .expect("the job has a result");
    result
        .criteria
        .iter()
        .find(|outcome| outcome.label == label)
        .and_then(|outcome| outcome.origin)
}

/// Record a clean review round for HEAD, as the review gate of a version 2
/// standard stage requires before every completion.
fn record_review(fx: &Fixture) {
    let repo_root = fx.work_dir.parent().and_then(Path::parent).unwrap();
    let repo = WorktreeGit::pinned(repo_root, &fx.worktree).expect("pin the stage worktree");
    let seen = compute_local(&repo, "main").expect("fingerprint the stage's change");
    let round = ReviewRound {
        version: RECORD_VERSION,
        round: next_round(&fx.work_dir, STAGE).expect("the next review round"),
        agent_id: "reviewer".to_string(),
        harvested_at: Utc::now(),
        fingerprint: seen.value,
        base: seen.base,
        files: seen.files,
        malformed: None,
        scope: None,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
        dropped_scope: Vec::new(),
    };
    write_round(&fx.work_dir, STAGE, &round).expect("record the review round");
}

/// Commit `file`, review the result and run the completion it requests.
fn reviewed_completion(fx: &Fixture, file: &str) -> (Orchestrator, String) {
    fx.commit_change(file);
    record_review(fx);
    request_and_run_completion(fx)
}

#[test]
#[serial]
fn a_repeated_failed_host_completion_holds_the_passed_criterion() {
    if skip("a_repeated_failed_host_completion_holds_the_passed_criterion") {
        return;
    }
    let _env = daemon_env();
    let fx = build_fixture(&["true"]);
    held_pass_stage(&fx, &["true", "test -f a", "test -f b"]);
    // A second Standard record: a sole standard stage's completion confirms.
    let peer = Stage {
        id: "stage-b".to_string(),
        name: "stage-b".to_string(),
        ..Default::default()
    };
    save_stage(&peer, &fx.work_dir).expect("save the second stage");

    let _first = reviewed_completion(&fx, "other.txt");
    let outcome = complete_in_session(&fx);
    assert_eq!(outcome.status.code(), Some(1), "{outcome:?}");

    let (_second, job) = reviewed_completion(&fx, "a");
    let outcome = complete_in_session(&fx);
    let report = String::from_utf8_lossy(&outcome.stdout).into_owned();
    assert_ne!(outcome.status.code(), Some(0), "{report}");
    assert!(report.contains("acceptance-0 (kept)"), "{report}");
    assert!(report.contains("✗ acceptance-2"), "{report}");
    assert_eq!(origin_of(&fx, &job, "acceptance-0"), Some(RunOrigin::Kept));
    assert_eq!(origin_of(&fx, &job, "acceptance-1"), Some(RunOrigin::Ran));

    let (_third, job) = reviewed_completion(&fx, "b");
    let outcome = complete_in_session(&fx);
    let report = String::from_utf8_lossy(&outcome.stdout).into_owned();
    assert_eq!(outcome.status.code(), Some(0), "{report}");
    for label in ["acceptance-0", "acceptance-1"] {
        assert_eq!(origin_of(&fx, &job, label), Some(RunOrigin::Kept));
    }
    assert_eq!(origin_of(&fx, &job, "acceptance-2"), Some(RunOrigin::Ran));
    let stage = load_stage(STAGE, &fx.work_dir).expect("load stage");
    assert_eq!(stage.status, StageStatus::Completed);
}

/// Make stage-a a v2 contract stage whose one contract never ends.
fn never_ending_contract_stage(fx: &Fixture) {
    let mut session = load_session_exact(&fx.work_dir, SESSION)
        .expect("load stage session")
        .expect("the fixture has a stage session");
    session.session_type = SessionType::Contract;
    session.tracking_key = Session::derive_tracking_key(STAGE, SessionType::Contract);
    save_session(&session, &fx.work_dir).expect("save contract writer");
    let file = "tests/never_contract.rs";
    std::fs::create_dir_all(fx.worktree.join("tests")).expect("create tests dir");
    std::fs::write(fx.worktree.join(file), "#[test]\nfn never() {}\n").expect("write contract");
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.plan_version = 2;
        stage.contracts = vec![ContractSpec {
            id: "never-ends".to_string(),
            file: file.to_string(),
            test: Some("sleep 600".to_string()),
            runner: None,
            cwd: None,
            scenario: "the contract runs".to_string(),
            rejects: "nothing: it never ends".to_string(),
        }];
        Ok(())
    })
    .expect("make stage-a a contract stage");
}

fn assert_groups_gone(fx: &Fixture, job_id: &str) {
    for pgid in load_groups(&fx.work_dir, STAGE, job_id).expect("read groups") {
        let group = nix::unistd::Pid::from_raw(i32::try_from(pgid).unwrap());
        let alive = nix::sys::signal::killpg(group, None);
        assert_eq!(alive, Err(nix::errno::Errno::ESRCH), "group {pgid} lives");
    }
}

#[test]
#[serial]
fn a_contract_that_never_ends_is_stopped_by_the_job_deadline() {
    if skip("a_contract_that_never_ends_is_stopped_by_the_job_deadline") {
        return;
    }
    let _env = daemon_env();
    let fx = build_fixture(&["true"]);
    never_ending_contract_stage(&fx);
    let head = fx.head();
    let tree = digest::freeze_digest(&fx.work_dir, STAGE, &fx.worktree).unwrap();
    let request = SubmitRequest {
        stage_id: STAGE,
        session_id: SESSION,
        request_id: "r1",
        kind: JobKind::Freeze,
        head: &head,
        tree_digest: &tree,
        cache: CachePolicy::Use,
        criteria: None,
    };
    let job = match submit(&fx.work_dir, &request, Utc::now()).expect("submit") {
        Submission::Queued(job) => job,
        other => panic!("expected a queued freeze job, got {other:?}"),
    };
    let mut orchestrator = orchestrator(&fx, Some(Duration::from_secs(5)));

    let record = tick_until_applied(&fx, &mut orchestrator, &job.id);

    assert_eq!(record.state, JobState::Failed, "{record:?}");
    let detail = record.detail.clone().unwrap_or_default();
    assert!(detail.contains("deadline of"), "{detail}");
    assert_groups_gone(&fx, &job.id);
    let stage = load_stage(STAGE, &fx.work_dir).expect("load stage");
    assert_eq!(
        stage.status,
        StageStatus::Executing,
        "a refusal parks nothing"
    );
    let refusal = daemon_refusal(&fx.work_dir, STAGE)
        .expect("read the refused-freeze record")
        .expect("the refusal is recorded for adjudication");
    assert_eq!(refusal.session_id, SESSION);
    assert!(
        refusal.problems.iter().any(|p| p.contains("deadline of")),
        "{:?}",
        refusal.problems
    );
}

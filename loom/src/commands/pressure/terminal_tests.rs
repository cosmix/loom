//! Stopping a pressure step, its Codex run and its report.

use super::*;
#[cfg(target_os = "linux")]
use crate::pressure::codex_run::spawn_codex_with_fallback;
#[cfg(target_os = "linux")]
use crate::pressure::PressureDriver;
#[cfg(target_os = "linux")]
use crate::test_stand_in::StandIn;
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::os::unix::fs::PermissionsExt;
#[cfg(target_os = "linux")]
use std::time::Instant;

/// `exec` for a fake Codex attempt run through `/bin/sh` in the repo: a
/// descendant in its group that records its pid and outlives the leader's
/// `wait` unless the whole group is stopped.
#[cfg(target_os = "linux")]
const WAITING_CODEX: &str =
    "sh -c 'echo $$ > descendant.pid; sleep 30; echo review > review.md' &\nwait\n";

#[cfg(target_os = "linux")]
fn descendant_of(repo: &Path) -> u32 {
    wait_for_file(&repo.join("descendant.pid"));
    // The shell creates the file before it writes the pid.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(pid) = fs::read_to_string(repo.join("descendant.pid"))
            .unwrap()
            .trim()
            .parse()
        {
            return pid;
        }
        assert!(Instant::now() < deadline, "descendant.pid stayed empty");
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(target_os = "linux")]
fn test_models() -> crate::pressure::models::PressureModels {
    crate::pressure::models::PressureModels {
        claude: "model".into(),
        claude_effort: "high".into(),
        codex: "codex-model".into(),
        codex_effort: "high".into(),
        address: "model".into(),
        address_effort: "high".into(),
        agy: "gemini-4-carbon".into(),
        agy_effort: "high".into(),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_claude_only_round_starts_no_codex_process() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    // A Codex started with `/bin/sh` as its binary would run `exec`.
    fs::write(root.join("exec"), "touch codex-ran\n").unwrap();
    let models = test_models();
    let mut driver = TerminalDriver {
        claude_path: Path::new("/bin/true"),
        codex_path: Some(Path::new("/bin/sh")),
        repo_root: root,
        marker: &root.join("marker"),
        codex_log: &root.join("codex.log"),
        report: &root.join("review.md"),
        models: &models,
        loom_bin: Path::new("/usr/local/bin/loom"),
        retirement: CodexRetirement::default(),
        agy: None,
    };

    let result = driver
        .run_pressure(1, "/pressure plan.md", None, None)
        .unwrap();

    assert_eq!(result.verdict, StepVerdict::Continue);
    assert_eq!(result.codex_model_used, None);
    assert!(!root.join("codex.log").exists());
    assert!(!root.join("codex-ran").exists());
}

/// A failed write of the agy report is a failed review: the run goes on past `/address`
/// (skipped: no review was left) to the record, which names the agy model.
#[cfg(target_os = "linux")]
#[test]
fn a_failed_agy_report_write_still_records_the_run() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    let plan = root.join("PLAN-x.md");
    fs::write(&plan, "# Plan x\n\n<!-- END loom METADATA -->\n").unwrap();
    // The report's directory does not exist, so loom cannot write the answer.
    let agy_report = root.join("missing-dir/agy-PLAN-x.md");
    let models = test_models();
    let mut driver = TerminalDriver {
        claude_path: Path::new("/bin/true"),
        codex_path: None,
        repo_root: root,
        marker: &root.join("marker"),
        codex_log: &root.join("codex.log"),
        report: &root.join("codex-PLAN-x.md"),
        models: &models,
        loom_bin: Path::new("/usr/local/bin/loom"),
        retirement: CodexRetirement::default(),
        agy: Some(AgyReviewer {
            model: "gemini-4-carbon".into(),
            effort: "high".into(),
            label: "gemini-4-carbon-high".into(),
            timeout: Duration::from_secs(60),
            report: agy_report.clone(),
            spawn: crate::pressure::agy_env::test_support::recording_spawn,
            slot: AgyStopSlot::default(),
        }),
    };
    let input = crate::pressure::PipelineInput {
        rounds: 1,
        invocation: "PLAN-x.md",
        report: &root.join("codex-PLAN-x.md"),
        plan_path: &plan,
        claude_model: "model",
        today: chrono::NaiveDate::from_ymd_opt(2026, 10, 26).unwrap(),
        codex: false,
        agy_report: &agy_report,
        agy: true,
    };

    let outcome = crate::pressure::run_pipeline(&mut driver, &input).unwrap();

    let crate::pressure::PipelineOutcome::Recorded { line } = outcome else {
        panic!("a failed agy write stopped the run: {outcome:?}");
    };
    assert!(line.contains("Agy gemini-4-carbon-high"), "{line}");
    assert!(!agy_report.exists());
}

#[test]
fn a_blank_review_is_not_announced_as_written() {
    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("review.md");
    std::fs::write(&report, "  \n\n").unwrap();
    let (written, line) = codex_review_line(&report, "gpt-9-x");
    assert!(!written);
    assert!(line.contains("wrote no review"), "{line}");
    assert!(line.ends_with("/address is skipped"), "{line}");
}

#[cfg(unix)]
#[test]
fn fallback_lines_names_a_single_unavailable_model() {
    use std::os::unix::process::ExitStatusExt;
    let mut outcome = CodexOutcome {
        status: std::process::ExitStatus::from_raw(256),
        model_used: "gpt-9-x".into(),
        notes: Vec::new(),
        tried: vec!["gpt-9-x".into()],
        exhausted: true,
    };
    let last = fallback_lines(&outcome).pop().unwrap();
    assert!(last.contains("gpt-9-x"), "{last}");
    assert!(last.contains("is not available to this account"), "{last}");
    outcome.exhausted = false;
    assert!(fallback_lines(&outcome).is_empty());
}

/// Ctrl-C at Claude's prompt is a keystroke, not a signal, so a Claude that
/// exits 130 is the only sign of it. The run stops either way and deletes
/// the report, so Codex has nothing left to contribute.
#[cfg(target_os = "linux")]
#[test]
fn an_interrupted_claude_retires_codex_instead_of_waiting_for_it() {
    crate::process::sandbox_probe::require_group_signals!(
        "an_interrupted_claude_retires_codex_instead_of_waiting_for_it"
    );
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    fs::write(root.join("exec"), WAITING_CODEX).unwrap();
    let claude = root.join("claude");
    fs::write(
        &claude,
        "#!/bin/sh\nwhile [ ! -s descendant.pid ]; do sleep 0.01; done\nexit 130\n",
    )
    .unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let models = test_models();
    let mut driver = TerminalDriver {
        claude_path: &claude,
        codex_path: Some(Path::new("/bin/sh")),
        repo_root: root,
        marker: &root.join("marker"),
        codex_log: &root.join("codex.log"),
        report: &root.join("review.md"),
        models: &models,
        loom_bin: Path::new("/usr/local/bin/loom"),
        retirement: CodexRetirement::default(),
        agy: None,
    };

    let started = Instant::now();
    let result = driver
        .run_pressure(1, "/pressure plan.md", Some("$pressure plan.md"), None)
        .unwrap();

    assert!(
        started.elapsed() < Duration::from_secs(20),
        "the driver waited for a run the user interrupted"
    );
    let StepVerdict::Stop { step, reason } = result.verdict else {
        panic!("an interrupted Claude stops the run");
    };
    assert_eq!(step, "round 1 /pressure");
    assert!(reason.contains("claude exited with code 130"), "{reason}");
    wait_for_exit(descendant_of(root));
}

#[cfg(target_os = "linux")]
const SIGNAL_REPO_ENV: &str = "LOOM_TEST_PRESSURE_SIGNAL_REPO";

/// The child side of the signal test: install the handler, start Codex, and
/// wait for the parent's signal, which ends this process.
#[cfg(target_os = "linux")]
fn await_signal_with_codex_running(repo: &Path) -> ! {
    let retirement = CodexRetirement::default();
    let report = repo.join("codex-PLAN-x.md");
    let notice = interrupted_notice("doc/plans/PLAN-x.md", Some(&report), None);
    retire_on_signal(retirement.clone(), AgyStopSlot::default(), notice).unwrap();
    let _run = retirement
        .spawn_with_fallback(
            Path::new("/bin/sh"),
            repo,
            "$pressure plan.md",
            &repo.join("codex.log"),
            vec!["first".into()],
            "high",
        )
        .unwrap();
    thread::sleep(Duration::from_secs(60));
    panic!("no signal arrived");
}

/// The handler in a child process: one is allowed per process, and it ends
/// the process it runs in. It says the plan was not recorded: a run cut short
/// by `pkill -x loom` otherwise left no sign that its record step never ran.
#[cfg(target_os = "linux")]
#[test]
fn a_termination_signal_retires_codex_and_exits_130() {
    use nix::sys::signal::{kill, Signal};
    use nix::unistd::Pid;
    use std::io::Read;

    if let Some(repo) = std::env::var_os(SIGNAL_REPO_ENV) {
        await_signal_with_codex_running(Path::new(&repo));
    }
    crate::test_stand_in::require_signals!();
    for signal in [Signal::SIGINT, Signal::SIGTERM, Signal::SIGHUP] {
        let repo = tempfile::tempdir().unwrap();
        fs::write(repo.path().join("exec"), WAITING_CODEX).unwrap();
        let mut driver = StandIn::direct(
            std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "commands::pressure::terminal::tests::\
                     a_termination_signal_retires_codex_and_exits_130",
                    "--nocapture",
                ])
                .env(SIGNAL_REPO_ENV, repo.path())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped()),
        );
        let descendant = descendant_of(repo.path());

        kill(Pid::from_raw(driver.id() as i32), signal).unwrap();

        let status = driver.wait_within(Duration::from_secs(20));
        assert_eq!(status.code(), Some(130), "{signal}");
        let mut stderr = String::new();
        driver
            .child()
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut stderr)
            .unwrap();
        let report = repo.path().join("codex-PLAN-x.md");
        assert!(
            stderr.contains(&format!(
                "doc/plans/PLAN-x.md was not recorded as pressure-tested; \
                 the Codex review, if written, is at {}",
                report.display()
            )),
            "{signal}: {stderr}"
        );
        wait_for_exit(descendant);
    }
}

#[test]
fn stop_verdict_identifies_the_round_and_step_and_preserves_the_reason() {
    let reason = "claude exited with code 130 — stopping pressure run.";
    for slash in ["/pressure", "/address"] {
        assert_eq!(
            step_verdict(2, slash, Some(reason.to_string())),
            StepVerdict::Stop {
                step: format!("round 2 {slash}"),
                reason: reason.to_string(),
            }
        );
    }
    assert_eq!(step_verdict(2, "/address", None), StepVerdict::Continue);
}

#[cfg(target_os = "linux")]
#[test]
fn foreground_error_stops_codex_descendants_before_report_cleanup() {
    let repo = tempfile::tempdir().unwrap();
    let run = active_fake_codex(repo.path());
    let leader = run.current_pid();
    let error = run_foreground_with_codex(run, || {
        wait_for_file(&repo.path().join("descendant.pid"));
        run_claude_foreground(
            &repo.path().join("missing-claude"),
            repo.path(),
            "/pressure plan.md",
            &repo.path().join("marker"),
            "test",
            "high",
            Path::new("/usr/local/bin/loom"),
        )
    })
    .err()
    .unwrap();
    assert_eq!(error.to_string(), "failed to spawn claude");
    let descendant: u32 = fs::read_to_string(repo.path().join("descendant.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    wait_for_exit(leader);
    wait_for_exit(descendant);
    assert_eq!(
        fs::read_to_string(repo.path().join("attempts")).unwrap(),
        "first\n"
    );
    crate::claude::remove_if_exists(&repo.path().join("review.md")).unwrap();
    fs::write(repo.path().join("release"), "go").unwrap();
    assert!(!repo.path().join("review.md").exists());
}

#[cfg(target_os = "linux")]
fn active_fake_codex(repo: &Path) -> CodexRun {
    let script = "for arg in \"$@\"; do\n\
                  if [ \"$prev\" = -m ]; then model=$arg; fi\n\
                  prev=$arg\n\
                  done\n\
                  echo \"$model\" >> attempts\n\
                  sh -c 'echo $$ > descendant.pid; while [ ! -e release ]; do sleep 0.05; done; echo review > review.md' &\n\
                  echo $! > child.pid\n\
                  echo \"ERROR: model not found: $model\" >&2\n\
                  wait\n";
    fs::write(repo.join("exec"), script).unwrap();
    spawn_codex_with_fallback(
        Path::new("/bin/sh"),
        repo,
        "$pressure plan.md",
        &repo.join("codex.log"),
        vec!["first".into(), "fallback".into()],
        "high",
    )
    .unwrap()
}

#[cfg(target_os = "linux")]
fn wait_for_file(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !path.exists() {
        assert!(
            Instant::now() < deadline,
            "{} never appeared",
            path.display()
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(target_os = "linux")]
fn process_running(pid: u32) -> bool {
    let path = format!("/proc/{pid}/stat");
    fs::read_to_string(path).ok().is_some_and(|stat| {
        stat.rsplit_once(") ")
            .is_some_and(|(_, tail)| !tail.starts_with('Z'))
    })
}

#[cfg(target_os = "linux")]
fn wait_for_exit(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while process_running(pid) {
        assert!(
            Instant::now() < deadline,
            "process {pid} outlived cancellation"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn an_interrupted_claude_only_run_names_no_codex_review() {
    let notice = interrupted_notice("doc/plans/PLAN-x.md", None, None);
    assert!(notice.contains("was not recorded"), "{notice}");
    assert!(!notice.contains("Codex"), "{notice}");
    assert!(!notice.contains("agy"), "{notice}");
}

#[test]
fn an_interrupted_agy_run_names_the_agy_review() {
    let codex = Path::new("/repo/doc/plans/codex-PLAN-x.md");
    let agy = Path::new("/repo/doc/plans/agy-PLAN-x.md");
    let both = interrupted_notice("doc/plans/PLAN-x.md", Some(codex), Some(agy));
    assert!(
        both.contains(
            "; the Codex review, if written, is at /repo/doc/plans/codex-PLAN-x.md\
             ; the agy review, if written, is at /repo/doc/plans/agy-PLAN-x.md. "
        ),
        "{both}"
    );
    let agy_only = interrupted_notice("doc/plans/PLAN-x.md", None, Some(agy));
    assert!(
        agy_only.contains("; the agy review, if written, is at /repo/doc/plans/agy-PLAN-x.md"),
        "{agy_only}"
    );
    assert!(!agy_only.contains("Codex"), "{agy_only}");
}

#[test]
fn a_skipped_address_keeps_the_codex_wording_without_agy() {
    assert_eq!(
        address_skipped_line(2, false),
        "round 2: Codex wrote no review; /address skipped"
    );
    assert_eq!(
        address_skipped_line(2, true),
        "round 2: no reviewer wrote a review; /address skipped"
    );
}

//! `loom pressure` through the real command path, with the agy seam replaced. A run installs
//! a signal handler, one per process, so each case runs its command in a child of this test
//! binary: the same test function is the parent and, with `CASE_ENV` set, the child.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::TempDir;

use crate::pressure::agy_env::test_support::{
    dispatch_and_exit, install, native, no_codex, recording_spawn, run_in_child, ANSWER_ENV,
    CAPTURE_ENV, CASE_ENV, PLAN_ENV,
};

const PLAN: &str = "doc/plans/PLAN-x.md";
const PLAN_TEXT: &str = "# Plan x\n\n<!-- END loom METADATA -->\n";
/// Separates the arguments of the command a child runs.
const ARG_SEPARATOR: char = '\u{1f}';

/// Child side: when this process is a child, run the command named by `CASE_ENV` and exit.
fn run_case_if_child() {
    let Some(case) = std::env::var_os(CASE_ENV) else {
        return;
    };
    let case = case.into_string().expect("a UTF-8 case");
    let argv: Vec<&str> = case.split(ARG_SEPARATOR).collect();
    let _seam = install(native, recording_spawn, no_codex);
    dispatch_and_exit(&argv);
}

/// A temporary git repository with the plan, stale reports beside it, a `claude` that exits
/// at once first on PATH, and a fresh `LOOM_HOME`.
struct Repo {
    root: PathBuf,
    scratch: TempDir,
    _repo: TempDir,
}

impl Repo {
    fn new(project_config: Option<&str>) -> Self {
        let repo = TempDir::new().unwrap();
        let root = repo.path().canonicalize().unwrap();
        let status = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&root)
            .status()
            .unwrap();
        assert!(status.success(), "git init failed");
        std::fs::create_dir_all(root.join("doc/plans")).unwrap();
        seed_plan(&root.join(PLAN));
        if let Some(config) = project_config {
            std::fs::create_dir_all(root.join(".loom/work")).unwrap();
            std::fs::write(root.join(".loom/work/config.toml"), config).unwrap();
        }
        let scratch = TempDir::new().unwrap();
        std::fs::create_dir_all(scratch.path().join("bin")).unwrap();
        std::fs::create_dir_all(scratch.path().join("loom-home")).unwrap();
        // A script, since macOS has no /bin/true to link to.
        let claude = scratch.path().join("bin/claude");
        std::fs::write(&claude, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&claude, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        Self {
            root,
            scratch,
            _repo: repo,
        }
    }

    fn capture(&self) -> PathBuf {
        self.scratch.path().join("capture")
    }

    /// Run `loom <args>` in a child of `test`, in the repository.
    fn run(&self, test: &str, args: &[&str]) -> Output {
        let mut argv = vec!["loom"];
        argv.extend_from_slice(args);
        let case = argv.join(&ARG_SEPARATOR.to_string());
        let path = std::env::join_paths(std::iter::once(self.scratch.path().join("bin")).chain(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
        ))
        .unwrap();
        let loom_home = self.scratch.path().join("loom-home");
        let capture = self.capture();
        let envs: [(&str, &OsStr); 6] = [
            (CASE_ENV, OsStr::new(&case)),
            ("PATH", path.as_os_str()),
            ("LOOM_HOME", loom_home.as_os_str()),
            (CAPTURE_ENV, capture.as_os_str()),
            (PLAN_ENV, OsStr::new(PLAN)),
            (ANSWER_ENV, OsStr::new("1. an agy finding")),
        ];
        run_in_child(
            &format!("commands::pressure::dispatch_tests::{test}"),
            &envs,
            &self.root,
        )
    }
}

/// The plan at `plan` with a stale Codex and agy report beside it.
fn seed_plan(plan: &Path) {
    std::fs::write(plan, PLAN_TEXT).unwrap();
    for report in reports(plan) {
        std::fs::write(report, "1. stale").unwrap();
    }
}

fn reports(plan: &Path) -> [PathBuf; 2] {
    [
        crate::pressure::paths::codex_report_path(plan),
        crate::pressure::paths::agy_report_path(plan),
    ]
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "exit {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        text(&output.stdout),
        text(&output.stderr)
    );
}

const AGY_PAIR: &str = "[pressure]\nagy_model = \"gemini-4-neon\"\nagy_effort = \"medium\"\n";

#[test]
fn pressure_dispatch_runs_agy_and_cleans_reports() {
    run_case_if_child();
    let repo = Repo::new(Some(AGY_PAIR));

    let output = repo.run(
        "pressure_dispatch_runs_agy_and_cleans_reports",
        &["pressure", PLAN, "--rounds", "1"],
    );

    assert_success(&output);
    let capture = std::fs::read_to_string(repo.capture()).expect("agy was asked to review");
    let expected = format!(
        "model=gemini-4-neon\neffort=medium\nwritable=false\ncwd={}\n",
        repo.root.display()
    );
    assert!(capture.starts_with(&expected), "{capture}");
    assert!(!capture.contains("cwd_entries=0\n"), "{capture}");
    assert!(capture.contains("prompt_has_plan=true\n"), "{capture}");
    assert_eq!(capture.matches("--\n").count(), 1, "{capture}");
    for report in reports(&repo.root.join(PLAN)) {
        assert!(!report.exists(), "{} outlived the run", report.display());
    }
    let plan = std::fs::read_to_string(repo.root.join(PLAN)).unwrap();
    assert!(plan.contains("Agy gemini-4-neon-medium"), "{plan}");
}

#[test]
fn pressure_dispatch_flags_override_configured_agy_pair() {
    run_case_if_child();
    let repo = Repo::new(Some(AGY_PAIR));

    let output = repo.run(
        "pressure_dispatch_flags_override_configured_agy_pair",
        &[
            "pressure",
            PLAN,
            "--rounds",
            "1",
            "--agy-model",
            "gemini-helium",
            "--agy-effort",
            "low",
        ],
    );

    assert_success(&output);
    let capture = std::fs::read_to_string(repo.capture()).expect("agy was asked to review");
    assert!(
        capture.starts_with("model=gemini-helium\neffort=low\nwritable=false\n"),
        "{capture}"
    );
}

#[test]
fn pressure_dispatch_external_plan_skips_agy() {
    run_case_if_child();
    let repo = Repo::new(None);
    let outside = TempDir::new().unwrap();
    let plan = outside.path().canonicalize().unwrap().join("PLAN-x.md");
    seed_plan(&plan);

    let output = repo.run(
        "pressure_dispatch_external_plan_skips_agy",
        &["pressure", plan.to_str().unwrap(), "--rounds", "1"],
    );

    assert_success(&output);
    assert!(!repo.capture().exists(), "agy was asked to review");
    let stdout = text(&output.stdout);
    assert!(stdout.contains("agy review skipped:"), "{stdout}");
    assert!(stdout.contains("is outside the repository"), "{stdout}");
    for report in reports(&plan) {
        assert!(!report.exists(), "{} outlived the run", report.display());
    }
}

#[test]
fn pressure_dispatch_dry_run_lists_agy_and_both_deletes() {
    run_case_if_child();
    let repo = Repo::new(None);

    let output = repo.run(
        "pressure_dispatch_dry_run_lists_agy_and_both_deletes",
        &["pressure", PLAN, "--rounds", "2", "--dry-run"],
    );

    assert_success(&output);
    assert!(!repo.capture().exists(), "a dry run started agy");
    let stdout = text(&output.stdout);
    let [codex_report, agy_report] = reports(&repo.root.join(PLAN));
    for expected in [
        "agy gemini-4-carbon-high read-only review of doc/plans/PLAN-x.md".to_owned(),
        format!("Agy report (by loom):    {}", agy_report.display()),
    ] {
        assert!(stdout.contains(&expected), "{expected:?} absent:\n{stdout}");
    }
    let deletes: Vec<&str> = stdout
        .lines()
        .filter(|line| line.contains(". delete report "))
        .collect();
    let delete_codex = format!("delete report {}", codex_report.display());
    let delete_agy = format!("delete report {}", agy_report.display());
    assert_eq!(deletes.len(), 6, "{stdout}");
    for pair in deletes.chunks(2) {
        assert!(pair[0].ends_with(&delete_codex), "{stdout}");
        assert!(pair[1].ends_with(&delete_agy), "{stdout}");
    }
    assert!(
        codex_report.exists() && agy_report.exists(),
        "a dry run deleted a report"
    );
}

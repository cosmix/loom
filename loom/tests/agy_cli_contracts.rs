//! Contracts of `loom agy status` and `loom agy login`: status never starts
//! agy outside loom's boundary, sweeps stale run homes, and skips the live
//! probe without a loom login; login is refused inside a loom session.
use std::fs::{DirBuilder, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, SystemTime};

#[path = "test_support/mod.rs"]
mod test_support;

use test_support::{loom_command, write_executable};

/// `create_dir_all` with mode 0700 for every directory it creates: the run-home
/// sweep refuses a directory that group or others can write, and a temporary
/// directory made under umask 002 is 0775.
fn private_dirs(path: &Path) {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .expect("a private directory");
}

/// A temporary HOME and LOOM_HOME, and a PATH directory whose `agy` creates a
/// marker file when anything runs it.
struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    agy: PathBuf,
    marker: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o700))
            .tempdir()
            .expect("a temp dir");
        let root = dir.path().canonicalize().expect("a canonical temp dir");
        for name in ["home", "loom-home", "bin"] {
            private_dirs(&root.join(name));
        }
        let marker = root.join("agy-ran");
        let agy = root.join("bin/agy");
        write_executable(
            &agy,
            &format!("#!/bin/sh\ntouch '{}'\nexit 0\n", marker.display()),
        );
        Self {
            _dir: dir,
            root,
            agy,
            marker,
        }
    }

    fn loom_home(&self) -> PathBuf {
        self.root.join("loom-home")
    }

    fn run(&self, args: &[&str], extra_env: &[(&str, &str)]) -> Output {
        let host_path = std::env::var_os("PATH").unwrap_or_default();
        let mut entries = vec![self.root.join("bin")];
        entries.extend(std::env::split_paths(&host_path));
        let mut command = loom_command();
        command
            .args(args)
            .env("HOME", self.root.join("home"))
            .env("LOOM_HOME", self.loom_home())
            .env("PATH", std::env::join_paths(entries).expect("a PATH"))
            .current_dir(&self.root);
        for (name, value) in extra_env {
            command.env(name, value);
        }
        command.output().expect("loom runs")
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `$LOOM_HOME/agy/runs/<id>` with no lease, last modified `age` ago.
fn seed_stale_run(loom_home: &Path, age: Duration) -> PathBuf {
    let id = loom::native_worker::ids::mint_invocation_id().expect("an invocation id");
    let run = loom_home.join("agy/runs").join(id);
    private_dirs(&run);
    let handle = std::fs::File::open(&run).expect("the run directory");
    handle
        .set_modified(SystemTime::now() - age)
        .expect("an old mtime");
    run
}

#[test]
fn status_starts_no_agy() {
    let fixture = Fixture::new();
    let stale = seed_stale_run(&fixture.loom_home(), Duration::from_secs(700));
    let output = fixture.run(&["agy", "status"], &[]);
    let stdout = text(&output.stdout);
    assert!(
        output.status.success(),
        "status exits 0: {stdout}\n{}",
        text(&output.stderr)
    );
    assert!(
        stdout.contains(&fixture.agy.display().to_string()),
        "status names the agy found on PATH: {stdout}"
    );
    assert!(stdout.contains("not signed in"), "no loom login: {stdout}");
    assert!(!fixture.marker.exists(), "status started agy");
    assert!(
        std::fs::symlink_metadata(&stale).is_err(),
        "the stale lease-less run is swept"
    );
}

#[test]
fn login_refused_in_stage_session() {
    let fixture = Fixture::new();
    let output = fixture.run(&["agy", "login"], &[("LOOM_STAGE_ID", "s1")]);
    let stderr = text(&output.stderr);
    assert!(!output.status.success(), "login inside a stage is refused");
    assert!(
        stderr.contains("loom session"),
        "the refusal names it: {stderr}"
    );
    assert!(!fixture.marker.exists(), "login started agy");
    assert!(
        std::fs::symlink_metadata(fixture.loom_home().join("agy")).is_err(),
        "a refused login creates no agy directory"
    );
}

#[test]
fn status_live_skips_without_login() {
    let fixture = Fixture::new();
    let output = fixture.run(&["agy", "status", "--live"], &[]);
    let stdout = text(&output.stdout);
    assert!(
        output.status.success(),
        "status --live exits 0: {stdout}\n{}",
        text(&output.stderr)
    );
    let lines: Vec<&str> = stdout.lines().collect();
    let last = lines.last().copied().unwrap_or_default();
    assert!(last.starts_with("live: skipped: "), "last line: {stdout}");
    let before = lines.iter().rev().nth(1).copied().unwrap_or_default();
    assert!(
        before.starts_with("lane: unavailable: "),
        "lane line: {stdout}"
    );
    assert!(!fixture.marker.exists(), "status --live started agy");
}

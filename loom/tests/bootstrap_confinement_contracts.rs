//! Contract `bootstrap-refuses-an-unconfinable-claude`: `loom knowledge bootstrap` starts no
//! session when the installed `claude` lacks the flags loom confines a session with.
//!
//! The run uses a fake `claude`, a scratch HOME with this build's hooks installed, and a PATH
//! limited to the fake's directory, the real git's directory, `/usr/bin` and `/bin`.

#[path = "test_support/mod.rs"]
mod test_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

use tempfile::TempDir;

use test_support::git_repo::{isolate, TestRepo};

/// A scratch host. It lives under the build's scratch directory because loom refuses a session
/// scratch root under `/tmp`, which would hide the refusal this contract is about.
struct Host {
    root: TempDir,
}

impl Host {
    fn new() -> Host {
        let root = tempfile::Builder::new()
            .prefix("bootstrap-confinement")
            .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .expect("create scratch host");
        let host = Host { root };
        for dir in ["bin", "home", "loom-home"] {
            fs::create_dir(host.path(dir)).expect("create scratch host directory");
        }
        fs::write(
            host.path("loom-home/config.toml"),
            "[update]\ncheck = false\n",
        )
        .expect("write scratch user config");
        loom::fs::permissions::install_loom_hooks_to(&host.path("home/.claude/hooks/loom"))
            .expect("install hooks into the scratch home");
        test_support::write_executable(&host.path("bin/claude"), &host.fake_claude());
        close_loom_binary_to_group();
        host
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    /// Answers a help or version query without naming any confinement flag, and records every
    /// other run. The log path is part of the script: a confined launch clears the environment.
    fn fake_claude(&self) -> String {
        format!(
            r#"#!/bin/sh
case "$1" in
  --help|-h) printf 'Usage: claude [options] [prompt]\n  --model <model>\n'; exit 0 ;;
  --version|-v) printf '2.0.0 (Claude Code)\n'; exit 0 ;;
esac
printf 'session: %s\n' "$1" >> '{}'
exit 0
"#,
            self.path("sessions.log").display()
        )
    }

    /// The runs the fake recorded, one line each.
    fn sessions(&self) -> String {
        match fs::read_to_string(self.path("sessions.log")) {
            Ok(log) => log,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => panic!("read the fake's log: {error}"),
        }
    }

    fn bootstrap(&self, repo: &Path) -> Output {
        let mut command = test_support::loom_command();
        isolate(&mut command);
        let path = format!(
            "{}:{}:/usr/bin:/bin",
            self.path("bin").display(),
            real_git_dir().display()
        );
        command
            .args(["knowledge", "bootstrap"])
            .current_dir(repo)
            .env("PATH", path)
            .env("HOME", self.path("home"))
            .env("LOOM_HOME", self.path("loom-home"))
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("XDG_RUNTIME_DIR")
            .stdin(Stdio::null())
            .output()
            .expect("run loom knowledge bootstrap")
    }
}

/// Drop group and world write from the built binary, which a umask of 002 leaves on it: loom
/// refuses to confine a session with such a binary, whatever the installed `claude` supports.
fn close_loom_binary_to_group() {
    let command = test_support::loom_command();
    let binary = Path::new(command.get_program());
    let mode = fs::metadata(binary)
        .expect("stat the loom binary")
        .permissions()
        .mode();
    if mode & 0o022 != 0 {
        fs::set_permissions(binary, fs::Permissions::from_mode(mode & !0o022))
            .expect("drop group and world write from the loom binary");
    }
}

/// The directory of the first executable `git` on the test process's PATH.
fn real_git_dir() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is set");
    std::env::split_paths(&path)
        .find(|dir| {
            dir.join("git")
                .metadata()
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
        .expect("git on PATH")
}

#[test]
fn bootstrap_refuses_an_unconfinable_claude() {
    let host = Host::new();
    let repo = TestRepo::builder()
        .seed(
            "src/lib.rs",
            "pub fn answer() -> u32 {\n    42\n}\n",
            "fixture",
        )
        .create();
    test_support::write_main_checkout_identity(repo.path(), &repo.path().join(".loom/work"));

    let output = host.bootstrap(repo.path());

    let report = format!(
        "{}\n--- stdout\n{}\n--- stderr\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let sessions = host.sessions();
    assert!(
        sessions.is_empty(),
        "bootstrap started a claude it cannot confine:\n{sessions}\n{report}"
    );
    assert!(
        !output.status.success(),
        "bootstrap reported success without a session it could confine: {report}"
    );
}

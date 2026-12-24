//! Fixture repositories, fake `claude` scripts and a runner for the
//! `loom knowledge bootstrap` integration tests.
//!
//! Every command built here runs with git's global config and the XDG config
//! home isolated, with a scratch `HOME` holding this build's hooks, without
//! the test process's Anthropic and Claude Code variables, and with `PATH`
//! limited to the fake's directory, the real git's directory, `/usr/bin` and
//! `/bin`: `find_claude_path` falls back to `~/.claude/local/claude`, so a fake
//! that is not found must never let a real, billed session start.
//!
//! A session starts with a cleared environment, so the paths a fake writes are
//! part of its script.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

use super::helpers::test_support::git_repo::git;
use super::helpers::{init_test_repo, loom_bin_path, loom_cmd};

/// Logs its invocation and exits 0 without touching the marker.
pub const LOG_AND_EXIT: &str = "printf 'invoked\\n' >> \"$FAKE_LOG\"\nexit 0\n";

/// Exits 1 without touching the marker.
pub const EXIT_1: &str = "exit 1\n";

/// Touches the marker and exits at once: the marker-then-exit race.
pub const MARKER_THEN_EXIT: &str = "touch_marker \"$@\"\nexit 0\n";

/// Logs, records its argv, writes one entry into every tier-1 file, copies
/// the brief, touches the marker, then waits for loom's SIGTERM. `$PPID` is
/// the loom process, so each run's headings are unique.
pub const COMPLETING_FAKE: &str = r###"printf 'invoked\n' >> "$FAKE_LOG"
printf '%s\n' "$@" > "$FAKE_ARGS"
for f in architecture entry-points patterns conventions mistakes stack concerns; do
  "$LOOM_BIN" knowledge update "$f" "## Fake $f Entry $PPID" || exit 1
done
cat ".loom/work/bootstrap/brief-$PPID.md" >> "$FAKE_BRIEF"
touch_marker "$@"
exec sleep 30
"###;

/// Records its argv, the settings file named after `--settings` and the API key
/// variables it was given, then touches the marker.
pub const KEY_RECORDING_FAKE: &str = r###"printf 'invoked\n' >> "$FAKE_LOG"
printf '%s\n' "$@" > "$FAKE_ARGS"
cp "$2" "$FAKE_SETTINGS"
printf '%s\n%s\n' "$LOOM_CLAUDE_API_KEY" "${ANTHROPIC_API_KEY-unset}" > "$FAKE_KEY"
touch_marker "$@"
exit 0
"###;

/// The flags the capsule probe looks for.
const CONFINEMENT_HELP: &str = "--settings --setting-sources --strict-mcp-config";

/// What every fake runs first. It answers the capability probe and the login
/// probe, neither of which is a session, and defines `touch_marker`, which runs
/// the marker command quoted in the appended system prompt.
fn preamble(help: &str, aux: &Path) -> String {
    let mut script = format!(
        r###"#!/bin/sh
case "$1" in
  --help) printf '%s\n' '{help}'; exit 0 ;;
  auth) printf '{{"loggedIn":false}}\n'; exit 1 ;;
esac
touch_marker() {{
  marker_cmd=$(printf '%s\n' "$@" | sed -n 's/.*nothing after it: \(touch -- .*\)\. Do not run it earlier\..*/\1/p')
  [ -n "$marker_cmd" ] || {{ echo "fake claude: no marker command in argv" >&2; exit 3; }}
  eval "$marker_cmd"
}}
"###
    );
    for name in ["log", "args", "brief", "settings", "key"] {
        let variable = format!("FAKE_{}", name.to_uppercase());
        script.push_str(&format!("{variable}='{}'\n", aux.join(name).display()));
    }
    script
}

/// A fake `claude` plus the files it writes, all outside any fixture repo.
pub struct Sandbox {
    aux: TempDir,
}

impl Sandbox {
    /// Install `body` as `claude` in a private bin directory.
    pub fn new(body: &str) -> Self {
        Self::install(CONFINEMENT_HELP, body)
    }

    /// A `claude` that lacks the flags loom confines a session with.
    pub fn without_confinement_flags() -> Self {
        Self::install("--model", LOG_AND_EXIT)
    }

    /// The directory is under the build's scratch directory: loom refuses a
    /// session scratch root under `/tmp`, and `HOME` holds that root here.
    fn install(help: &str, body: &str) -> Self {
        let aux = tempfile::Builder::new()
            .prefix("knowledge-bootstrap")
            .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .expect("create sandbox dir");
        for dir in ["bin", "xdg", "home"] {
            fs::create_dir(aux.path().join(dir)).expect("create sandbox subdir");
        }
        loom::fs::permissions::install_loom_hooks_to(&aux.path().join("home/.claude/hooks/loom"))
            .expect("install hooks into the scratch home");
        close_loom_binary_to_group();
        let script = format!("{}{body}", preamble(help, aux.path()));
        super::helpers::test_support::write_executable(&aux.path().join("bin/claude"), &script);
        Sandbox { aux }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.aux.path().join(name)
    }

    fn isolate<'c>(&self, command: &'c mut Command) -> &'c mut Command {
        let path = format!(
            "{}:{}:/usr/bin:/bin",
            self.file("bin").display(),
            real_git_dir().display()
        );
        for (name, _) in std::env::vars_os() {
            let text = name.to_string_lossy();
            if text.starts_with("ANTHROPIC_") || text.starts_with("CLAUDE_CODE_") {
                command.env_remove(&name);
            }
        }
        command.env_remove("LOOM_CLAUDE_API_KEY");
        command
            .env("PATH", path)
            .env("HOME", self.file("home"))
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("XDG_RUNTIME_DIR")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("XDG_CONFIG_HOME", self.file("xdg"))
    }

    /// `loom knowledge bootstrap <args>` in `repo`, not yet run.
    pub fn command(&self, repo: &Path, args: &[&str]) -> Command {
        let mut command = loom_cmd();
        command.env("LOOM_BIN", loom_bin_path());
        self.isolate(&mut command);
        command
            .current_dir(repo)
            .args(["knowledge", "bootstrap"])
            .args(args);
        command
    }

    pub fn bootstrap(&self, repo: &Path, args: &[&str]) -> Output {
        self.run(repo, &mut self.command(repo, args))
    }

    /// Run `command`, built by [`Sandbox::command`], as `bootstrap` does.
    pub fn run(&self, repo: &Path, command: &mut Command) -> Output {
        if repo.join(".git").exists()
            && !repo.join(".loom/work/main-checkout-identity.json").exists()
        {
            super::helpers::write_main_checkout_identity(repo, &repo.join(".loom/work"));
        }
        command.output().expect("run loom knowledge bootstrap")
    }

    /// `init_test_repo()` plus `files`, each holding one small function,
    /// committed.
    pub fn fixture(&self, files: &[String]) -> TempDir {
        let repo = init_test_repo();
        for (index, file) in files.iter().enumerate() {
            let path = repo.path().join(file);
            fs::create_dir_all(path.parent().expect("file has a parent")).expect("mkdir");
            fs::write(
                path,
                format!("pub fn f{index}() -> usize {{\n    {index}\n}}\n"),
            )
            .expect("write fixture file");
        }
        git(repo.path(), &["add", "-A"]);
        git(repo.path(), &["commit", "-qm", "fixture"]);
        repo
    }

    /// How many times a fake logged an invocation.
    pub fn invocations(&self) -> usize {
        fs::read_to_string(self.file("log")).map_or(0, |log| log.lines().count())
    }

    pub fn log_exists(&self) -> bool {
        self.file("log").exists()
    }

    /// The argv a fake recorded, one line per `printf` line.
    pub fn recorded_args(&self) -> Vec<String> {
        let args = self.recorded("args");
        args.lines().map(str::to_string).collect()
    }

    /// Every brief the completing fake copied.
    pub fn briefs(&self) -> String {
        self.recorded("brief")
    }

    /// The file a fake wrote under `name`.
    pub fn recorded(&self, name: &str) -> String {
        fs::read_to_string(self.file(name))
            .unwrap_or_else(|error| panic!("the fake recorded no {name}: {error}"))
    }
}

/// Skip on a host without the sandbox tools a capsule needs, looked up where
/// the isolated `PATH` looks for them.
pub fn skip_without_capsule(test: &str) -> bool {
    let present = |tool: &str| {
        ["/usr/bin", "/bin"]
            .iter()
            .any(|dir| Path::new(dir).join(tool).exists())
    };
    loom::process::sandbox_probe::skip_unless(
        !cfg!(target_os = "linux") || (present("bwrap") && present("socat")),
        test,
        "bwrap or socat is missing, so no session capsule can be made",
    )
}

/// Drop group and world write from the built binary, which a umask of 002
/// leaves on it: loom refuses to confine a session with such a binary.
fn close_loom_binary_to_group() {
    let binary = loom_bin_path();
    let mode = fs::metadata(binary)
        .expect("stat the loom binary")
        .permissions()
        .mode();
    if mode & 0o022 != 0 {
        fs::set_permissions(binary, fs::Permissions::from_mode(mode & !0o022))
            .expect("drop group and world write from the loom binary");
    }
}

/// The directory of the first executable `git` on the test process's `PATH`.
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

/// `dir/<prefix>NN.rs` for each `NN` in `range`.
pub fn numbered(dir: &str, prefix: &str, range: std::ops::Range<usize>) -> Vec<String> {
    range.map(|n| format!("{dir}/{prefix}{n:02}.rs")).collect()
}

/// 46 files on top of `README.md`: clusters `.`, `src`, `src/core`, `src/util`.
pub fn core_util_files() -> Vec<String> {
    let mut files = vec!["src/lib.rs".to_string(), "src/util/a.rs".to_string()];
    files.extend(numbered("src/core", "c", 0..35));
    files.extend(numbered("src/util", "u", 1..10));
    files
}

/// stdout and stderr, asserting a zero exit.
pub fn success(output: &Output) -> String {
    let text = combined(output);
    assert!(output.status.success(), "bootstrap failed:\n{text}");
    text
}

pub fn combined(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// Whitespace-split rows of the report's cluster table (header excluded).
pub fn table_rows(stdout: &str) -> Vec<Vec<String>> {
    stdout
        .lines()
        .skip_while(|line| !line.starts_with("cluster "))
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .map(|line| line.split_whitespace().map(str::to_string).collect())
        .collect()
}

pub fn table_ids(stdout: &str) -> Vec<String> {
    table_rows(stdout)
        .into_iter()
        .map(|row| row[0].clone())
        .collect()
}

/// Cluster ids in the committed receipt, or `None` when there is none.
pub fn receipt_ids(repo: &Path) -> Option<Vec<String>> {
    let path = repo.join("doc/loom/knowledge/.bootstrap-receipt.json");
    let text = fs::read_to_string(path).ok()?;
    let receipt: serde_json::Value = serde_json::from_str(&text).expect("receipt is JSON");
    let clusters = receipt["clusters"].as_array().expect("clusters array");
    Some(
        clusters
            .iter()
            .map(|cluster| cluster["id"].as_str().expect("cluster id").to_string())
            .collect(),
    )
}

/// Briefs left in `.loom/work/bootstrap/`.
pub fn leftover_briefs(repo: &Path) -> usize {
    let Ok(entries) = fs::read_dir(repo.join(".loom/work/bootstrap")) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("brief-"))
        .count()
}

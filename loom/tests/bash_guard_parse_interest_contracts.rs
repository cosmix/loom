//! Contracts for stage bash-guard-parse-interest: `loom hook run <name>` refuses a command it
//! cannot parse only for a blocking guard whose needles the de-quoted, lowercased text names (or
//! whose raw text holds `$'`), the fail-open guards allow every unparsable command, and the lexer
//! parses `[[ =~ ]]` operands, larger `sh -c` splices and refuses extglob command names.

use serde_json::json;
use std::fs;
use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tempfile::TempDir;

const GIT_ADD_UNPARSED: &str = "[git-add-guard/unparsed]";
const DANGEROUS_ADD: &str = "[git-add-guard/dangerous-add]";

/// One hook run's exit code and streams.
struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Run {
    fn first_line(&self) -> &str {
        self.stderr
            .lines()
            .find(|line| !line.trim().is_empty())
            .map(str::trim_start)
            .unwrap_or("")
    }

    fn describe(&self) -> String {
        format!(
            "exit {}\nstdout: {}\nstderr: {}",
            self.code, self.stdout, self.stderr
        )
    }
}

/// Runs `loom hook run <name>` on one Bash payload for `command` from `cwd`, with every `LOOM_*`
/// and `GIT_*` variable removed, then `env` applied.
fn run_guard(name: &str, command: &str, cwd: &Path, env: &[(&str, String)]) -> Run {
    let payload = json!({
        "tool_name": "Bash",
        "tool_input": {"command": command},
        "cwd": cwd,
    });
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_loom"));
    cmd.args(["hook", "run", name]);
    for (key, _) in std::env::vars_os() {
        let text = key.to_string_lossy();
        if text.starts_with("LOOM_") || text.starts_with("GIT_") {
            cmd.env_remove(&key);
        }
    }
    cmd.current_dir(cwd).env("PWD", cwd);
    for (key, value) in env {
        cmd.env(key, value);
    }
    let mut input = tempfile::tempfile().expect("create hook input");
    input
        .write_all(payload.to_string().as_bytes())
        .expect("write hook input");
    input.rewind().expect("rewind hook input");
    cmd.stdin(Stdio::from(input))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = loom::process::run_bounded_output(&mut cmd, Duration::from_secs(60), "hook")
        .unwrap_or_else(|error| panic!("run {cmd:?}: {error:#}"));
    Run {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Runs `loom hook run <name>` from a fresh empty directory with no `LOOM_*` variable.
fn run_empty(name: &str, command: &str) -> Run {
    let dir = tempfile::tempdir().expect("temp dir");
    let cwd = fs::canonicalize(dir.path()).expect("physical temp dir");
    let env = [("GIT_CEILING_DIRECTORIES", text(&cwd))];
    run_guard(name, command, &cwd, &env)
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[track_caller]
fn assert_blocks(run: &Run, tag: &str, what: &str) {
    assert_eq!(run.code, 2, "{what} must block: {}", run.describe());
    assert!(
        run.first_line().starts_with(tag),
        "{what}: first stderr line must start with {tag}: {}",
        run.describe()
    );
}

#[track_caller]
fn assert_allows(run: &Run, what: &str) {
    assert_eq!(run.code, 0, "{what} must allow: {}", run.describe());
    assert_eq!(run.stderr, "", "{what}: stderr must be empty");
}

/// Whether a temporary base would change what a hook decides: a `/.worktrees/` component makes
/// every path look like a stage worktree, and `/.loom/` marks a control input.
fn confuses_hooks(path: &Path) -> bool {
    let text = path.to_string_lossy();
    text.contains("/.worktrees/") || text.contains("/.loom/")
}

/// A main checkout `root/repo` holding `src/main.rs`, its stage worktree `.worktrees/<stage>`, a
/// home and a tmpdir.
struct Fixture {
    _temp: TempDir,
    root: PathBuf,
    repo: PathBuf,
    wt: PathBuf,
}

impl Fixture {
    fn new(stage: &str) -> Self {
        let base = [
            std::env::temp_dir(),
            PathBuf::from(env!("CARGO_TARGET_TMPDIR")),
        ]
        .into_iter()
        .find(|base| !confuses_hooks(base))
        .unwrap_or_else(|| panic!("no temporary root the hooks treat as an ordinary path"));
        fs::create_dir_all(&base).expect("create temporary base");
        let temp = tempfile::Builder::new()
            .prefix("parse-interest-")
            .tempdir_in(&base)
            .expect("create temporary root");
        let root = fs::canonicalize(temp.path()).expect("physical root");
        let repo = root.join("repo");
        let wt = repo.join(".worktrees").join(stage);
        fs::create_dir_all(repo.join("src")).expect("create src");
        fs::write(repo.join("src/main.rs"), "fn main() {}\n").expect("write main.rs");
        for dir in [
            &wt,
            &repo.join(".loom/work"),
            &root.join("home"),
            &root.join("tmpdir"),
        ] {
            fs::create_dir_all(dir).expect("create fixture dir");
        }
        Fixture {
            _temp: temp,
            root,
            repo,
            wt,
        }
    }

    /// Runs `name` from the worktree with HOME, TMPDIR and the git ceiling inside the fixture.
    fn run(&self, name: &str, command: &str, extra: &[(&str, String)]) -> Run {
        let mut env = vec![
            ("HOME", text(&self.root.join("home"))),
            ("TMPDIR", text(&self.root.join("tmpdir"))),
            ("GIT_CEILING_DIRECTORIES", text(&self.root)),
        ];
        env.extend(extra.iter().cloned());
        run_guard(name, command, &self.wt, &env)
    }

    /// The stage environment `loom-control-complete` needs to reach its parse.
    fn stage_env(&self, stage: &str) -> Vec<(&'static str, String)> {
        vec![
            ("LOOM_STAGE_ID", stage.to_string()),
            ("LOOM_SESSION_ID", "session-123".to_string()),
            ("LOOM_WORKTREE_PATH", text(&self.wt)),
            ("LOOM_WORK_DIR", text(&self.repo.join(".loom/work"))),
            ("LOOM_BIN", env!("CARGO_BIN_EXE_loom").to_string()),
        ]
    }
}

/// `sh -c '<script>'`, the script single-quoted.
fn sh_c(script: &str) -> String {
    format!("sh -c '{}'", script.replace('\'', r"'\''"))
}

/// `levels` nested `sh -c` wrappers around `inner`.
fn nested(levels: usize, inner: &str) -> String {
    (0..levels).fold(inner.to_string(), |script, _| sh_c(&script))
}

/// A script of exactly `len` bytes: `filler` repeated, padded with spaces, then `tail`.
fn script_of(len: usize, filler: &str, tail: &str) -> String {
    let room = len - tail.len();
    let mut script = filler.repeat(room / filler.len());
    script.push_str(&" ".repeat(room - script.len()));
    script.push_str(tail);
    assert_eq!(script.len(), len, "script length");
    script
}

#[test]
fn unparsed_blocks_only_when_a_guard_needle_is_named() {
    let silent = ["echo \"oops", "printf %s \"oops"];
    for command in silent {
        assert_allows(&run_empty("git-add-guard", command), command);
    }
    let named = [
        "git add -A \"oops",
        "g\\it a\"d\"d -A \"oops",
        "$'\\x67it' add -A \"oops",
    ];
    for command in named {
        let run = run_empty("git-add-guard", command);
        assert_blocks(&run, GIT_ADD_UNPARSED, command);
    }

    let commit = "c=commit; $G $c -m x \"oops";
    let run = run_empty("commit-filter", commit);
    assert_blocks(&run, "[commit-filter/unparsed]", commit);
    assert_allows(
        &run_empty("commit-filter", "echo \"oops"),
        "commit-filter echo",
    );

    let fx = Fixture::new("build-api");
    let env = fx.stage_env("build-api");
    let complete = "x stage complete build-api \"oops";
    let run = fx.run("loom-control-complete", complete, &env);
    assert_blocks(&run, "[loom-control-complete/unparsed]", complete);
    let list = "x stage list build-api \"oops";
    assert_allows(&fx.run("loom-control-complete", list, &env), list);
}

#[test]
fn fail_open_guards_allow_unparsable_commands() {
    let fx = Fixture::new("stage-a");
    let read = format!("cat {}/src/main.rs", fx.repo.display());
    let run = fx.run("worktree-isolation", &read, &[]);
    assert_blocks(&run, "[worktree-isolation/main-checkout]", &read);

    let unparsable_read = format!("{read} \"oops");
    let run = fx.run("worktree-isolation", &unparsable_read, &[]);
    assert_allows(&run, &unparsable_read);

    let add = "git add -A \"oops";
    assert_allows(&fx.run("worktree-isolation", add, &[]), add);
    let run = fx.run("git-add-guard", add, &[]);
    assert_blocks(&run, GIT_ADD_UNPARSED, add);

    let grep = "grep -rn \"oops";
    assert_allows(&run_empty("prefer-modern-tools", grep), grep);
    let pwd = "pwd 'oops";
    assert_allows(&run_empty("poll-guard", pwd), pwd);
}

#[test]
fn lexer_reads_conditionals_and_raised_splice_limits() {
    let seen = [
        r"[[ x =~ (a #) ]] && git add -A".to_string(),
        r"[[ x =~ a\|#b ]] && git add -A".to_string(),
        r"[[ $x =~ a#b ]] && git add -A".to_string(),
        sh_c(&script_of(100_000, "echo hi;", "git add -A")),
        nested(4, "git add -A"),
    ];
    for command in seen {
        let run = run_empty("git-add-guard", &command);
        assert_blocks(&run, DANGEROUS_ADD, &command[..command.len().min(80)]);
    }
    let silent = [
        "[[ ( -n x ) ]] # git add -A",
        "[[ x ]] # git add -A",
        "[[ x =~ a ]] && echo #(git add -A)",
        "[[ x =~ (a #) ]] && echo hi",
        "@(ls) -l",
    ];
    for command in silent {
        assert_allows(&run_empty("git-add-guard", command), command);
    }

    let filler = format!("echo {};", "h".repeat(64));
    for tail in ["git add -A", "echo hi"] {
        let long = sh_c(&script_of(140_000, &filler, tail));
        let deep = nested(5, tail);
        for (what, command) in [("140000-byte splice", long), ("five levels", deep)] {
            let run = run_empty("git-add-guard", &command);
            if tail == "echo hi" {
                assert_allows(&run, &format!("{what} ending in {tail}"));
            } else {
                assert_blocks(&run, GIT_ADD_UNPARSED, &format!("{what} ending in {tail}"));
            }
        }
    }

    let run = run_empty("git-add-guard", "@(git) add -A");
    assert_blocks(&run, GIT_ADD_UNPARSED, "@(git) add -A");
    assert!(run.first_line().contains("extglob"), "{}", run.describe());
}

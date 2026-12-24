//! Contracts for the no-progress bound on `loom pressure` and `loom knowledge bootstrap`
//! Claude foreground sessions, the Codex runner, and the `pressure.step_timeout_secs` key.
//!
//! Every loom run here uses a fake `claude` on a PATH limited to a private directory, the
//! real git's directory, `/usr/bin` and `/bin`, an empty `CODEX_HOME` (so Codex never runs)
//! and a scratch `LOOM_HOME` with the update check off.

#[path = "test_support/mod.rs"]
mod test_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use nix::sys::signal::{kill, killpg, Signal};
use nix::unistd::Pid;
use tempfile::TempDir;

use loom::process::sandbox_probe::skip_without_plan_locks;
use test_support::git_repo::{isolate, TestRepo};

/// A plan `loom pressure` accepts and records into: one standard stage, an
/// integration-verify and a knowledge-distill stage, ending with the END marker line.
const MINIMAL_PLAN: &str = r#"# PLAN: Stall fixture

One standard stage, an integration-verify stage and a knowledge distillation.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  sandbox:
    enabled: true
  stages:
    - id: add-greeting
      name: "Add a greeting"
      stage_type: standard
      working_dir: "."
      dependencies: []
      description: "Greet a user by name."
      contracts:
        - id: greets-by-name
          file: "loom/tests/greeting.rs"
          test: "greets_by_name"
          runner: cargo-test
          scenario: "a greeting is built for the user named Ada"
          rejects: "a greeting that ignores the name and always says hello world"
      acceptance:
        - "cargo test --manifest-path loom/Cargo.toml --test greeting"

    - id: integration-verify
      name: "Integration verification"
      stage_type: integration-verify
      working_dir: "."
      dependencies: ["add-greeting"]
      description: "Verify the merged tree."
      acceptance:
        - "cargo test --manifest-path loom/Cargo.toml --all-targets"

    - id: knowledge-distill
      name: "Knowledge distillation"
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: "Curate the stage memories into knowledge."
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
```

<!-- END loom METADATA -->
"#;

/// How long a stalled run may take before the test gives up on it.
const RUN_DEADLINE: Duration = Duration::from_secs(30);
/// How long a stopped process may linger before it counts as still running.
const GONE_WITHIN: Duration = Duration::from_secs(5);
const STALL_WORDS: &str = "made no progress for";

/// Records its pid, then sits silent: no transcript, no marker, no exit.
const SILENT_CLAUDE: &str = "#!/bin/sh\necho $$ > \"$FAKE_PID\"\nexec sleep 60\n";

/// Records its pid, appends to `$FAKE_TRANSCRIPT` every 300 ms for 6 s, then runs the
/// completion-marker command quoted in its `--append-system-prompt` argument and waits.
const GROWING_CLAUDE: &str = r#"#!/bin/sh
echo $$ > "$FAKE_PID"
marker_cmd=
prev=
for arg in "$@"; do
  if [ "$prev" = "--append-system-prompt" ]; then
    marker_cmd=$(printf '%s\n' "$arg" | sed -n 's/.*nothing after it: \(touch -- .*\)\. Do not run it earlier\..*/\1/p')
  fi
  prev=$arg
done
if [ -z "$marker_cmd" ]; then
  echo "fake claude: no marker command in argv" >&2
  exit 3
fi
i=0
while [ $i -lt 20 ]; do
  printf '{"n":%d}\n' "$i" >> "$FAKE_TRANSCRIPT"
  sleep 0.3
  i=$((i + 1))
done
eval "$marker_cmd"
exec sleep 60
"#;

/// Scratch directories outside the repository: the fake's bin, a HOME holding this build's
/// hooks, an empty CODEX_HOME, a LOOM_HOME with the update check off, and the run's output
/// files. They live under the build's scratch directory because loom refuses a session
/// scratch root under `/tmp`.
struct Host {
    aux: TempDir,
}

impl Host {
    fn new(claude_script: &str) -> Host {
        let aux = tempfile::Builder::new()
            .prefix("foreground-timeout")
            .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .expect("create aux dir");
        for dir in ["bin", "home", "codex-home", "loom-home", "out"] {
            fs::create_dir_all(aux.path().join(dir)).expect("create aux subdir");
        }
        fs::write(
            aux.path().join("loom-home/config.toml"),
            "[update]\ncheck = false\n",
        )
        .expect("write scratch user config");
        loom::fs::permissions::install_loom_hooks_to(&aux.path().join("home/.claude/hooks/loom"))
            .expect("install hooks into the scratch home");
        close_loom_binary_to_group();
        let host = Host { aux };
        let script = host.fake_claude(claude_script);
        test_support::write_executable(&host.path("bin/claude"), &script);
        host
    }

    /// `body` behind an answer to the capability probe, which names the flags loom confines
    /// a session with. The pid path is part of the script: a confined launch clears the
    /// environment.
    fn fake_claude(&self, body: &str) -> String {
        let preamble = format!(
            "#!/bin/sh\n\
             if [ \"$1\" = \"--help\" ]; then\n  \
             echo '--settings --setting-sources --strict-mcp-config'\n  exit 0\nfi\n\
             FAKE_PID='{}'\n",
            self.pid_file().display()
        );
        body.replacen("#!/bin/sh\n", &preamble, 1)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.aux.path().join(name)
    }

    fn home(&self) -> PathBuf {
        self.path("home")
    }

    fn pid_file(&self) -> PathBuf {
        self.path("out/claude.pid")
    }

    /// The loom binary in `root` with `args`, isolated as the module doc describes.
    fn loom(&self, root: &Path, args: &[&str]) -> Command {
        let mut command = test_support::loom_command();
        isolate(&mut command);
        for (name, _) in std::env::vars_os() {
            let text = name.to_string_lossy();
            if text.starts_with("ANTHROPIC_") || text.starts_with("CLAUDE_CODE_") {
                command.env_remove(&name);
            }
        }
        let path = format!(
            "{}:{}:/usr/bin:/bin",
            self.path("bin").display(),
            real_git_dir().display()
        );
        command
            .args(args)
            .current_dir(root)
            .env("PATH", path)
            .env("HOME", self.home())
            .env("CODEX_HOME", self.path("codex-home"))
            .env("LOOM_HOME", self.path("loom-home"))
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("XDG_RUNTIME_DIR")
            .stdin(Stdio::null());
        command
    }
}

/// A finished (or abandoned) loom run.
struct Finished {
    status: Option<ExitStatus>,
    elapsed: Duration,
    stdout: String,
    stderr: String,
}

impl Finished {
    fn report(&self) -> String {
        format!(
            "status {:?} after {:?}\n--- stdout\n{}\n--- stderr\n{}",
            self.status, self.elapsed, self.stdout, self.stderr
        )
    }
}

/// Run `command` with its output in files under `out`; kill it at `deadline`.
fn run_bounded(mut command: Command, out: &Path, deadline: Duration) -> Finished {
    let stdout = out.join("stdout.txt");
    let stderr = out.join("stderr.txt");
    command
        .stdout(fs::File::create(&stdout).expect("create stdout file"))
        .stderr(fs::File::create(&stderr).expect("create stderr file"));
    let start = Instant::now();
    let mut child = command.spawn().expect("spawn loom");
    let status = loop {
        if let Some(status) = child.try_wait().expect("poll loom") {
            break Some(status);
        }
        if start.elapsed() >= deadline {
            loom::process::sandbox_probe::reap::kill_and_reap(&mut child);
            break None;
        }
        thread::sleep(Duration::from_millis(100));
    };
    Finished {
        status,
        elapsed: start.elapsed(),
        stdout: fs::read_to_string(&stdout).unwrap_or_default(),
        stderr: fs::read_to_string(&stderr).unwrap_or_default(),
    }
}

/// Drop group and world write from the built binary, which a umask of 002 leaves on it: loom
/// refuses to confine a session with such a binary.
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

/// Skip on a host without the sandbox tools a session capsule needs.
fn skip_without_capsule(test_name: &str) -> bool {
    let present = |tool: &str| {
        ["/usr/bin", "/bin"]
            .iter()
            .any(|dir| Path::new(dir).join(tool).exists())
    };
    loom::process::sandbox_probe::skip_unless(
        !cfg!(target_os = "linux") || (present("bwrap") && present("socat")),
        test_name,
        "bwrap or socat is missing, so no session capsule can be made",
    )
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

fn alive(pid: i32) -> bool {
    kill(Pid::from_raw(pid), None).is_ok()
}

/// Whether `pid` disappears within `within`.
fn gone_within(pid: i32, within: Duration) -> bool {
    let start = Instant::now();
    while alive(pid) {
        if start.elapsed() >= within {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    true
}

/// Kills the process whose pid a fake recorded, so a failing test leaks no sleeper.
struct Reaper(PathBuf);

impl Reaper {
    fn pid(&self) -> Option<i32> {
        fs::read_to_string(&self.0).ok()?.trim().parse().ok()
    }
}

impl Drop for Reaper {
    fn drop(&mut self) {
        if let Some(pid) = self.pid().filter(|&pid| pid > 1 && alive(pid)) {
            let _ = kill(Pid::from_raw(pid), Signal::SIGKILL);
        }
    }
}

fn write_project_config(root: &Path, body: &str) {
    let work = root.join(".loom/work");
    fs::create_dir_all(&work).expect("create .loom/work");
    fs::write(work.join("config.toml"), body).expect("write project config");
}

/// Claude Code's project slug: the absolute path with every `/` and `.` replaced by `-`.
fn slug(path: &Path) -> String {
    path.to_string_lossy().replace(['/', '.'], "-")
}

/// The scratch repository for `loom pressure`, with its project config and plan.
fn pressure_repo(timeout_secs: u32) -> (TempDir, PathBuf, PathBuf) {
    let temp = TempDir::new().expect("create scratch repository");
    let root = temp.path().canonicalize().expect("canonical scratch root");
    TestRepo::builder().no_seed().init_in(&root);
    let plan = root.join("doc/plans/PLAN-x.md");
    fs::create_dir_all(plan.parent().expect("plan has a parent")).expect("create doc/plans");
    fs::write(&plan, MINIMAL_PLAN).expect("write plan");
    write_project_config(
        &root,
        &format!("[pressure]\nstep_timeout_secs = {timeout_secs}\n"),
    );
    (temp, root, plan)
}

/// Assert the recorded fake is gone, naming the run on failure.
fn assert_fake_gone(reaper: &Reaper, run: &Finished) {
    let pid = reaper
        .pid()
        .unwrap_or_else(|| panic!("the fake claude never started\n{}", run.report()));
    assert!(
        gone_within(pid, GONE_WITHIN),
        "the claude process {pid} is still running after loom returned\n{}",
        run.report()
    );
}

#[test]
fn a_silent_claude_step_is_stopped_and_not_recorded() {
    let host = Host::new(SILENT_CLAUDE);
    let reaper = Reaper(host.pid_file());
    let (_temp, root, plan) = pressure_repo(2);

    let command = host.loom(&root, &["pressure", "doc/plans/PLAN-x.md"]);
    let run = run_bounded(command, &host.path("out"), RUN_DEADLINE);

    let status = run
        .status
        .unwrap_or_else(|| panic!("loom pressure still waiting after 30 s\n{}", run.report()));
    assert!(
        !status.success(),
        "a stalled run exited 0\n{}",
        run.report()
    );
    assert!(
        run.stderr.contains(STALL_WORDS),
        "stderr does not say the step {STALL_WORDS}\n{}",
        run.report()
    );
    let text = fs::read_to_string(&plan).expect("read plan");
    assert!(
        !text.contains("## Pressure tests"),
        "a stalled run recorded the plan as pressure-tested:\n{text}"
    );
    assert_fake_gone(&reaper, &run);
}

#[test]
fn a_claude_step_with_transcript_growth_outlives_the_bound() {
    if skip_without_plan_locks("a_claude_step_with_transcript_growth_outlives_the_bound") {
        return;
    }
    let host = Host::new(GROWING_CLAUDE);
    let _reaper = Reaper(host.pid_file());
    let (_temp, root, plan) = pressure_repo(2);
    let project_dir = host.home().join(".claude/projects").join(slug(&root));
    fs::create_dir_all(&project_dir).expect("create transcript dir");

    let mut command = host.loom(&root, &["pressure", "doc/plans/PLAN-x.md"]);
    command.env("FAKE_TRANSCRIPT", project_dir.join("session.jsonl"));
    let run = run_bounded(command, &host.path("out"), RUN_DEADLINE);

    assert!(
        run.status.is_some_and(|status| status.success()),
        "a session whose transcript kept growing did not finish cleanly\n{}",
        run.report()
    );
    let text = fs::read_to_string(&plan).expect("read plan");
    let section = text
        .rfind("\n## Pressure tests\n")
        .unwrap_or_else(|| panic!("no ## Pressure tests record:\n{text}\n{}", run.report()));
    let last = text.trim_end().lines().last().unwrap_or_default();
    assert!(
        last.starts_with("- ") && text.trim_end().len() > section + 20,
        "the plan does not end with a pressure record:\n{text}"
    );
}

/// A repository with one commit holding a small source file, ready for bootstrap.
fn bootstrap_repo() -> TestRepo {
    let repo = TestRepo::builder()
        .seed(
            "src/lib.rs",
            "pub fn answer() -> u32 {\n    42\n}\n",
            "fixture",
        )
        .create();
    write_project_config(repo.path(), "[pressure]\nstep_timeout_secs = 2\n");
    test_support::write_main_checkout_identity(repo.path(), &repo.path().join(".loom/work"));
    repo
}

/// Every file under `dir` (recursively, `.git` excluded) whose name satisfies `wanted`.
fn files_named(dir: &Path, wanted: &dyn Fn(&str) -> bool) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            if name != ".git" {
                found.extend(files_named(&path, wanted));
            }
        } else if wanted(&name) {
            found.push(path);
        }
    }
    found
}

#[test]
fn a_silent_bootstrap_session_is_stopped_without_a_receipt() {
    if skip_without_capsule("a_silent_bootstrap_session_is_stopped_without_a_receipt") {
        return;
    }
    let host = Host::new(SILENT_CLAUDE);
    let reaper = Reaper(host.pid_file());
    let repo = bootstrap_repo();

    let command = host.loom(repo.path(), &["knowledge", "bootstrap"]);
    let run = run_bounded(command, &host.path("out"), RUN_DEADLINE);

    let status = run.status.unwrap_or_else(|| {
        panic!(
            "loom knowledge bootstrap still waiting after 30 s\n{}",
            run.report()
        )
    });
    assert!(
        !status.success(),
        "a stalled bootstrap exited 0\n{}",
        run.report()
    );
    assert!(
        run.stderr.contains(STALL_WORDS),
        "stderr does not say the session {STALL_WORDS}\n{}",
        run.report()
    );
    let receipts = files_named(repo.path(), &|name| name == ".bootstrap-receipt.json");
    assert!(
        receipts.is_empty(),
        "a stalled bootstrap wrote {receipts:?}"
    );
    let scratch = repo.path().join(".loom/work/bootstrap");
    let left = files_named(&scratch, &|name| {
        (name.starts_with("brief-") && name.ends_with(".md"))
            || (name.starts_with("claude-") && name.ends_with(".done"))
    });
    assert!(left.is_empty(), "bootstrap left {left:?} behind");
    assert_fake_gone(&reaper, &run);
}

/// A stand-in for `codex` that logs one attempt, prints the unavailable-model error for its
/// `-m` model, then waits silently on a sleeping child whose pid it records.
fn silent_codex_script(attempts: &Path, child_pid: &Path) -> String {
    format!(
        "#!/bin/sh\nmodel=\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"-m\" ]; then model=$2; fi\n  \
         shift\ndone\necho attempt >> '{}'\n\
         echo \"ERROR: unexpected status 404 Not Found: The model $model does not exist or you do not have access to it.\"\n\
         sleep 60 &\necho $! > '{}'\nwait\n",
        attempts.display(),
        child_pid.display()
    )
}

#[test]
fn a_silent_codex_attempt_is_killed_not_retried() {
    test_support::isolated_loom_home();
    let temp = TempDir::new().expect("create repo root");
    let root = temp.path().canonicalize().expect("canonical repo root");
    write_project_config(&root, "[pressure]\nstep_timeout_secs = 1\n");
    assert_eq!(
        loom::pressure::models::step_timeout_for(&root),
        Duration::from_secs(1),
        "the fixture's project config is not the bound in force"
    );
    let (attempts, child_pid) = (root.join("attempts.txt"), root.join("child.pid"));
    let codex = root.join("codex");
    test_support::write_executable(&codex, &silent_codex_script(&attempts, &child_pid));
    let reaper = Reaper(child_pid.clone());

    let run = loom::pressure::codex_run::spawn_codex_with_fallback(
        &codex,
        &root,
        "$pressure doc/plans/PLAN-x.md",
        &root.join("codex.log"),
        vec!["first".to_string(), "second".to_string()],
        "medium",
    )
    .expect("spawn the first attempt");
    let leader = run.current_pid() as i32;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(run.join());
    });
    let Ok(result) = rx.recv_timeout(RUN_DEADLINE) else {
        let _ = killpg(Pid::from_raw(leader), Signal::SIGKILL);
        panic!("join() still waiting on a silent codex attempt after 30 s");
    };

    let error = format!("{:#}", result.err().expect("join returned Ok for a stall"));
    assert!(error.contains(STALL_WORDS), "join error: {error}");
    let tried = fs::read_to_string(&attempts).unwrap_or_default();
    assert_eq!(tried.lines().count(), 1, "attempts: {tried:?}");
    let child = reaper.pid().expect("the codex stand-in recorded its child");
    assert!(
        gone_within(child, GONE_WITHIN),
        "codex's child {child} survived"
    );
}

#[test]
fn step_timeout_key_defaults_to_1800_and_refuses_zero() {
    assert_eq!(loom::claude::DEFAULT_PRESSURE_STEP_TIMEOUT_SECS, 1800);
    let host = Host::new(SILENT_CLAUDE);
    // A fresh repository without `.loom/work`: no project tier can shadow the key.
    let repo = TestRepo::builder().no_seed().create();
    let cwd = repo.path().to_path_buf();
    let config = |args: &[&str]| {
        let mut command = host.loom(&cwd, &["config", "-k", "pressure.step_timeout_secs"]);
        command.args(args).env_remove("LOOM_HOME");
        command.output().expect("run loom config")
    };
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    let user_file = host.home().join(".loom/config.toml");

    let default = config(&[]);
    assert!(default.status.success(), "{}", text(&default.stderr));
    assert_eq!(text(&default.stdout), "1800");

    let before = fs::read(&user_file).ok();
    let zero = config(&["0"]);
    assert!(
        !zero.status.success(),
        "zero accepted: {}",
        text(&zero.stdout)
    );
    assert_eq!(
        fs::read(&user_file).ok(),
        before,
        "a refused zero changed the config"
    );

    let set = config(&["45"]);
    assert!(set.status.success(), "{}", text(&set.stderr));
    let read = config(&[]);
    assert!(read.status.success(), "{}", text(&read.stderr));
    assert_eq!(text(&read.stdout), "45");
}

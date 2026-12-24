//! `launch`: the sandbox files and `launch.sh` it writes, the claude command line that script
//! runs (through a fake `claude`), and real tmux launches that skip where tmux cannot run.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use serde_json::Value;
use serial_test::serial;
use tempfile::TempDir;

use super::*;
use crate::orchestrator::terminal::tmux::socket::tests::{TmuxServerGuard, TmuxTmpDirGuard};
use crate::orchestrator::terminal::tmux::socket_path_for;
use crate::plan_session::bridge::LaunchGuidance;
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::tmux_io::tests::{real_tmux, wait_until};
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};
use crate::process::sandbox_probe::skip_without_process_substitution;
use crate::process::{verify_process_identity, IdentityStatus};

/// Text that must never reach `launch.sh` or claude's argv (px-security-04).
const OPENING: &str = "OPENING-c41d quoting a document";

/// A fake `claude` that records its argv (NUL-separated), cwd and environment in `OUT`.
const RECORDING_CLAUDE: &str = "printf '%s\\0' \"$@\" > 'OUT/argv'
{
  printf 'cwd=%s\\n' \"$(pwd -P)\"
  printf 'session=%s\\n' \"${LOOM_PLAN_SESSION-}\"
  printf 'state=%s\\n' \"${LOOM_PLAN_STATE-}\"
  printf 'extra=%s\\n' \"${LOOM_PLAN_TEST_EXTRA-}\"
  printf 'home=%s\\n' \"${HOME-}\"
  printf 'stage=%s%s%s\\n' \"${LOOM_STAGE_ID+id}\" \"${LOOM_SESSION_ID+session}\" \"${LOOM_WORK_DIR+work}\"
} > 'OUT/env'
";

struct Fixture {
    _temp: TempDir,
    base: PathBuf,
    spec: LaunchSpec,
}

/// A project, a runtime directory, a session directory and a fake `claude` running `body`.
fn fixture(display_name: &str, body: &str) -> Fixture {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().canonicalize().unwrap();
    let root = base.join("project");
    fs::create_dir_all(root.join("doc/plans")).unwrap();
    fs::write(root.join("README.md"), "# Fixture\n").unwrap();
    let home = base.join("home");
    fs::create_dir(&home).unwrap();
    let runtime = runtime_paths_under(&base.join("loomhome"), &root).unwrap();
    create_runtime_dir(&runtime).unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    let dir = SessionDir::new(runtime.sessions.join(&id));
    fs::create_dir_all(dir.answers()).unwrap();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let claude = write_claude(&base, body);
    let guidance = fixture_guidance(&dir, display_name);
    let hex: String = id.chars().filter(|c| *c != '-').take(12).collect();
    let spec = LaunchSpec {
        socket: format!("loom-plan-{hex}"),
        id,
        kind: SessionKind::Authoring,
        dir,
        tmux_session: "plan-authoring".to_owned(),
        guidance,
        extra_env: vec![
            ("LOOM_PLAN_TEST_EXTRA".to_owned(), "extra value".to_owned()),
            ("HOME".to_owned(), "/extra/home".to_owned()),
        ],
        opening_argv: None,
        project_root: root,
        runtime,
        loom_bin: PathBuf::from("/opt/loom"),
        claude_bin: claude,
        home,
    };
    Fixture {
        _temp: temp,
        base,
        spec,
    }
}

fn fixture_guidance(dir: &SessionDir, display_name: &str) -> LaunchGuidance {
    LaunchGuidance {
        brief_path: dir.brief(),
        plugin_dir: dir.plugin(),
        opening_message: OPENING.to_owned(),
        model: "opus".to_owned(),
        effort: "medium".to_owned(),
        display_name: display_name.to_owned(),
        opening_on_argv: false,
    }
}

/// `base/claude`: a shell script running `body` with `OUT` replaced by `base`.
fn write_claude(base: &std::path::Path, body: &str) -> PathBuf {
    let claude = base.join("claude");
    let script = format!("#!/bin/sh\n{}", body.replace("OUT", base.to_str().unwrap()));
    fs::write(&claude, script).unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    claude
}

/// The exact argv the launch line must give claude: every flag once, no positional prompt,
/// no `--resume` or `--continue`.
fn expected_argv(spec: &LaunchSpec) -> Vec<String> {
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let words = [
        "--session-id".to_owned(),
        spec.id.clone(),
        "--name".to_owned(),
        spec.guidance.display_name.clone(),
        "--settings".to_owned(),
        path(&spec.dir.settings()),
        "--setting-sources".to_owned(),
        "user,project".to_owned(),
        "--model".to_owned(),
        "opus".to_owned(),
        "--effort".to_owned(),
        "medium".to_owned(),
        "--permission-mode".to_owned(),
        "auto".to_owned(),
        "--plugin-dir".to_owned(),
        path(&spec.dir.plugin()),
        "--strict-mcp-config".to_owned(),
        "--append-system-prompt-file".to_owned(),
        path(&spec.dir.brief()),
    ];
    Vec::from(words)
}

#[test]
fn launch_script_starts_an_escaped_owner_watch_before_claude_for_every_kind() {
    let mut f = fixture("loom plan: watch", RECORDING_CLAUDE);
    f.spec.loom_bin = f.base.join("loom '$\nspace");
    f.spec.dir = SessionDir::new(f.base.join("session '$\nspace"));
    let watch = format!(
        "\n{} plan hook OwnerWatch --session-dir {} </dev/null >/dev/null 2>&1 &\nexec env -i ",
        shell_escape::escape(f.spec.loom_bin.to_string_lossy()),
        shell_escape::escape(f.spec.dir.path().to_string_lossy())
    );
    let pressure = SessionKind::Pressure {
        plan: "doc/plans/PLAN-x.md".into(),
    };
    for (kind, mode) in [
        (SessionKind::Authoring, "auto"),
        (pressure, "auto"),
        (SessionKind::Summary, "default"),
    ] {
        f.spec.kind = kind;
        let script = script::launch_script(&f.spec, &f.spec.dir.settings(), &[]);
        assert!(script.contains(&watch), "{script}");
        assert_eq!(script.matches("plan hook OwnerWatch").count(), 1);
        assert!(script.contains(&format!("--permission-mode {mode} ")));
    }
}

/// Run `launch.sh` with `bash` from `/` under a stage identity it must drop; returns claude's
/// argv and the recorded environment.
fn run_script(f: &Fixture, script: &std::path::Path) -> (Vec<String>, String) {
    let status = Command::new("bash")
        .arg(script)
        .current_dir("/")
        .env("LOOM_STAGE_ID", "bridge-runtime")
        .env("LOOM_SESSION_ID", "session-parent")
        .env("LOOM_WORK_DIR", "/nonexistent/work")
        .status()
        .unwrap();
    assert!(status.success(), "launch.sh failed: {status}");
    let raw = fs::read(f.base.join("argv")).unwrap();
    let raw = raw.strip_suffix(&[0]).unwrap_or(&raw);
    let argv = raw.split(|b| *b == 0);
    let argv = argv
        .map(|a| String::from_utf8(a.to_vec()).unwrap())
        .collect();
    (argv, fs::read_to_string(f.base.join("env")).unwrap())
}

#[test]
fn launch_sh_runs_claude_with_the_planning_flags_from_the_project_root() {
    if skip_without_process_substitution(
        "launch_sh_runs_claude_with_the_planning_flags_from_the_project_root",
    ) {
        return;
    }
    let names = [
        "loom plan: it's \"quoted\"",
        "$(touch pwned) `touch pwned` $HOME ${PATH}",
        "first line\nsecond line",
        "-leading dash; touch pwned",
    ];
    for name in names {
        let f = fixture(name, RECORDING_CLAUDE);
        let script = prepare(&f.spec, true).unwrap();
        let syntax = Command::new("bash")
            .arg("-n")
            .arg(&script)
            .status()
            .unwrap();
        assert!(syntax.success(), "bash -n refused launch.sh for {name:?}");
        let (argv, env) = run_script(&f, &script);
        assert_eq!(argv, expected_argv(&f.spec), "name {name:?}");
        for dir in [&f.base, &f.spec.project_root] {
            assert!(!dir.join("pwned").exists(), "{name:?} ran a substitution");
        }
        let expected = format!(
            "cwd={}\nsession={}\nstate={}\nextra=extra value\nhome={}\nstage=\n",
            f.spec.project_root.display(),
            f.spec.id,
            f.spec.runtime.dir.display(),
            f.spec.home.display()
        );
        assert_eq!(
            env, expected,
            "planning variables, HOME or a stage identity"
        );
        let text = fs::read_to_string(&script).unwrap();
        assert!(
            !text.contains("OPENING-c41d"),
            "the opening is in launch.sh"
        );
        assert!(!argv.iter().any(|a| a.contains("OPENING-c41d")), "on argv");
    }
}

#[test]
fn the_sign_in_variables_reach_claude_and_not_the_owner_watch() {
    let test = "the_sign_in_variables_reach_claude_and_not_the_owner_watch";
    if skip_without_process_substitution(test) {
        return;
    }
    const KEY: &str = "invented key '\"$HOME";
    let mut f = fixture(
        "loom plan: key",
        "env > 'OUT/env'\nprintf '%s ' \"$@\" > 'OUT/argv'\n",
    );
    let watch = f.base.join("watch");
    fs::create_dir(&watch).unwrap();
    f.spec.loom_bin = write_claude(&watch, "env > 'OUT/part' && mv 'OUT/part' 'OUT/env'\n");
    let script = prepare(&f.spec, true).unwrap();

    let status = Command::new("bash")
        .arg(&script)
        .env("LOOM_CLAUDE_API_KEY", KEY)
        .status()
        .unwrap();

    assert!(status.success(), "launch.sh failed: {status}");
    let read = |path: PathBuf| fs::read_to_string(path).unwrap();
    let env = read(f.base.join("env"));
    let line = format!("LOOM_CLAUDE_API_KEY={KEY}");
    assert!(env.lines().any(|l| l == line), "claude lacks it: {env}");
    assert!(!read(f.base.join("argv")).contains("invented"), "on argv");
    assert!(!read(script).contains("invented"), "in launch.sh");
    let recorded = || watch.join("env").exists();
    assert!(
        wait_until(Duration::from_secs(10), recorded),
        "no owner watch"
    );
    let env = read(watch.join("env"));
    assert!(!env.contains("invented"), "the owner watch got it: {env}");
}

#[test]
fn launch_sh_is_private_and_settings_register_the_spool_hooks() {
    let f = fixture("loom plan: hooks", RECORDING_CLAUDE);
    let script = prepare(&f.spec, true).unwrap();
    assert_eq!(script, f.spec.dir.launch_script());
    let mode = fs::metadata(&script).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700, "launch.sh mode {mode:o}");

    let settings = fs::read_to_string(f.spec.dir.settings()).unwrap();
    let settings: Value = serde_json::from_str(&settings).unwrap();
    let hooks = &settings["hooks"];
    let guard = &hooks["PreToolUse"][0];
    assert_eq!(guard["hooks"][0]["timeout"], 10, "plan 6's guard: {guard}");
    for spec in SPOOL_EVENTS {
        let entries = hooks[spec.event].as_array();
        let entries = entries.unwrap_or_else(|| panic!("{} not registered", spec.event));
        assert_eq!(entries.len(), 1, "{}", spec.event);
        let hook = &entries[0]["hooks"][0];
        let command = hook["command"].as_str().unwrap_or_default();
        let call = format!("plan hook {} --session-dir", spec.event);
        assert!(command.contains(&call), "{}: {command}", spec.event);
        let timeout = spec.timeout_secs.map_or(Value::Null, Value::from);
        assert_eq!(hook["timeout"], timeout, "{}", spec.event);
    }
    let permission = &hooks["PermissionRequest"][0];
    assert_eq!(permission["hooks"][0]["timeout"], 3600);
    assert_eq!(permission["matcher"], "*");
}

#[test]
fn prepare_trusts_the_project_root_in_the_session_home() {
    let f = fixture("loom plan: trust", RECORDING_CLAUDE);
    prepare(&f.spec, true).unwrap();

    let state = fs::read_to_string(f.spec.home.join(".claude.json")).unwrap();
    let state: Value = serde_json::from_str(&state).unwrap();
    let root = f.spec.project_root.canonicalize().unwrap();
    let entry = &state["projects"][root.to_string_lossy().as_ref()];
    assert_eq!(entry["hasTrustDialogAccepted"], true, "{state}");
}

#[test]
fn prepare_fails_before_writing_anything_when_the_trust_entry_cannot_be_written() {
    let f = fixture("loom plan: untrusted", RECORDING_CLAUDE);
    fs::write(f.spec.home.join(".claude.json"), "[]").unwrap();

    let error = format!("{:#}", prepare(&f.spec, true).unwrap_err());
    assert!(error.contains("trust dialog"), "{error}");
    assert!(
        !f.spec.dir.launch_script().exists(),
        "launch.sh was written"
    );
    assert!(!f.spec.dir.settings().exists(), "settings.json was written");
}

#[test]
#[serial]
fn launch_starts_claude_in_its_own_server_and_identifies_it() {
    let test = "launch_starts_claude_in_its_own_server_and_identifies_it";
    let Some(_tmux) = real_tmux(test) else {
        return;
    };
    if skip_without_process_substitution(test) {
        return;
    }
    let body = format!("{RECORDING_CLAUDE}exec sleep 30\n");
    let f = fixture("loom plan: real tmux", &body);
    let _server = TmuxServerGuard::new(&f.spec.socket);

    let spawned = launch(&f.spec, true).unwrap();
    assert_eq!(
        verify_process_identity(spawned.identity),
        IdentityStatus::VerifiedAlive
    );
    let env = f.base.join("env");
    let recorded = || fs::read_to_string(&env).is_ok_and(|text| text.contains("stage="));
    assert!(
        wait_until(Duration::from_secs(10), recorded),
        "claude never ran"
    );
    let cwd = format!("cwd={}\n", f.spec.project_root.display());
    assert!(fs::read_to_string(&env).unwrap().starts_with(&cwd));

    teardown_socket(&f.spec.socket).unwrap();
    assert!(!socket_path_for(&f.spec.socket).exists(), "socket survived");
}

#[test]
#[serial]
fn a_launch_whose_claude_exits_at_once_is_torn_down_and_reported() {
    let test = "a_launch_whose_claude_exits_at_once_is_torn_down_and_reported";
    let Some(_tmux) = real_tmux(test) else {
        return;
    };
    let f = fixture("loom plan: exits", "exit 3\n");
    let _server = TmuxServerGuard::new(&f.spec.socket);

    // The pane's process is gone before `spawn_in_tmux`'s probe and option calls return, so
    // the identity read sees a dead pane (`remain-on-exit on`) or no start time.
    let error =
        launch(&f.spec, true).expect_err("a claude that exits at once must fail the launch");
    let message = format!("{error:#}");
    assert!(
        message.contains("already exited") || message.contains("start time"),
        "the failure must come from the identity read: {message}"
    );
    assert!(
        !message.contains("also failed"),
        "teardown failed: {message}"
    );
    assert!(
        !socket_path_for(&f.spec.socket).exists(),
        "the half-started server's socket survived"
    );
}

#[test]
#[serial]
fn a_teardown_that_fails_after_a_partial_spawn_is_a_typed_error() {
    let dir = tempfile::tempdir().unwrap();
    let _pin = TmuxTmpDirGuard::set(dir.path());
    let socket = "loom-plan-0123456789ab";
    let path = socket_path_for(socket);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    // A plain file, no server: kill-server fails whether or not tmux is installed.
    fs::write(&path, b"").unwrap();
    let error = abandon(socket, anyhow::anyhow!("no start time"));
    let failed = error.downcast_ref::<TeardownFailed>();
    let failed = failed.expect("a failed teardown must be a TeardownFailed");
    assert_eq!(failed.error.to_string(), "no start time");
    assert!(
        format!("{:#}", failed.teardown).contains(socket),
        "{error:#}"
    );
    assert!(path.exists(), "the socket path was removed");
    let gone = abandon("loom-plan-ba9876543210", anyhow::anyhow!("no start time"));
    assert!(
        gone.downcast_ref::<TeardownFailed>().is_none(),
        "a teardown with nothing to end failed: {gone:#}"
    );
}

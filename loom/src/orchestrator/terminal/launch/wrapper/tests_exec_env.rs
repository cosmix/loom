use super::*;
use crate::orchestrator::terminal::tmux::socket::tests::TmuxServerGuard;
use crate::orchestrator::terminal::tmux::{run_tmux_control, spawn_with_sign_in};
use crate::plan_session::tmux_io::tests::{real_tmux, wait_until};
use crate::process::sandbox_probe::skip_without_process_substitution;
use crate::process::sign_in::SignInEnv;
use crate::stage_cache::session::SessionExports;
use serial_test::serial;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;
use tempfile::TempDir;

/// Run the written wrapper through `bash <path>` (never exec of the script, so
/// the ETXTBSY fork/exec race cannot occur) under an explicit, minimal host
/// environment, and return what the `env` session command printed.
#[test]
fn wrapper_exec_environment_keeps_user_and_drops_secrets() {
    if skip_without_process_substitution("wrapper_exec_environment_keeps_user_and_drops_secrets") {
        return;
    }
    let temp_dir = TempDir::new().unwrap();
    let wrapper = create_wrapper_script(&WrapperSpec {
        work_dir: temp_dir.path(),
        pid_key: "loom-env-test",
        stage_id: "env-stage",
        session_id: "session-env-1",
        claude_cmd: "env",
        working_dir: None,
        kind: SessionType::Stage,
        context_ceiling_tokens: 100_000,
    })
    .unwrap();

    let output = std::process::Command::new("bash")
        .arg(&wrapper)
        .env_clear()
        .env("HOME", temp_dir.path())
        .env("PATH", "/usr/bin:/bin")
        .env("USER", "alice")
        .env("LOGNAME", "alice")
        .env("GITHUB_TOKEN", "canary")
        .output()
        .unwrap();
    assert!(output.status.success(), "wrapper exited {}", output.status);

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.lines().any(|line| line == "USER=alice"), "{stdout}");
    assert!(
        stdout.lines().any(|line| line == "LOGNAME=alice"),
        "{stdout}"
    );
    assert!(!stdout.contains("GITHUB_TOKEN"), "{stdout}");
    assert!(!stdout.contains("canary"), "{stdout}");
}

/// claude's exports follow the allowlisted `PATH` in the `env -i` list, so the
/// exported `PATH` (developer tools first on macOS) is the one it gets. The
/// commands' exports do not reach it.
#[test]
fn claudes_exports_override_the_allowlisted_path_and_the_commands_stay_out() {
    if skip_without_process_substitution(
        "claudes_exports_override_the_allowlisted_path_and_the_commands_stay_out",
    ) {
        return;
    }
    let temp_dir = TempDir::new().unwrap();
    let host_env = WrapperHostEnv {
        cache_exports: SessionExports {
            claude: "    PATH=/developer/bin:/usr/bin \\\n    SDKROOT=/sdk \\\n".to_string(),
            commands: "export GOCACHE=/cache/go-build\n".to_string(),
        },
        ..Default::default()
    };
    let wrapper = create_session_wrapper_script(
        &WrapperSpec {
            work_dir: temp_dir.path(),
            pid_key: "loom-cache-test",
            stage_id: "cache-stage",
            session_id: "session-cache-1",
            claude_cmd: "/usr/bin/env",
            working_dir: None,
            kind: SessionType::Stage,
            context_ceiling_tokens: 100_000,
        },
        false,
        &host_env,
    )
    .unwrap();

    let output = std::process::Command::new("bash")
        .arg(&wrapper)
        .env_clear()
        .env("HOME", temp_dir.path())
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    assert!(output.status.success(), "wrapper exited {}", output.status);

    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(lines.contains(&"PATH=/developer/bin:/usr/bin"), "{stdout}");
    assert!(!lines.contains(&"PATH=/usr/bin:/bin"), "{stdout}");
    assert!(lines.contains(&"SDKROOT=/sdk"), "{stdout}");
    assert!(!stdout.contains("GOCACHE"), "{stdout}");
}

/// Stands in for claude: its environment NUL-separated, its PID, and its last
/// argument, in the directory it is given.
const RECORDER: &str = r#"env -0 > "$1/claude-env"
printf '%s' "$$" > "$1/claude-pid"
printf '%s' "$2" > "$1/claude-arg"
"#;

/// Runs before the real `tee`: its environment, and whether it has descriptor 9.
const FAKE_TEE: &str = r#"#!/bin/sh
env > "RECORDS/tee-env"
{ true <&9; } 2>/dev/null && echo open > "RECORDS/tee-fd-9"
exec /usr/bin/tee "$@"
"#;

struct Recorded {
    work: TempDir,
    records: TempDir,
}

impl Recorded {
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.records.path().join(name)).unwrap()
    }

    /// The value of `name` in the environment claude got.
    fn claude_var(&self, name: &str) -> Option<String> {
        let prefix = format!("{name}=");
        self.read("claude-env")
            .split('\0')
            .find_map(|entry| entry.strip_prefix(&prefix).map(str::to_string))
    }
}

/// Write the wrapper around [`RECORDER`]; `records` gets the fake `tee`, which
/// `install` writes so that no descriptor of this process can make it busy.
fn recording_wrapper(given: &SignInEnv) -> (Recorded, PathBuf) {
    let (work, records) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let dir = records.path();
    fs::write(dir.join("claude.sh"), RECORDER).unwrap();
    let tee = FAKE_TEE.replace("RECORDS", dir.to_str().unwrap());
    fs::write(dir.join("tee.sh"), tee).unwrap();
    let installed = std::process::Command::new("install")
        .args(["-m", "755"])
        .args([dir.join("tee.sh"), dir.join("tee")])
        .status()
        .unwrap();
    assert!(installed.success());
    let quoted = |path: &Path| escape(path.to_string_lossy()).into_owned();
    let script = quoted(&dir.join("claude.sh"));
    let spec = WrapperSpec {
        work_dir: work.path(),
        pid_key: "loom-sign-in",
        stage_id: "sign-in",
        session_id: "session-sign-in",
        claude_cmd: &format!("sh {script} {} 'a \"prompt\" $HOME'", quoted(dir)),
        working_dir: None,
        kind: SessionType::Stage,
        context_ceiling_tokens: 100_000,
    };
    let wrapper = write_wrapper_script(&spec, false, &WrapperHostEnv::default(), given).unwrap();
    (Recorded { work, records }, wrapper)
}

/// Run a wrapper generated for the variables of `given` under `env`.
fn run_recording_wrapper(given: &[(&str, &str)], env: &[(&str, &str)]) -> Recorded {
    let given = SignInEnv::from_source(given.iter().copied());
    let (recorded, wrapper) = recording_wrapper(&given);
    let output = std::process::Command::new("bash")
        .arg(&wrapper)
        .env_clear()
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", recorded.records.path().display()),
        )
        .envs(env.iter().copied())
        .output()
        .unwrap();
    assert!(output.status.success(), "wrapper failed: {output:?}");
    recorded
}

#[test]
fn sign_in_values_reach_claude_unchanged_and_tee_not_at_all() {
    let test = "sign_in_values_reach_claude_unchanged_and_tee_not_at_all";
    if skip_without_process_substitution(test) {
        return;
    }
    let key = " canary 'single' \"double\" $HOME `id` \\ *\nsecond line=x\n";
    let env = [
        ("LOOM_CLAUDE_API_KEY", key),
        ("ANTHROPIC_API_KEY", "canary-under-the-usual-name"),
        ("ANTHROPIC_AUTH_TOKEN", "canary-token"),
        ("ANTHROPIC_BASE_URL", "https://canary.example"),
    ];
    let recorded = run_recording_wrapper(&env, &env);

    let var = |name| recorded.claude_var(name);
    assert_eq!(var("LOOM_CLAUDE_API_KEY").as_deref(), Some(key));
    assert_eq!(var("ANTHROPIC_AUTH_TOKEN").as_deref(), Some("canary-token"));
    assert_eq!(
        var("ANTHROPIC_BASE_URL").as_deref(),
        Some("https://canary.example")
    );
    assert_eq!(var("ANTHROPIC_API_KEY"), None);
    assert_eq!(recorded.read("claude-arg"), "a \"prompt\" $HOME");
    let tee = recorded.read("tee-env");
    assert!(!tee.contains("canary"), "tee got a value: {tee}");
    let key_pipe = recorded.records.path().join("tee-fd-9");
    assert!(!key_pipe.exists(), "tee inherited the key pipe");
}

#[test]
fn the_recorded_pid_is_that_of_the_final_command() {
    if skip_without_process_substitution("the_recorded_pid_is_that_of_the_final_command") {
        return;
    }
    let recorded = run_recording_wrapper(&[], &[("LOOM_CLAUDE_API_KEY", "canary")]);
    let pid_file = pid_file_path(recorded.work.path(), "loom-sign-in");
    let pid_file = fs::read_to_string(pid_file).unwrap();
    assert_eq!(
        pid_file.lines().next(),
        Some(recorded.read("claude-pid").as_str())
    );
}

#[test]
fn a_session_without_sign_in_variables_gets_none_and_logs_nothing() {
    let test = "a_session_without_sign_in_variables_gets_none_and_logs_nothing";
    if skip_without_process_substitution(test) {
        return;
    }
    let recorded = run_recording_wrapper(&[], &[("ANTHROPIC_API_KEY", "")]);

    let names = crate::process::sign_in::SIGN_IN_ENV_NAMES;
    for name in names.into_iter().chain(["LOOM_CLAUDE_API_KEY"]) {
        assert_eq!(recorded.claude_var(name), None, "{name}");
    }
    let log = fs::read_to_string(stderr_log_path(recorded.work.path(), "session-sign-in"));
    assert_eq!(log.unwrap(), "");
}

/// A shell startup file or a tmux configuration can export these into the pane.
#[test]
fn sign_in_variables_the_session_was_not_given_do_not_reach_claude() {
    let test = "sign_in_variables_the_session_was_not_given_do_not_reach_claude";
    if skip_without_process_substitution(test) {
        return;
    }
    let env = [
        ("ANTHROPIC_API_KEY", "canary-key"),
        ("ANTHROPIC_AUTH_TOKEN", "canary-token"),
        ("ANTHROPIC_BASE_URL", "https://canary.example"),
    ];
    let recorded = run_recording_wrapper(&[], &env);

    for (name, _) in env.iter().chain([&("LOOM_CLAUDE_API_KEY", "")]) {
        assert_eq!(recorded.claude_var(name), None, "{name}");
    }
    let tee = recorded.read("tee-env");
    assert!(!tee.contains("canary"), "tee got a value: {tee}");
}

/// The pane has the key; the server's stored environment and its command line,
/// which is that of the `new-session` client, do not.
#[test]
#[serial]
fn a_tmux_session_carries_the_key_and_its_server_forgets_it() {
    let test = "a_tmux_session_carries_the_key_and_its_server_forgets_it";
    let Some(tmux) = real_tmux(test) else {
        return;
    };
    let out = tmux.dir.path().join("pane-env");
    let script = tmux.dir.path().join("pane.sh");
    let quoted = escape(out.to_string_lossy()).into_owned();
    let body = format!("#!/bin/sh\nenv > {quoted}.part\nmv {quoted}.part {quoted}\nsleep 30\n");
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let socket = "loom-sign-in-test";
    let _server = TmuxServerGuard::new(socket);
    let sign_in = SignInEnv::from_source([("ANTHROPIC_API_KEY", "canary key")]);

    spawn_with_sign_in(socket, "sign-in", tmux.dir.path(), &script, &sign_in).unwrap();

    assert!(wait_until(Duration::from_secs(10), || out.exists()));
    let pane = fs::read_to_string(&out).unwrap();
    assert!(
        pane.lines().any(|l| l == "LOOM_CLAUDE_API_KEY=canary key"),
        "{pane}"
    );
    let control = |args: &[&str]| {
        let args = [&["-L", socket], args].concat();
        let output = run_tmux_control(&args, Duration::from_secs(5), "tmux query").unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    for stored in [
        control(&["show-environment", "-g"]),
        control(&["show-environment", "-t", "sign-in"]),
    ] {
        assert!(!stored.contains("canary"), "the server kept it: {stored}");
    }
    let server = control(&["display-message", "-p", "-t", "sign-in", "#{pid}"]);
    let args = std::process::Command::new("ps")
        .args(["-ww", "-o", "args=", "-p", server.trim()])
        .output()
        .unwrap();
    let args = String::from_utf8(args.stdout).unwrap();
    assert!(args.contains("new-session"), "not the client's: {args}");
    assert!(!args.contains("canary"), "on the command line: {args}");
}

use super::super::{create_session_wrapper_script, WrapperHostEnv, WrapperSpec};
use super::*;
use crate::models::session::SessionType;
use crate::process::sandbox_probe::{skip_unless, skip_without_process_substitution};
use crate::stage_cache::session::wrapper_exports;
use crate::stage_cache::{Consumer, StageCache};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use tempfile::TempDir;

type Vars = BTreeMap<String, String>;

fn variables(output: std::process::Output) -> Vars {
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    text.split('\0')
        .filter_map(|entry| entry.split_once('='))
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

/// The environment a command gets from `shell` after the script at `script`,
/// whose text claude puts ahead of it with `&&` between them.
fn run_after(shell: &str, script: &Path, vars: &Vars) -> Vars {
    let text = std::fs::read_to_string(script).unwrap();
    let output = Command::new(shell)
        .args(["-euc", &format!("{}\nenv -0", text.trim_end())])
        .env_clear()
        .envs(vars)
        .output()
        .unwrap_or_else(|error| panic!("{shell} with PATH {:?}: {error}", vars.get("PATH")));
    variables(output)
}

/// [`run_after`] the script of a session without a stage cache, under bash.
fn sourced(work: &Path, vars: &[(&str, &str)]) -> Vars {
    std::fs::create_dir_all(wrappers_dir(work)).unwrap();
    let script = write(work, "session", "").unwrap();
    let vars = [("PATH", "/usr/bin:/bin")].iter().chain(vars);
    let vars = vars.map(|(name, value)| (name.to_string(), value.to_string()));
    run_after("bash", &script, &vars.collect())
}

/// Each shell claude runs commands with, zsh only where it is installed.
fn shells(test: &str) -> Vec<&'static str> {
    let zsh = which::which("zsh").is_ok();
    if skip_unless(zsh, test, "zsh is not installed") {
        return vec!["bash"];
    }
    vec!["bash", "zsh"]
}

#[test]
fn a_command_that_cannot_write_the_hosts_runtime_directory_gets_a_private_one() {
    let work = TempDir::new().unwrap();
    let scratch = work.path().join("scratch");
    std::fs::create_dir(&scratch).unwrap();
    let scratch = scratch.to_str().unwrap();
    // Absent, so not writable even for root.
    let host = [
        ("XDG_RUNTIME_DIR", "/absent/run/1000"),
        ("LOOM_SCRATCH_DIR", scratch),
    ];

    let env = sourced(
        work.path(),
        &[&host[..], &[("WAYLAND_DISPLAY", "wayland-1")]].concat(),
    );

    let private = format!("{scratch}/run");
    assert_eq!(env["XDG_RUNTIME_DIR"], private);
    assert_eq!(env["WAYLAND_DISPLAY"], "/absent/run/1000/wayland-1");
    let mode = std::fs::metadata(&private).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);

    let absolute = [&host[..], &[("WAYLAND_DISPLAY", "/other/wayland-1")]].concat();
    let env = sourced(work.path(), &absolute);
    assert_eq!(env["WAYLAND_DISPLAY"], "/other/wayland-1");
}

#[test]
fn a_command_that_can_write_the_hosts_runtime_directory_keeps_it() {
    let work = TempDir::new().unwrap();
    let runtime = work.path().join("runtime");
    std::fs::create_dir(&runtime).unwrap();
    let vars = [
        ("XDG_RUNTIME_DIR", runtime.to_str().unwrap()),
        ("LOOM_SCRATCH_DIR", work.path().to_str().unwrap()),
        ("WAYLAND_DISPLAY", "wayland-1"),
    ];
    let env = sourced(work.path(), &vars);
    assert_eq!(env["XDG_RUNTIME_DIR"], vars[0].1);
    assert_eq!(env["WAYLAND_DISPLAY"], "wayland-1");
    assert!(!work.path().join("run").exists());
}

#[test]
fn the_stages_install_directories_come_after_the_hosts() {
    let work = TempDir::new().unwrap();
    let env = sourced(
        work.path(),
        &[("LOOM_TOOL_PATH", "/root/gems/bin:/root/pub/bin")],
    );
    assert_eq!(env["PATH"], "/usr/bin:/bin:/root/gems/bin:/root/pub/bin");
    assert_eq!(sourced(work.path(), &[])["PATH"], "/usr/bin:/bin");
}

/// A hook that appends to `$CLAUDE_ENV_FILE` reaches no session's commands.
#[test]
fn each_session_has_a_script_of_its_own_that_nobody_can_write() {
    let work = TempDir::new().unwrap();
    std::fs::create_dir_all(wrappers_dir(work.path())).unwrap();
    let first = write(work.path(), "one", "export A=1\n").unwrap();
    let second = write(work.path(), "two", "export A=2\n").unwrap();
    assert_ne!(first, second);
    write(work.path(), "one", "export A=3\n").unwrap();
    assert!(std::fs::read_to_string(&first).unwrap().contains("A=3"));
    assert!(std::fs::read_to_string(&second).unwrap().contains("A=2"));
    for script in [first, second] {
        let mode = std::fs::metadata(&script).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o400, "{}", script.display());
    }
}

/// A session's wrapper with a stage cache, run with `env` for claude.
struct Launched {
    cache: StageCache,
    host: BTreeMap<String, std::ffi::OsString>,
    tree: PathBuf,
    claude: Vars,
}

fn launched(work: &Path) -> Launched {
    // `PATH` as in a real launch: on macOS the exports put the developer tools
    // ahead of this one and replace the wrapper's own, so a map without it
    // leaves claude no directory that holds a shell.
    let host = BTreeMap::from([
        ("HOME".to_string(), work.join("home").into()),
        ("PATH".to_string(), "/usr/bin:/bin".into()),
    ]);
    let cache = StageCache::resolve(work, "stage", &work.join("home"), None).unwrap();
    let tree = work.join("it's a tree");
    let host_env = WrapperHostEnv {
        cache_exports: wrapper_exports(&cache, &tree, &host),
        ..Default::default()
    };
    let spec = WrapperSpec {
        work_dir: work,
        pid_key: "command-env",
        stage_id: "stage",
        session_id: "session-1",
        claude_cmd: "/usr/bin/env -0",
        working_dir: None,
        kind: SessionType::Stage,
        context_ceiling_tokens: 100_000,
    };
    let wrapper = create_session_wrapper_script(&spec, false, &host_env).unwrap();
    let output = Command::new("bash")
        .arg(&wrapper)
        .env_clear()
        .envs(&host)
        .env("XDG_RUNTIME_DIR", "/absent/run/1000")
        .output()
        .unwrap();
    Launched {
        cache,
        host,
        tree,
        claude: variables(output),
    }
}

/// claude's hooks run outside the sandbox with claude's environment: it names
/// no directory the session writes and keeps the host's `XDG_RUNTIME_DIR`,
/// from which the relay hook derives the scratch directory.
#[test]
fn claude_and_its_hooks_get_no_stage_cache_variable() {
    let name = "claude_and_its_hooks_get_no_stage_cache_variable";
    if skip_without_process_substitution(name) {
        return;
    }
    let work = TempDir::new().unwrap();
    let launched = launched(work.path());

    let env = &launched.claude;
    let Launched {
        cache, tree, host, ..
    } = &launched;
    for name in cache
        .environment(Consumer::Session, tree, host, None)
        .keys()
    {
        assert!(!env.contains_key(name), "claude is given {name}");
    }
    let root = cache.root().display().to_string();
    assert!(!env.values().any(|value| value.contains(&root)), "{env:?}");
    assert_eq!(env["XDG_RUNTIME_DIR"], "/absent/run/1000");
    // macOS puts the developer tools ahead of the host's directories.
    assert!(env["PATH"].ends_with("/usr/bin:/bin"), "{}", env["PATH"]);
    if cfg!(target_os = "linux") {
        assert_eq!(env["PATH"], "/usr/bin:/bin");
    }
}

/// Every variable reaches a command unchanged, in the shells claude uses.
#[test]
fn a_command_gets_every_stage_cache_variable_under_bash_and_zsh() {
    let name = "a_command_gets_every_stage_cache_variable_under_bash_and_zsh";
    if skip_without_process_substitution(name) {
        return;
    }
    let work = TempDir::new().unwrap();
    let launched = launched(work.path());
    let mut expected =
        launched
            .cache
            .environment(Consumer::Session, &launched.tree, &launched.host, None);
    assert!(expected.remove("PATH").is_none());
    let script = PathBuf::from(&launched.claude["CLAUDE_ENV_FILE"]);

    for shell in shells(name) {
        let env = run_after(shell, &script, &launched.claude);
        for (name, value) in &expected {
            assert_eq!(env.get(name).map(String::as_str), value.to_str(), "{shell}");
        }
        let tools = expected[crate::stage_cache::TOOL_PATH_ENV]
            .to_str()
            .unwrap();
        assert!(env["PATH"].ends_with(&format!(":{tools}")), "{shell}");
    }
}

/// The fixed part under each shell: `sourced` covers it under bash.
#[test]
fn the_runtime_directory_moves_under_every_shell() {
    let work = TempDir::new().unwrap();
    std::fs::create_dir_all(wrappers_dir(work.path())).unwrap();
    let script = write(work.path(), "session", "").unwrap();
    let scratch = work.path().display().to_string();
    let vars = [
        ("PATH", "/usr/bin:/bin"),
        ("XDG_RUNTIME_DIR", "/absent/run/1000"),
        ("WAYLAND_DISPLAY", "wayland-1"),
        ("LOOM_SCRATCH_DIR", &scratch),
    ]
    .map(|(name, value)| (name.to_string(), value.to_string()));
    for shell in shells("the_runtime_directory_moves_under_every_shell") {
        let env = run_after(shell, &script, &vars.clone().into());
        assert_eq!(env["XDG_RUNTIME_DIR"], format!("{scratch}/run"), "{shell}");
        assert_eq!(env["WAYLAND_DISPLAY"], "/absent/run/1000/wayland-1");
    }
}

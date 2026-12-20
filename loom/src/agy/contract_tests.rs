//! Contracts of the agy module: the lane verdict, the one-shot print runner's
//! stdin line and result parsing, the launch descriptions, the private run home
//! and its sweep, and the session denies of the agy roots. Nothing here starts
//! agy or a boundary.
use std::ffi::OsString;
use std::io::Cursor;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use super::home::{sweep_runs_in, RunHome, SESSION_FILE, TOKEN_FILE};
use super::lane::lane_from;
use super::launch::{print_launch, usage_launch, worker_launch};
use super::print::{
    collect_result_lines, parse_print_outcome, prompt_line, spawn_print, AgyUsage, PrintRequest,
    PrintStatus, PrintStop, AGY_PROMPT_MAX_BYTES,
};
use super::{AgyLane, AGY_CLI_MISSING, AGY_NOT_SIGNED_IN};
use crate::native_worker::boundary::{HomeKind, PackageKind, ProviderLaunch};
use crate::native_worker::ids::mint_invocation_id;
use crate::process::sandbox_probe::require_directory_owners;

const RESULT_LINE: &str = r#"{"event":"result","result":{"status":"SUCCESS","response":"OK","duration_seconds":3.5,"usage":{"input_tokens":13085,"output_tokens":12,"thinking_tokens":7,"cache_read_tokens":0,"total_tokens":13097}}}"#;
const INIT_LINE: &str = r#"{"event":"init","session_id":"session-1"}"#;
const STEP_LINE: &str = r#"{"event":"step_update","step":{"text":"working"}}"#;
const PRINT_ARGS: [&str; 9] = [
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--model",
    "gemini-helium-high",
    "--dangerously-skip-permissions",
    "-p",
    "",
];

fn canonical_tempdir() -> (TempDir, PathBuf) {
    let dir = crate::test_private_dirs::private_tempdir();
    let root = dir.path().canonicalize().expect("a canonical temp dir");
    (dir, root)
}

fn write(path: &Path, text: &str) {
    crate::test_private_dirs::create_dirs(path.parent().expect("a parent"))
        .expect("a parent directory");
    std::fs::write(path, text).expect("a fixture file");
}

fn private_dir(path: &Path) {
    crate::test_private_dirs::create_dirs(path).expect("a fixture directory");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).expect("mode 0700");
}

fn mode(path: &Path) -> u32 {
    std::fs::symlink_metadata(path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("a directory")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// `<agy root>/home` holding a signed-in token file.
fn signed_in_login_home(agy_root: &Path) -> PathBuf {
    let login = agy_root.join("home");
    write(
        &login.join(".gemini/antigravity-cli").join(TOKEN_FILE),
        "token-a",
    );
    login
}

fn run_home(agy_root: &Path) -> RunHome {
    let login = signed_in_login_home(agy_root);
    let id = mint_invocation_id().expect("an invocation id");
    RunHome::create(&login, &id, None).expect("a run home")
}

#[test]
fn lane_names_the_missing_login() {
    let reason = "the bubblewrap boundary shares this process's pid namespace".to_string();
    assert_eq!(
        lane_from(true, Ok(()), false),
        AgyLane::Unavailable(AGY_NOT_SIGNED_IN.to_string()),
        "a found CLI on a qualified host without a loom login is not native"
    );
    assert_eq!(
        lane_from(false, Err(reason.clone()), false),
        AgyLane::Unavailable(AGY_CLI_MISSING.to_string()),
        "a missing CLI is named first"
    );
    assert_eq!(
        lane_from(true, Err(reason.clone()), true),
        AgyLane::Unavailable(reason),
        "a host that does not qualify gives its own reason"
    );
    assert_eq!(lane_from(true, Ok(()), true), AgyLane::Native);
}

#[test]
fn print_takes_last_result_event() {
    let stdout = [INIT_LINE, STEP_LINE, STEP_LINE, RESULT_LINE].join("\n") + "\n";
    let outcome = parse_print_outcome(stdout.as_bytes()).expect("a parsed result");
    assert_eq!(outcome.status, PrintStatus::Success);
    assert_eq!(outcome.response, "OK");
    let expected = AgyUsage {
        input_tokens: 13085,
        output_tokens: 12,
        thinking_tokens: 7,
        cache_read_tokens: 0,
        total_tokens: 13097,
    };
    assert_eq!(outcome.usage, expected, "usage fields mapped by name");
    assert!((outcome.duration_secs - 3.5).abs() < f64::EPSILON);
    let truncated = [INIT_LINE, STEP_LINE].join("\n") + "\n";
    let error = parse_print_outcome(truncated.as_bytes()).expect_err("no result line");
    assert!(
        format!("{error:#}").contains("no result event"),
        "the error names the missing result: {error:#}"
    );
}

/// One `step_update` line of exactly `bytes` bytes, newline included.
fn step_line(bytes: usize) -> String {
    let head = r#"{"event":"step_update","text":""#;
    let tail = "\"}\n";
    let pad = "s".repeat(bytes - head.len() - tail.len());
    format!("{head}{pad}{tail}")
}

#[test]
fn large_output_keeps_the_result() {
    let line = step_line(1_000);
    assert_eq!(line.len(), 1_000);
    let mut stdout = line.repeat(40_000);
    stdout.push_str(RESULT_LINE);
    stdout.push('\n');
    let kept = collect_result_lines(Cursor::new(stdout.into_bytes())).expect("collected");
    assert!(
        kept.len() < 1024 * 1024,
        "kept {} bytes; only the result line is retained",
        kept.len()
    );
    let outcome = parse_print_outcome(&kept).expect("the result survives");
    assert_eq!(outcome.status, PrintStatus::Success);
}

#[test]
fn overlong_line_keeps_the_result() {
    let mib = 1024 * 1024;
    let mut stdout = vec![b'x'; 9 * mib];
    stdout.push(b'\n');
    stdout.extend_from_slice(RESULT_LINE.as_bytes());
    stdout.push(b'\n');
    stdout.extend(std::iter::repeat_n(b'y', 9 * mib));
    let kept = collect_result_lines(Cursor::new(stdout)).expect("collected");
    assert!(
        kept.len() < 1024,
        "kept {} bytes; overlong lines are dropped",
        kept.len()
    );
    let outcome = parse_print_outcome(&kept).expect("the result survives");
    assert_eq!(outcome.status, PrintStatus::Success);
}

#[test]
fn prompt_line_survives_quotes_and_newlines() {
    let prompt = "say \"hi\" to C:\\path\nsecond line\nthird line: \u{00fc}ber \u{2713}";
    let line = prompt_line(prompt);
    assert!(line.ends_with('\n'), "the line ends with a newline");
    assert_eq!(
        line.matches('\n').count(),
        1,
        "one stdin line holds the whole prompt: {line:?}"
    );
    let value: serde_json::Value =
        serde_json::from_str(line.trim_end_matches('\n')).expect("one JSON object");
    assert_eq!(value["event"], "user");
    assert_eq!(value["message"]["content"], prompt);
}

#[test]
fn print_launch_keeps_the_prompt_off_argv() {
    require_directory_owners!("print_launch_keeps_the_prompt_off_argv");
    let (_dir, root) = canonical_tempdir();
    let run = run_home(&root.join("agy"));
    let request = PrintRequest {
        prompt: "PROMPT-MARKER-7".to_string(),
        model: "gemini-helium".to_string(),
        effort: "high".to_string(),
        cwd: root.clone(),
        writable: false,
        extra_env: Vec::new(),
        timeout: Duration::from_secs(60),
    };
    let launch = print_launch(PathBuf::from("/usr/bin/agy"), &run, &request).expect("a launch");
    let expected: Vec<OsString> = PRINT_ARGS.iter().map(OsString::from).collect();
    assert_eq!(launch.args, expected);
    assert!(
        !launch
            .args
            .iter()
            .any(|arg| arg.to_string_lossy().contains("PROMPT-MARKER-7")),
        "the prompt never reaches argv"
    );
    assert!(!launch.worktree_writable, "a read-only request");
    assert_eq!(
        launch.home,
        HomeKind::Agy {
            run_dir: run.root().to_path_buf()
        }
    );
}

fn assert_agy_launch(launch: &ProviderLaunch) {
    for (name, value) in [
        ("AGY_CLI_FORCE_FILE_TOKEN_STORAGE", "1"),
        ("AGY_CLI_DISABLE_AUTO_UPDATE", "1"),
    ] {
        let pair = (name.to_string(), value.to_string());
        assert!(launch.extra_env.contains(&pair), "{name}={value} set");
    }
    for name in [".agents", ".gemini"] {
        assert!(
            launch.protected.iter().any(|entry| entry == name),
            "{name} is protected"
        );
    }
    assert_eq!(launch.package, PackageKind::Executable);
}

#[test]
fn agy_launch_forces_file_tokens() {
    require_directory_owners!("agy_launch_forces_file_tokens");
    let (_dir, root) = canonical_tempdir();
    let run = run_home(&root.join("agy"));
    let worker = worker_launch(PathBuf::from("/usr/bin/agy"), &run);
    assert_agy_launch(&worker);
    let expected: Vec<OsString> = ["acp", "--dangerously-skip-permissions"]
        .iter()
        .map(OsString::from)
        .collect();
    assert_eq!(worker.args, expected);
    assert_agy_launch(&usage_launch(PathBuf::from("/usr/bin/agy"), &run));
}

/// A login home whose `.gemini` holds the tokens, the agy settings, hooks,
/// MCP configuration and rules.
fn full_login_home(agy_root: &Path) -> PathBuf {
    let gemini = agy_root.join("home/.gemini");
    write(&gemini.join("antigravity-cli").join(TOKEN_FILE), "token-a");
    write(
        &gemini.join("antigravity-cli").join(SESSION_FILE),
        "session-b",
    );
    write(&gemini.join("antigravity-cli/settings.json"), "{}");
    write(&gemini.join("config/hooks.json"), "{\"hooks\":[]}");
    write(&gemini.join("config/mcp_config.json"), "{\"servers\":{}}");
    write(&gemini.join("GEMINI.md"), "operator rules");
    agy_root.join("home")
}

fn assert_only_tokens_copied(run: &RunHome, agy_root: &Path, id: &str) {
    assert_eq!(run.root(), agy_root.join("runs").join(id));
    let state = run.state_dir();
    assert_eq!(names(state), ["GEMINI.md", "antigravity-cli"]);
    let rules = state.join("GEMINI.md");
    assert_eq!(
        std::fs::read_to_string(&rules).expect("rules"),
        "RULES-TEXT"
    );
    assert_eq!(mode(&rules), 0o600);
    let cli = state.join("antigravity-cli");
    let mut tokens = vec![TOKEN_FILE.to_string(), SESSION_FILE.to_string()];
    tokens.sort();
    assert_eq!(names(&cli), tokens, "only the two token files are copied");
    for (name, text) in [(TOKEN_FILE, "token-a"), (SESSION_FILE, "session-b")] {
        assert_eq!(
            std::fs::read_to_string(cli.join(name)).expect("a copy"),
            text
        );
        assert_eq!(mode(&cli.join(name)), 0o600, "{name} is 0600");
    }
}

fn assert_refused_without_trace(login: &Path, agy_root: &Path) {
    let id = mint_invocation_id().expect("an invocation id");
    let created = RunHome::create(login, &id, None);
    assert!(created.is_err(), "a linked token path is refused");
    for parent in ["runs", "leases"] {
        let entry = agy_root.join(parent).join(&id);
        assert!(
            std::fs::symlink_metadata(&entry).is_err(),
            "{} is left behind",
            entry.display()
        );
    }
}

#[test]
fn run_home_copies_only_tokens() {
    require_directory_owners!("run_home_copies_only_tokens");
    let (_dir, root) = canonical_tempdir();
    let agy_root = root.join("agy");
    let login = full_login_home(&agy_root);
    let id = mint_invocation_id().expect("an invocation id");
    let run = RunHome::create(&login, &id, Some("RULES-TEXT")).expect("a run home");
    assert_only_tokens_copied(&run, &agy_root, &id);

    let linked_root = root.join("linked-token/agy");
    let outside = root.join("outside-token");
    write(&outside, "someone else's file");
    let cli = linked_root.join("home/.gemini/antigravity-cli");
    crate::test_private_dirs::create_dirs(&cli).expect("a cli directory");
    std::os::unix::fs::symlink(&outside, cli.join(TOKEN_FILE)).expect("a token link");
    assert_refused_without_trace(&linked_root.join("home"), &linked_root);

    let ancestor_root = root.join("linked-ancestor/agy");
    let elsewhere = root.join("elsewhere/.gemini");
    write(
        &elsewhere.join("antigravity-cli").join(TOKEN_FILE),
        "token-c",
    );
    crate::test_private_dirs::create_dirs(&ancestor_root.join("home")).expect("a login home");
    std::os::unix::fs::symlink(&elsewhere, ancestor_root.join("home/.gemini")).expect("a link");
    assert_refused_without_trace(&ancestor_root.join("home"), &ancestor_root);
}

/// This process's pid namespace link target, `-` when unavailable.
fn own_pid_namespace() -> String {
    std::fs::read_link("/proc/self/ns/pid")
        .map(|link| link.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "-".to_string())
}

/// A lease and its run directory under `agy_root`, the lease's owner file
/// holding `owner`, with a spawn marker when `spawn`; returns the run id.
fn seed_run(agy_root: &Path, owner: &str, spawn: bool) -> String {
    let id = mint_invocation_id().expect("an invocation id");
    let lease = agy_root.join("leases").join(&id);
    private_dir(&lease);
    std::fs::write(lease.join("owner"), owner).expect("an owner file");
    if spawn {
        std::fs::write(lease.join("spawn"), "").expect("a spawn marker");
    }
    private_dir(&agy_root.join("runs").join(&id));
    id
}

fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

#[test]
fn sweep_removes_only_dead_owners() {
    require_directory_owners!("sweep_removes_only_dead_owners");
    let (_dir, root) = canonical_tempdir();
    let agy = root.join("agy");
    let pid = std::process::id();
    let start = crate::process::process_start_time(pid).expect("this process's start");
    let (ns, boot) = (own_pid_namespace(), crate::process::boot_id::os_boot_id());
    let boot = boot.unwrap_or_else(|_| "-".to_string());
    let dead = crate::test_stand_in::reaped_pid();
    let live = seed_run(&agy, &format!("{pid} {start} {ns} {boot}"), true);
    let reused = seed_run(&agy, &format!("{pid} {} {ns} {boot}", start + 1), false);
    let foreign = seed_run(&agy, &format!("{dead} 1 pid:[1] {boot}"), false);
    let unproven = seed_run(&agy, &format!("{dead} 1 {ns} {boot}"), true);
    let forged = seed_run(&agy, &format!("{pid} {start} {ns} {boot}"), true);
    let forged_owner = format!("{dead} 1 {ns} {boot}");
    std::fs::write(agy.join("runs").join(&forged).join("owner"), forged_owner).expect("forged");
    let orphan = mint_invocation_id().expect("an invocation id");
    private_dir(&agy.join("runs").join(&orphan));
    let old = SystemTime::now() - Duration::from_secs(601);
    let handle = std::fs::File::open(agy.join("runs").join(&orphan)).expect("the orphan run");
    handle.set_modified(old).expect("an old mtime");

    let reclaimed = sweep_runs_in(&agy).expect("the sweep runs");

    assert_eq!(
        reclaimed, 2,
        "the reused-pid run and the old lease-less run"
    );
    assert!(
        !exists(&agy.join("runs").join(&reused)),
        "reused pid: run removed"
    );
    assert!(
        !exists(&agy.join("leases").join(&reused)),
        "reused pid: lease removed"
    );
    assert!(
        !exists(&agy.join("runs").join(&orphan)),
        "old lease-less run removed"
    );
    for id in [&live, &foreign, &unproven, &forged] {
        assert!(exists(&agy.join("runs").join(id)), "run {id} kept");
        assert!(exists(&agy.join("leases").join(id)), "lease {id} kept");
    }
}

/// Pins `HOME` and `LOOM_HOME`; restores both on drop.
struct HomeGuard(Vec<(&'static str, Option<OsString>)>);

impl HomeGuard {
    fn pin(dir: &Path) -> Self {
        let saved = ["HOME", "LOOM_HOME"]
            .into_iter()
            .map(|name| (name, std::env::var_os(name)))
            .collect();
        std::env::set_var("HOME", dir);
        std::env::set_var("LOOM_HOME", dir);
        Self(saved)
    }
}

impl Drop for HomeGuard {
    fn drop(&mut self) {
        for (name, value) in &self.0 {
            match value {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
    }
}

/// Every path below `dir` whose name is `agy`.
fn agy_entries(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("a directory") {
        let path = entry.expect("an entry").path();
        if path.file_name().is_some_and(|name| name == "agy") {
            found.push(path.clone());
        }
        if path.is_dir() && !path.is_symlink() {
            found.extend(agy_entries(&path));
        }
    }
    found
}

#[test]
#[serial_test::serial]
fn oversized_prompt_refused_before_start() {
    let (_dir, root) = canonical_tempdir();
    let _guard = HomeGuard::pin(&root);
    let request = PrintRequest {
        prompt: "a".repeat(AGY_PROMPT_MAX_BYTES + 1),
        model: "gemini-helium".to_string(),
        effort: "low".to_string(),
        cwd: root.clone(),
        writable: false,
        extra_env: Vec::new(),
        timeout: Duration::from_secs(60),
    };
    let error = spawn_print(&request, &PrintStop::new())
        .err()
        .expect("an oversized prompt is refused");
    assert!(
        format!("{error:#}").contains("180000"),
        "the refusal names the limit: {error:#}"
    );
    assert_eq!(agy_entries(&root), Vec::<PathBuf>::new(), "nothing created");
}

#[test]
fn sessions_deny_the_agy_roots() {
    use crate::sandbox::settings::policy::agy_root_denies;
    let (_dir, root) = canonical_tempdir();
    let (home, redir) = (root.join("home"), root.join("redir"));
    let redirected = format!("/{}", redir.join("agy").display());
    assert_eq!(
        agy_root_denies(Some(&home), Some(&redir)),
        vec!["~/.loom/agy".to_string(), redirected]
    );
    assert_eq!(
        agy_root_denies(Some(&home), Some(&home.join(".loom"))),
        vec!["~/.loom/agy".to_string()],
        "the default loom user dir is denied once"
    );
    let project = root.join("project");
    let session = root.join("session");
    for dir in [&home, &project, &session, &redir.join("plan/rt")] {
        crate::test_private_dirs::create_dirs(dir).expect("a fixture directory");
    }
    let runtime = redir.join("plan/rt");
    let denies = crate::plan_session::sandbox::read_denies(&home, &project, &runtime, &session)
        .expect("planning read denies");
    for wanted in [home.join(".loom/agy"), redir.join("agy")] {
        let wanted = wanted.to_string_lossy().into_owned();
        assert!(
            denies.denied.contains(&wanted),
            "{wanted} denied in {:?}",
            denies.denied
        );
    }
}

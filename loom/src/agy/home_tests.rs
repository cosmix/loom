//! Tests of the login home, the run homes and their sweep. Every test pins
//! HOME and LOOM_HOME to a temporary directory, token fixtures hold fake
//! text, and no test starts a process.
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::*;
use crate::native_worker::ids::mint_invocation_id;
use crate::test_private_dirs::{create_dirs, private_tempdir};

/// Sets process environment variables (`None` removes one) and restores
/// every previous value on drop. Callers are `#[serial_test::serial]`.
pub(crate) struct EnvGuard(Vec<(&'static str, Option<OsString>)>);

impl EnvGuard {
    pub(crate) fn set(vars: &[(&'static str, Option<&OsString>)]) -> Self {
        let saved = vars
            .iter()
            .map(|(name, _)| (*name, std::env::var_os(name)))
            .collect();
        for (name, value) in vars {
            match value {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
        Self(saved)
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (name, value) in &self.0 {
            match value {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
    }
}

/// A canonical temporary root with HOME and LOOM_HOME pinned inside it.
struct Fixture {
    _dir: tempfile::TempDir,
    _env: EnvGuard,
    root: PathBuf,
}

impl Fixture {
    /// `None` (the calling test returns) where `/` has no visible owner,
    /// which fails every private-tree walk.
    fn new() -> Option<Self> {
        let test = std::thread::current()
            .name()
            .unwrap_or("agy::home")
            .to_string();
        if crate::process::sandbox_probe::skip_without_directory_owners(&test) {
            return None;
        }
        let dir = private_tempdir();
        let root = dir.path().canonicalize().expect("a canonical temp dir");
        let home = root.join("home").into_os_string();
        let loom = root.join("loom").into_os_string();
        let env = EnvGuard::set(&[("HOME", Some(&home)), ("LOOM_HOME", Some(&loom))]);
        Some(Self {
            _dir: dir,
            _env: env,
            root,
        })
    }

    fn agy(&self) -> PathBuf {
        self.root.join("loom/agy")
    }

    fn login(&self) -> PathBuf {
        self.agy().join("home")
    }

    /// The login home's token directory holding `token` as the token file.
    fn sign_in(&self, token: &str) -> PathBuf {
        let cli = self.login().join(".gemini/antigravity-cli");
        create_dirs(&cli).expect("a login cli directory");
        std::fs::write(cli.join(TOKEN_FILE), token).expect("a fake token");
        cli
    }

    fn create(&self, rules: Option<&str>) -> (String, anyhow::Result<RunHome>) {
        let id = mint_invocation_id().expect("an invocation id");
        let created = RunHome::create(&self.login(), &id, rules);
        (id, created)
    }

    fn run_dir(&self, id: &str) -> PathBuf {
        self.agy().join("runs").join(id)
    }

    fn lease(&self, id: &str) -> PathBuf {
        self.agy().join("leases").join(id)
    }
}

fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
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

fn assert_no_trace(fixture: &Fixture, id: &str) {
    assert!(!exists(&fixture.run_dir(id)), "no run directory is left");
    assert!(!exists(&fixture.lease(id)), "no lease is left");
}

#[test]
#[serial_test::serial]
fn signed_in_needs_a_regular_non_empty_token() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    assert!(!signed_in(&fixture.login()), "a missing login home");
    let cli = fixture.sign_in("");
    assert!(!signed_in(&fixture.login()), "an empty token");
    std::fs::remove_file(cli.join(TOKEN_FILE)).expect("removed");
    let outside = fixture.root.join("outside-token");
    std::fs::write(&outside, "fake-token").expect("a file");
    std::os::unix::fs::symlink(&outside, cli.join(TOKEN_FILE)).expect("a link");
    assert!(!signed_in(&fixture.login()), "a symlinked token");
    std::fs::remove_file(cli.join(TOKEN_FILE)).expect("removed");
    fixture.sign_in("fake-token");
    assert!(signed_in(&fixture.login()), "a real token");
}

/// Replaces `linked` (below the login home) by a symlink to a directory
/// laid out the same way, holding a regular token file.
fn link_ancestor(fixture: &Fixture, linked: &str) {
    let target = fixture.root.join("elsewhere").join(linked);
    let cli_below = Path::new(".gemini/antigravity-cli")
        .strip_prefix(linked)
        .expect("a prefix");
    create_dirs(&target.join(cli_below)).expect("a target directory");
    std::fs::write(target.join(cli_below).join(TOKEN_FILE), "fake-token").expect("a token");
    let link = fixture.login().join(linked);
    create_dirs(link.parent().expect("a parent")).expect("a parent directory");
    std::os::unix::fs::symlink(&target, &link).expect("a link");
}

#[test]
#[serial_test::serial]
fn signed_in_refuses_a_linked_ancestor() {
    for linked in [".gemini", ".gemini/antigravity-cli"] {
        let Some(fixture) = Fixture::new() else {
            return;
        };
        link_ancestor(&fixture, linked);
        assert!(!signed_in(&fixture.login()), "{linked} linked");
    }
}

#[test]
#[serial_test::serial]
fn create_refuses_a_linked_ancestor() {
    for linked in [".gemini", ".gemini/antigravity-cli"] {
        let Some(fixture) = Fixture::new() else {
            return;
        };
        link_ancestor(&fixture, linked);
        let (id, created) = fixture.create(None);
        let error = format!("{:#}", created.expect_err("a linked ancestor is refused"));
        let link = fixture.login().join(linked).display().to_string();
        assert!(
            error.contains(&format!("{link} is a symlink")),
            "{linked}: {error}"
        );
        assert_no_trace(&fixture, &id);
    }
}

#[test]
#[serial_test::serial]
fn create_copies_the_tokens_and_the_rules() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let cli = fixture.sign_in("fake-token");
    let (id, created) = fixture.create(None);
    let run = created.expect("a run home without the session file");
    assert_eq!(run.root(), fixture.run_dir(&id));
    assert_eq!(run.state_dir(), fixture.run_dir(&id).join(".gemini"));
    assert_eq!(run.run_id(), id);
    assert_eq!(names(&run.root().join(".gemini")), ["antigravity-cli"]);
    assert_eq!(
        names(&run.root().join(".gemini/antigravity-cli")),
        [TOKEN_FILE]
    );
    assert!(run.root().join("tmp").is_dir(), "tmp exists");
    assert_eq!(mode(run.root()), 0o700);
    assert_eq!(names(&fixture.lease(&id)), ["owner"]);
    assert_eq!(
        std::fs::read_to_string(fixture.lease(&id).join("owner")).expect("an owner"),
        owner_line()
    );

    std::fs::write(cli.join(SESSION_FILE), "fake-session").expect("a session file");
    let (_, created) = fixture.create(Some("RULES"));
    let run = created.expect("a run home with the session file");
    let copied = run.state_dir().join("antigravity-cli");
    assert_eq!(names(&copied), [TOKEN_FILE, SESSION_FILE]);
    assert_eq!(
        std::fs::read_to_string(copied.join(SESSION_FILE)).expect("a copy"),
        "fake-session"
    );
    assert_eq!(mode(&copied.join(SESSION_FILE)), 0o600);
    assert_eq!(mode(&run.state_dir().join("GEMINI.md")), 0o600);
}

#[test]
#[serial_test::serial]
fn create_refuses_oversized_rules() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.sign_in("fake-token");
    let rules = "r".repeat(24_001);
    let (id, created) = fixture.create(Some(&rules));
    let error = format!("{:#}", created.expect_err("oversized rules"));
    assert!(
        error.contains("24000"),
        "the refusal names the limit: {error}"
    );
    assert_no_trace(&fixture, &id);
    let (_, created) = fixture.create(Some(&"r".repeat(24_000)));
    created.expect("rules at the limit");
}

#[test]
#[serial_test::serial]
fn create_refuses_an_existing_run_id() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.sign_in("fake-token");
    let (id, created) = fixture.create(None);
    let _run = created.expect("a run home");
    let again = RunHome::create(&fixture.login(), &id, None);
    let error = format!("{:#}", again.expect_err("an existing run id"));
    assert!(error.contains("already exists"), "{error}");
    assert!(exists(&fixture.run_dir(&id)), "the first run is untouched");
    assert!(exists(&fixture.lease(&id).join("owner")), "its lease too");
}

#[test]
#[serial_test::serial]
fn create_without_a_login_is_not_signed_in() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let (id, created) = fixture.create(None);
    let error = format!("{:#}", created.expect_err("no login"));
    assert!(error.contains(AGY_NOT_SIGNED_IN), "{error}");
    assert_no_trace(&fixture, &id);
}

#[test]
#[serial_test::serial]
fn a_failure_after_mkdir_leaves_no_trace() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let cli = fixture.login().join(".gemini/antigravity-cli");
    create_dirs(&cli.join(TOKEN_FILE)).expect("a directory in the token's place");
    let (id, created) = fixture.create(Some("RULES"));
    let error = format!("{:#}", created.expect_err("a non-regular token"));
    assert!(error.contains("is not a regular file"), "{error}");
    assert_no_trace(&fixture, &id);
}

#[test]
#[serial_test::serial]
fn remove_twice_is_ok() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.sign_in("fake-token");
    let (id, created) = fixture.create(None);
    let run = created.expect("a run home");
    let twin = RunHome {
        agy_root: run.agy_root.clone(),
        root: run.root.clone(),
        state_dir: run.state_dir.clone(),
        run_id: run.run_id.clone(),
    };
    run.remove().expect("removed");
    assert_no_trace(&fixture, &id);
    twin.remove().expect("already gone is Ok");
}

#[test]
#[serial_test::serial]
fn remove_after_spawn_began_is_refused() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.sign_in("fake-token");
    let (id, created) = fixture.create(None);
    let run = created.expect("a run home");
    run.mark_spawn_begun().expect("a spawn marker");
    let error = format!("{:#}", run.remove().expect_err("spawn began"));
    assert!(error.contains("spawn began"), "{error}");
    assert!(exists(&fixture.run_dir(&id)), "the run directory is kept");
    assert!(
        exists(&fixture.lease(&id).join("spawn")),
        "the lease is kept"
    );
}

#[test]
#[serial_test::serial]
fn finish_removes_only_a_released_run() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.sign_in("fake-token");
    let (kept, created) = fixture.create(None);
    let run = created.expect("a run home");
    run.mark_spawn_begun().expect("a spawn marker");
    let unverified = Quiescence::Unverified("members remain".into());
    assert!(!run.finish(&unverified).expect("kept"), "Unverified keeps");
    assert!(exists(&fixture.run_dir(&kept)), "the run directory is kept");
    assert!(exists(&fixture.lease(&kept)), "the lease is kept");

    let (released, created) = fixture.create(None);
    let run = created.expect("a run home");
    run.mark_spawn_begun().expect("a spawn marker");
    run.record_boundary(&identity(own_namespace_inode(), &current_boot()))
        .expect("an identity");
    assert!(run.finish(&Quiescence::Released).expect("removed"));
    assert_no_trace(&fixture, &released);
}

#[test]
#[serial_test::serial]
fn ensure_agy_roots_creates_only_under_existing_parents() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let (home, user) = (fixture.root.join("home"), fixture.root.join("user"));
    ensure_agy_roots(Some(&home), Some(&user)).expect("nothing to create");
    assert!(!exists(&home), "no parent is created");
    assert!(!exists(&user), "no parent is created");

    create_dirs(&home.join(".loom")).expect("a default loom dir");
    create_dirs(&user.join("agy")).expect("an existing agy dir");
    std::fs::set_permissions(user.join("agy"), std::fs::Permissions::from_mode(0o755))
        .expect("mode 0755");
    ensure_agy_roots(Some(&home), Some(&user)).expect("created");
    assert_eq!(
        mode(&home.join(".loom/agy")),
        0o700,
        "a new agy root is 0700"
    );
    assert_eq!(
        mode(&user.join("agy")),
        0o755,
        "an existing one keeps its mode"
    );
}

// ---- sweep ----

fn current_boot() -> String {
    crate::process::boot_id::os_boot_id().unwrap_or_else(|_| UNKNOWN.to_string())
}

/// This process's pid namespace inode, 0 where there is none.
fn own_namespace_inode() -> u64 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self/ns/pid").map_or(0, |status| status.ino())
}

fn identity(pid_namespace: u64, boot_id: &str) -> BoundaryIdentity {
    BoundaryIdentity {
        supervisor_pid: 1,
        supervisor_start: "1".to_string(),
        boundary_pid: 1,
        pid_namespace,
        boot_id: boot_id.to_string(),
        mac: None,
    }
}

/// An owner line naming this process with its start time shifted by
/// `skew` (non-zero: an owner that is gone), in `pid_namespace`.
fn owner(skew: u64, pid_namespace: &str, boot: &str) -> String {
    let pid = std::process::id();
    let start = crate::process::process_start_time(pid).expect("this process's start");
    format!("{pid} {} {pid_namespace} {boot}", start + skew)
}

/// A lease (owner, optional spawn marker and boundary identity) and its run
/// directory; returns the run id.
fn seed(agy: &Path, owner: &str, spawn: bool, boundary: Option<&BoundaryIdentity>) -> String {
    let id = mint_invocation_id().expect("an invocation id");
    let lease = agy.join("leases").join(&id);
    for dir in [&lease, &agy.join("runs").join(&id)] {
        create_dirs(dir).expect("a directory");
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).expect("0700");
    }
    std::fs::write(lease.join("owner"), owner).expect("an owner");
    if spawn {
        std::fs::write(lease.join("spawn"), "").expect("a spawn marker");
    }
    if let Some(identity) = boundary {
        let json = serde_json::to_vec(identity).expect("json");
        std::fs::write(lease.join("boundary.json"), json).expect("an identity");
    }
    id
}

fn assert_kept(fixture: &Fixture, id: &str) {
    assert!(exists(&fixture.run_dir(id)), "run {id} kept");
    assert!(exists(&fixture.lease(id)), "lease {id} kept");
}

#[test]
#[serial_test::serial]
fn sweep_keeps_a_live_owner() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let id = seed(
        &fixture.agy(),
        &owner(0, &own_pid_namespace(), &current_boot()),
        true,
        None,
    );
    assert_eq!(sweep_runs_in(&fixture.agy()).expect("swept"), 0);
    assert_kept(&fixture, &id);
}

#[test]
#[serial_test::serial]
fn sweep_reclaims_a_reused_pid() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let id = seed(
        &fixture.agy(),
        &owner(1, &own_pid_namespace(), &current_boot()),
        false,
        None,
    );
    assert_eq!(sweep_runs_in(&fixture.agy()).expect("swept"), 1);
    assert_no_trace(&fixture, &id);
}

#[test]
#[serial_test::serial]
fn sweep_keeps_another_namespace() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let id = seed(
        &fixture.agy(),
        &owner(1, "pid:[1]", &current_boot()),
        false,
        None,
    );
    assert_eq!(sweep_runs_in(&fixture.agy()).expect("swept"), 0);
    assert_kept(&fixture, &id);
}

#[test]
#[serial_test::serial]
fn sweep_ignores_a_tampered_run_dir() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let boot = current_boot();
    let id = seed(
        &fixture.agy(),
        &owner(0, &own_pid_namespace(), &boot),
        true,
        None,
    );
    let forged = owner(1, &own_pid_namespace(), &boot);
    std::fs::write(fixture.run_dir(&id).join("owner"), forged).expect("a forged owner");
    assert_eq!(sweep_runs_in(&fixture.agy()).expect("swept"), 0);
    assert_kept(&fixture, &id);
}

/// A run directory with no lease, last modified `age` ago.
fn seed_unleased(fixture: &Fixture, age: Duration) -> String {
    let id = mint_invocation_id().expect("an invocation id");
    create_dirs(&fixture.run_dir(&id)).expect("a run directory");
    let handle = std::fs::File::open(fixture.run_dir(&id)).expect("the run directory");
    handle
        .set_modified(SystemTime::now() - age)
        .expect("an mtime");
    id
}

#[test]
#[serial_test::serial]
fn sweep_handles_marker_loss() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let young = seed_unleased(&fixture, Duration::from_secs(60));
    let old = seed_unleased(&fixture, Duration::from_secs(601));
    assert_eq!(sweep_runs_in(&fixture.agy()).expect("swept"), 1);
    assert!(
        exists(&fixture.run_dir(&young)),
        "a young run directory is kept"
    );
    assert!(!exists(&fixture.run_dir(&old)), "an old one is removed");
}

#[test]
#[serial_test::serial]
fn sweep_keeps_a_partial_spawn() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let id = seed(
        &fixture.agy(),
        &owner(1, &own_pid_namespace(), &current_boot()),
        true,
        None,
    );
    assert_eq!(sweep_runs_in(&fixture.agy()).expect("swept"), 0);
    assert_kept(&fixture, &id);
}

#[test]
#[serial_test::serial]
fn sweep_reclaims_after_a_reboot() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let id = seed(
        &fixture.agy(),
        &owner(1, &own_pid_namespace(), "other-boot"),
        true,
        None,
    );
    assert_eq!(sweep_runs_in(&fixture.agy()).expect("swept"), 1);
    assert_no_trace(&fixture, &id);
}

#[cfg(target_os = "linux")]
#[test]
#[serial_test::serial]
fn sweep_keeps_an_unreleased_boundary() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let boot = current_boot();
    let live = identity(own_namespace_inode(), &boot);
    let id = seed(
        &fixture.agy(),
        &owner(1, &own_pid_namespace(), &boot),
        true,
        Some(&live),
    );
    assert_eq!(sweep_runs_in(&fixture.agy()).expect("swept"), 0);
    assert_kept(&fixture, &id);
}

#[test]
#[serial_test::serial]
fn sweep_reclaims_a_released_boundary() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let boot = current_boot();
    let released = identity(own_namespace_inode(), "other-boot");
    let id = seed(
        &fixture.agy(),
        &owner(1, &own_pid_namespace(), &boot),
        true,
        Some(&released),
    );
    assert_eq!(sweep_runs_in(&fixture.agy()).expect("swept"), 1);
    assert_no_trace(&fixture, &id);
}

#[test]
#[serial_test::serial]
fn sweep_of_a_missing_agy_root_creates_nothing() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    assert_eq!(sweep_runs_in(&fixture.agy()).expect("swept"), 0);
    assert!(!exists(&fixture.root.join("loom")), "nothing is created");
}

/// Clears the search bit of a directory (mode 0600), so an `fstatat` below
/// it fails with `EACCES` while the directory still opens; restores 0700 on
/// drop. `None` as root, whom the mode does not stop.
struct Unsearchable(PathBuf);

impl Unsearchable {
    fn set(dir: &Path) -> Option<Self> {
        if crate::fs::safe_read::effective_uid() == 0 {
            return None;
        }
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o600)).expect("0600");
        Some(Self(dir.to_path_buf()))
    }
}

impl Drop for Unsearchable {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o700));
    }
}

fn age(path: &Path, age: Duration) {
    let handle = std::fs::File::open(path).expect("a directory");
    handle
        .set_modified(SystemTime::now() - age)
        .expect("an mtime");
}

#[test]
#[serial_test::serial]
fn remove_with_an_unknown_spawn_marker_is_refused() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.sign_in("fake-token");
    let (id, created) = fixture.create(None);
    let run = created.expect("a run home");
    let Some(guard) = Unsearchable::set(&fixture.lease(&id)) else {
        return;
    };
    let error = format!("{:#}", run.remove().expect_err("spawn unknown"));
    drop(guard);
    assert!(error.contains("spawn began"), "{error}");
    assert_kept(&fixture, &id);
}

#[test]
#[serial_test::serial]
fn sweep_keeps_a_run_whose_spawn_marker_is_unknown() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let gone = owner(1, &own_pid_namespace(), &current_boot());
    let id = seed(&fixture.agy(), &gone, false, None);
    age(&fixture.lease(&id), Duration::from_secs(700));
    let Some(guard) = Unsearchable::set(&fixture.lease(&id)) else {
        return;
    };
    let swept = sweep_runs_in(&fixture.agy());
    drop(guard);
    assert_eq!(swept.expect("swept"), 0);
    assert_kept(&fixture, &id);
}

#[test]
#[serial_test::serial]
fn sweep_keeps_a_run_whose_lease_is_unknown() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let id = seed_unleased(&fixture, Duration::from_secs(700));
    create_dirs(&fixture.lease(&id)).expect("a lease directory");
    let leases = fixture.agy().join("leases");
    let Some(guard) = Unsearchable::set(&leases) else {
        return;
    };
    let swept = sweep_runs_in(&fixture.agy());
    drop(guard);
    assert_eq!(swept.expect("swept"), 0);
    assert_kept(&fixture, &id);
}

#[test]
#[serial_test::serial]
fn unified_login_seeds_only_the_current_token_and_session() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let cli = fixture.sign_in("legacy");
    std::fs::remove_file(cli.join(TOKEN_FILE)).unwrap();
    std::fs::write(cli.join(SESSION_FILE), "").unwrap();
    assert!(!signed_in(&fixture.login()));
    std::fs::write(cli.join(UNIFIED_TOKEN), "current").unwrap();
    assert!(signed_in(&fixture.login()));
    for legacy in [false, true] {
        if legacy {
            fixture.sign_in("legacy");
        }
        let run = fixture.create(None).1.expect("a unified run");
        let copied = run.state_dir().join("antigravity-cli");
        assert_eq!(names(&copied), [UNIFIED_TOKEN, SESSION_FILE]);
        assert_eq!(mode(&copied.join(UNIFIED_TOKEN)), 0o600);
        assert_eq!(
            std::fs::read(copied.join(UNIFIED_TOKEN)).unwrap(),
            b"current"
        );
    }
    std::fs::remove_file(cli.join(UNIFIED_TOKEN)).unwrap();
    std::os::unix::fs::symlink(TOKEN_FILE, cli.join(UNIFIED_TOKEN)).unwrap();
    assert!(!signed_in(&fixture.login()));
    assert!(fixture.create(None).1.is_err());
}

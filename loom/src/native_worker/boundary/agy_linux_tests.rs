//! The Linux plan of an agy launch: the run's state directory is the only
//! bind below HOME and the only path of the agy root, the executable binds
//! alone, protected worktree names stay read-only, and the agy root is
//! refused as a bind source. Argument lists are built, never launched.
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::linux::{self, Plan};
use super::tests::{argv, bind_sources, canonical_tempdir, host, no_bwrap, position};
use super::{BoundarySpec, HomeKind, PackageKind, ProviderLaunch};
use crate::agy::launch::{AGY_ENV, AGY_PROTECTED};

/// A host HOME holding its own `.gemini` and `.ssh`, an agy root with a
/// login home, this run and another run, a worktree, an agy executable, a
/// launcher and a proxy socket directory.
pub(super) struct AgyFixture {
    _dir: TempDir,
    root: PathBuf,
    home: PathBuf,
    agy: PathBuf,
    run_dir: PathBuf,
    pub(super) w: PathBuf,
}

impl AgyFixture {
    pub(super) fn new() -> Self {
        let (dir, root) = canonical_tempdir();
        let (home, agy) = (root.join("home"), root.join("loom/agy"));
        let run_dir = agy.join("runs/run-a");
        for path in [
            home.join(".gemini"),
            home.join(".ssh"),
            agy.join("home/.gemini/antigravity-cli"),
            agy.join("runs/run-b/.gemini"),
            agy.join("leases/run-a"),
            run_dir.join(".gemini/antigravity-cli"),
            root.join("w"),
            root.join("bin"),
            root.join("proxy"),
        ] {
            std::fs::create_dir_all(path).unwrap();
        }
        executable(&root.join("bin/agy"));
        executable(&root.join("bin/loom"));
        let w = root.join("w");
        Self {
            _dir: dir,
            root,
            home,
            agy,
            run_dir,
            w,
        }
    }

    fn launch(&self, writable: bool) -> ProviderLaunch {
        ProviderLaunch {
            program: self.root.join("bin/agy"),
            args: ["acp", "--dangerously-skip-permissions"]
                .map(OsString::from)
                .into(),
            package: PackageKind::Executable,
            home: HomeKind::Agy {
                run_dir: self.run_dir.clone(),
            },
            extra_env: AGY_ENV
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            protected: AGY_PROTECTED.iter().map(|name| name.to_string()).collect(),
            worktree_writable: writable,
        }
    }

    fn spec(&self, worktree: &Path, writable: bool) -> BoundarySpec {
        BoundarySpec {
            worktree: worktree.to_path_buf(),
            launch: self.launch(writable),
            proxy_socket: self.root.join("proxy/p.sock"),
            loom_program: self.root.join("bin/loom"),
            stage_cache: None,
            invocation: "inv-agy".to_string(),
        }
    }

    fn host(&self) -> Vec<(OsString, OsString)> {
        host(&self.home)
    }

    pub(super) fn argv(&self, writable: bool) -> Vec<OsString> {
        let host = self.host();
        argv(
            &Plan::real(&self.spec(&self.w, writable), &host).unwrap(),
            &host,
        )
    }

    /// The error of building the plan and command over `worktree` and `host`.
    fn refusal(&self, worktree: &Path, host: &[(OsString, OsString)]) -> String {
        let built = Plan::real(&self.spec(worktree, false), host)
            .and_then(|plan| linux::command(&plan, host, 3).map(|_| ()));
        format!("{:#}", built.expect_err("an agy root overlap is refused"))
    }
}

fn executable(path: &Path) {
    std::fs::copy("/bin/true", path).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// `(source, destination)` of every bind before `--`.
fn binds(args: &[OsString]) -> Vec<(PathBuf, PathBuf)> {
    let end = args.iter().position(|arg| arg == "--").unwrap();
    args[..end]
        .windows(3)
        .filter(|triple| triple[0] == "--bind" || triple[0] == "--ro-bind")
        .map(|triple| (triple[1].clone().into(), triple[2].clone().into()))
        .collect()
}

fn ro_bound(args: &[OsString], path: &Path) -> bool {
    position(args, &["--ro-bind".as_ref(), path.as_ref(), path.as_ref()]).is_some()
}

#[test]
fn agy_plan_binds_only_the_run_state_below_home_and_the_agy_root() {
    if no_bwrap("agy_plan_binds_only_the_run_state_below_home_and_the_agy_root") {
        return;
    }
    let fixture = AgyFixture::new();
    let args = fixture.argv(true);
    let (state, target) = (
        fixture.run_dir.join(".gemini"),
        fixture.home.join(".gemini"),
    );
    let into_home: Vec<_> = binds(&args)
        .into_iter()
        .filter(|(source, target)| {
            source.starts_with(&fixture.home) || target.starts_with(&fixture.home)
        })
        .collect();
    assert_eq!(into_home, vec![(state.clone(), target.clone())], "{args:?}");
    let bind = ["--bind".as_ref(), state.as_os_str(), target.as_os_str()];
    assert!(position(&args, &bind).is_some(), "{args:?}");
    for (_, source) in bind_sources(&args) {
        let exposed = source.starts_with(&fixture.agy) && source != state;
        assert!(
            !exposed,
            "{} of the agy root is bound: {args:?}",
            source.display()
        );
    }
    let tail = args.iter().position(|arg| arg == "--").unwrap();
    let program = fixture.root.join("bin/agy");
    let expected: [&OsStr; 3] = [
        program.as_ref(),
        "acp".as_ref(),
        "--dangerously-skip-permissions".as_ref(),
    ];
    assert_eq!(
        position(&args[tail..], &expected),
        Some(args.len() - tail - 3)
    );
}

#[test]
fn agy_executable_binds_alone_and_a_script_is_refused() {
    if no_bwrap("agy_executable_binds_alone_and_a_script_is_refused") {
        return;
    }
    let fixture = AgyFixture::new();
    let args = fixture.argv(true);
    assert!(ro_bound(&args, &fixture.root.join("bin/agy")), "{args:?}");
    let sources = bind_sources(&args);
    assert!(sources
        .iter()
        .all(|(_, source)| *source != fixture.root.join("bin")));
    std::fs::write(fixture.root.join("bin/agy"), "#!/bin/sh\nexit 0\n").unwrap();
    let spec = fixture.spec(&fixture.w, true);
    let error = Plan::real(&spec, &fixture.host())
        .err()
        .expect("a script is refused");
    let error = format!("{error:#}");
    assert!(
        error.contains("agy workers need the native agy executable"),
        "{error}"
    );
    assert!(error.contains("is a script"), "{error}");
}

#[test]
fn agy_protected_entries_bind_read_only_and_claude_is_optional() {
    if no_bwrap("agy_protected_entries_bind_read_only_and_claude_is_optional") {
        return;
    }
    let fixture = AgyFixture::new();
    for name in [".agents", ".gemini"] {
        std::fs::create_dir(fixture.w.join(name)).unwrap();
    }
    let args = fixture.argv(false);
    for name in [".agents", ".gemini"] {
        assert!(ro_bound(&args, &fixture.w.join(name)), "{name}: {args:?}");
    }
    assert!(!fixture.w.join(".claude").exists());
    assert!(!ro_bound(&args, &fixture.w.join(".claude")), "{args:?}");
}

#[test]
fn agy_read_only_launch_binds_the_worktree_read_only() {
    if no_bwrap("agy_read_only_launch_binds_the_worktree_read_only") {
        return;
    }
    let fixture = AgyFixture::new();
    let w = fixture.w.as_os_str();
    let args = fixture.argv(false);
    assert!(
        position(&args, &["--ro-bind".as_ref(), w, w]).is_some(),
        "{args:?}"
    );
    assert!(
        position(&args, &["--bind".as_ref(), w, w]).is_none(),
        "{args:?}"
    );
    let args = fixture.argv(true);
    assert!(
        position(&args, &["--bind".as_ref(), w, w]).is_some(),
        "{args:?}"
    );
}

#[test]
fn agy_environment_carries_agy_env_and_the_host_home() {
    if no_bwrap("agy_environment_carries_agy_env_and_the_host_home") {
        return;
    }
    let fixture = AgyFixture::new();
    let host = fixture.host();
    let plan = Plan::real(&fixture.spec(&fixture.w, true), &host).unwrap();
    let (command, _scratch) = linux::command(&plan, &host, 3).unwrap();
    let env: Vec<(&OsStr, Option<&OsStr>)> = command.get_envs().collect();
    let value = |key: &str| {
        env.iter()
            .rev()
            .find(|(name, _)| *name == key)
            .and_then(|(_, value)| *value)
    };
    for (name, expected) in AGY_ENV {
        assert_eq!(value(name), Some(OsStr::new(expected)), "{name}: {env:?}");
    }
    assert_eq!(value("HOME"), Some(fixture.home.as_os_str()), "{env:?}");
    assert_eq!(
        value("CARGO_HOME"),
        Some(OsStr::new("/loom-cargo")),
        "{env:?}"
    );
}

#[test]
fn agy_cargo_home_is_private_and_outside_home() {
    if no_bwrap("agy_cargo_home_is_private_and_outside_home") {
        return;
    }
    let fixture = AgyFixture::new();
    let registry = fixture.home.join(".cargo/registry");
    std::fs::create_dir_all(&registry).unwrap();
    let args = fixture.argv(true);
    let cargo = binds(&args)
        .into_iter()
        .position(|(source, target)| {
            target == Path::new("/loom-cargo") && !source.starts_with(&fixture.home)
        })
        .expect("a private Cargo home at /loom-cargo");
    let sources = [
        "--ro-bind".as_ref(),
        registry.as_os_str(),
        "/loom-cargo/registry".as_ref(),
    ];
    let over = position(&args, &sources).expect("the host registry read-only over it");
    let mounted = binds(&args)[cargo].0.clone();
    let at = position(&args, &["--bind".as_ref(), mounted.as_ref()]).unwrap();
    assert!(at < over, "{args:?}");
    let home_cargo = fixture.home.join(".cargo");
    assert!(
        binds(&args).iter().all(|(_, target)| *target != home_cargo),
        "{args:?}"
    );
}

#[test]
fn agy_plan_refuses_agy_root_overlap() {
    if no_bwrap("agy_plan_refuses_agy_root_overlap") {
        return;
    }
    let fixture = AgyFixture::new();
    let alias = fixture.root.join("alias");
    std::os::unix::fs::symlink(&fixture.agy, &alias).unwrap();
    let agy = &fixture.agy;
    let worktrees = [
        agy.clone(),
        fixture.root.join("loom"),
        agy.join("home"),
        agy.join("runs/run-b"),
        agy.join("leases"),
        alias.clone(),
    ];
    for worktree in &worktrees {
        let error = fixture.refusal(worktree, &fixture.host());
        assert!(
            error.contains("overlaps the agy root"),
            "{}: {error}",
            worktree.display()
        );
    }
    let read_roots = [
        agy.clone(),
        fixture.root.join("loom"),
        agy.join("home"),
        agy.join("runs/run-b"),
        agy.join("leases"),
        alias,
    ];
    for read_root in &read_roots {
        let mut host = fixture.host();
        host.push(("RUSTUP_HOME".into(), read_root.into()));
        let error = fixture.refusal(&fixture.w, &host);
        assert!(
            error.contains("overlaps the agy root"),
            "{}: {error}",
            read_root.display()
        );
    }
    let disjoint = fixture.root.join("rustup");
    std::fs::create_dir(&disjoint).unwrap();
    let mut host = fixture.host();
    host.push(("RUSTUP_HOME".into(), disjoint.clone().into()));
    let plan = Plan::real(&fixture.spec(&fixture.w, false), &host).unwrap();
    let args = argv(&plan, &host);
    assert!(ro_bound(&args, &disjoint), "{args:?}");
}

#[test]
fn agy_writable_launch_protects_absent_names() {
    if no_bwrap("agy_writable_launch_protects_absent_names") {
        return;
    }
    let fixture = AgyFixture::new();
    let _ = fixture.argv(false);
    for name in AGY_PROTECTED {
        assert!(
            !fixture.w.join(name).exists(),
            "a read-only launch created {name}"
        );
    }
    let codex = super::codex_home_tests::RealFixture::new();
    let codex_entries = || {
        let mut names: Vec<_> = std::fs::read_dir(&codex.w)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        names
    };
    let before = codex_entries();
    let _ = codex.argv();
    assert_eq!(codex_entries(), before, "the Codex plan creates nothing");
    let args = fixture.argv(true);
    for name in AGY_PROTECTED {
        let path = fixture.w.join(name);
        let metadata = std::fs::symlink_metadata(&path).unwrap();
        assert!(metadata.is_dir(), "{name} is a real directory");
        assert!(ro_bound(&args, &path), "{name}: {args:?}");
    }
    let linked = AgyFixture::new();
    std::os::unix::fs::symlink(linked.root.join("home"), linked.w.join(".agents")).unwrap();
    let host = linked.host();
    let built = Plan::real(&linked.spec(&linked.w, true), &host)
        .and_then(|plan| linux::command(&plan, &host, 3).map(|_| ()));
    let error = format!("{:#}", built.expect_err("a symlinked .agents is refused"));
    assert!(error.contains("is a symlink"), "{error}");
}

#[test]
fn agy_writable_launch_keeps_absent_git_and_loom_read_only() {
    if no_bwrap("agy_writable_launch_keeps_absent_git_and_loom_read_only") {
        return;
    }
    let fixture = AgyFixture::new();
    let _ = fixture.argv(false);
    for name in [".git", ".loom"] {
        assert!(
            !fixture.w.join(name).exists(),
            "a read-only launch created {name}"
        );
    }
    let args = fixture.argv(true);
    for name in [".git", ".loom"] {
        let path = fixture.w.join(name);
        let metadata = std::fs::symlink_metadata(&path).unwrap();
        assert!(metadata.is_dir(), "{name} is a real directory");
        assert!(ro_bound(&args, &path), "{name}: {args:?}");
    }
    let linked = AgyFixture::new();
    std::fs::write(linked.w.join(".git"), "gitdir: /elsewhere\n").unwrap();
    let args = linked.argv(true);
    let git = linked.w.join(".git");
    assert!(git.is_file(), "an existing .git file is kept");
    assert!(ro_bound(&args, &git), "{args:?}");
}

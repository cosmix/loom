//! The agy Seatbelt profile, evaluated with the SBPL reader of
//! `seatbelt_profile_contract_tests.rs` (the last matching rule decides, an
//! unmatched operation is denied): an agy worker writes only below its run
//! directory and, when the launch allows it, its worktree; the protected
//! names stay read-only whether or not they exist; the login home, every
//! other run and every lease are neither readable nor writable; validation
//! refuses a spec whose roots would undo those denies. Rendered, never
//! launched.
use std::path::{Path, PathBuf};

use super::super::seatbelt_profile_contract_tests::{permits, rules, Target};
use super::{agy_seatbelt_home, profile, SeatbeltBoundarySpec};
use crate::agy::launch::AGY_PROTECTED;
use crate::native_worker::ids::mint_invocation_id;

const WRITES: [&str; 3] = ["file-write-create", "file-write-data", "file-write-unlink"];
const READ: &str = "file-read-data";

/// A canonical temp root holding an agy root (`loom/agy`) with this run, a
/// sibling run, the login home and a lease, a host `HOME` with the
/// operator's `.gemini`, and a worktree holding only `src`.
struct Layout {
    _dir: tempfile::TempDir,
    root: PathBuf,
    agy: PathBuf,
    run_dir: PathBuf,
    other_run: PathBuf,
    worktree: PathBuf,
}

fn layout() -> Layout {
    let dir = tempfile::tempdir().expect("a temp dir");
    let root = dir.path().canonicalize().expect("a canonical temp dir");
    let agy = root.join("loom/agy");
    let run_dir = agy.join("runs").join(mint_invocation_id().expect("an id"));
    let other_run = agy.join("runs").join(mint_invocation_id().expect("an id"));
    for path in [
        run_dir.join(".gemini/antigravity-cli"),
        run_dir.join("tmp"),
        other_run.join(".gemini"),
        agy.join("home/.gemini/antigravity-cli"),
        agy.join("leases/x"),
        root.join("home/.gemini"),
        root.join("worktree/src"),
    ] {
        std::fs::create_dir_all(&path).expect("a fixture directory");
    }
    Layout {
        _dir: dir,
        worktree: root.join("worktree"),
        root,
        agy,
        run_dir,
        other_run,
    }
}

/// The spec `macos_spec::plan` builds for an agy launch on `layout`, with
/// the whole `loom` directory (which holds the agy root) as a read root.
fn spec(layout: &Layout) -> SeatbeltBoundarySpec {
    let names = [".git", ".loom", ".claude"]
        .into_iter()
        .chain(AGY_PROTECTED);
    let home = Some(layout.root.join("home"));
    SeatbeltBoundarySpec {
        protected: names.map(|name| layout.worktree.join(name)).collect(),
        worktree: layout.worktree.clone(),
        tmp: layout.run_dir.join("tmp"),
        home: agy_seatbelt_home(&layout.run_dir, home.as_deref(), &layout.agy),
        read_roots: vec![layout.root.join("loom"), PathBuf::from("/usr")],
        hidden: vec![layout.worktree.join(".loom/work")],
        proxy_socket: layout.root.join("proxy/p.sock"),
        bridge_port: 40123,
        worktree_writable: true,
    }
}

/// Asserts `op` on every path of `paths` is granted exactly when `granted`.
fn expect(text: &str, ops: &[&str], paths: &[PathBuf], granted: bool) {
    let rules = rules(text);
    for path in paths {
        let path = path.to_string_lossy();
        for op in ops {
            let actual = permits(&rules, op, &Target::File(&path));
            assert_eq!(actual, granted, "{op} on {path}:\n{text}");
        }
    }
}

#[test]
fn agy_writes_reach_only_the_run_directory_and_the_worktree() {
    let layout = layout();
    let text = profile(&spec(&layout)).expect("the agy profile renders");
    let own = [
        layout.run_dir.join(".gemini/x"),
        layout.run_dir.join("tmp/x"),
        layout.worktree.join("src/x"),
        layout.worktree.join("x"),
    ];
    expect(&text, &WRITES, &own, true);
    expect(&text, &[READ], &own, true);
    let never = [
        layout.run_dir.clone(),
        layout.worktree.clone(),
        layout.other_run.join(".gemini/x"),
        layout
            .agy
            .join("home/.gemini/antigravity-cli/antigravity-oauth-token"),
        layout.root.join("home/.gemini/x"),
        layout
            .root
            .join("home/.config/antigravity/credential-user-scope"),
        layout.root.join("loom/x"),
    ];
    expect(&text, &WRITES, &never, false);
}

#[test]
fn a_read_only_worktree_stays_readable_and_unwritable() {
    let layout = layout();
    let mut spec = spec(&layout);
    spec.worktree_writable = false;
    let text = profile(&spec).expect("the agy profile renders");
    let inside = [layout.worktree.join("src/x"), layout.worktree.join("x")];
    expect(&text, &WRITES, &inside, false);
    expect(&text, &[READ], &inside, true);
    expect(&text, &WRITES, &[layout.run_dir.join(".gemini/x")], true);
}

#[test]
fn agy_protected_names_deny_writes_when_absent() {
    let layout = layout();
    for name in [".agents", ".gemini", ".codex"] {
        let absent = layout.worktree.join(name);
        assert!(!absent.exists(), "{} must not exist", absent.display());
    }
    let text = profile(&spec(&layout)).expect("the agy profile renders");
    let protected = [
        layout.worktree.join(".agents/hooks.json"),
        layout.worktree.join(".gemini/x"),
        layout.worktree.join(".codex/config.toml"),
    ];
    expect(&text, &WRITES, &protected, false);
    expect(&text, &WRITES, &[layout.worktree.join("src/x")], true);
}

#[test]
fn agy_profile_denies_leases_and_sibling_runs() {
    let layout = layout();
    let text = profile(&spec(&layout)).expect("the agy profile renders");
    let hidden = [
        layout.agy.join("leases/x/owner"),
        layout.other_run.join(".gemini/x"),
    ];
    let both: Vec<&str> = WRITES.iter().copied().chain([READ]).collect();
    expect(&text, &both, &hidden, false);
    expect(&text, &both, &[layout.run_dir.join(".gemini/x")], true);
}

/// The validation error of `spec`, or `None` when it renders.
fn refusal(spec: &SeatbeltBoundarySpec) -> Option<String> {
    profile(spec).err().map(|error| format!("{error:#}"))
}

#[test]
fn validation_refuses_a_temp_directory_outside_the_run_and_a_missing_state_directory() {
    let layout = layout();
    let mut outside = spec(&layout);
    outside.tmp = layout.root.join("home");
    let why = refusal(&outside).expect("a temp directory outside the run is refused");
    assert!(
        why.contains("does not lie below the run directory"),
        "{why}"
    );
    std::fs::remove_dir_all(layout.run_dir.join(".gemini")).expect("remove .gemini");
    let why = refusal(&spec(&layout)).expect("a run without .gemini is refused");
    assert!(why.contains("agy state directory"), "{why}");
}

/// `spec` with its worktree at `worktree` (created first).
fn with_worktree(layout: &Layout, worktree: &Path) -> SeatbeltBoundarySpec {
    std::fs::create_dir_all(worktree).expect("a worktree");
    let mut spec = spec(layout);
    spec.protected = Vec::new();
    spec.hidden = Vec::new();
    spec.worktree = worktree.to_path_buf();
    spec
}

/// `spec` reading `root` besides `/usr`.
fn with_read_root(layout: &Layout, root: PathBuf) -> SeatbeltBoundarySpec {
    let mut spec = spec(layout);
    spec.read_roots = vec![root, PathBuf::from("/usr")];
    spec
}

#[test]
fn agy_validation_overlap() {
    let layout = layout();
    let alias = layout.root.join("alias");
    std::os::unix::fs::symlink(&layout.agy, &alias).expect("an alias of the agy root");
    let inside = with_worktree(&layout, &layout.agy.join("worktree"));
    assert!(refusal(&inside).is_some(), "a worktree inside the agy root");
    let containing = with_worktree(&layout, &layout.root.join("loom"));
    assert!(
        refusal(&containing).is_some(),
        "a worktree holding the agy root"
    );
    for refused in [
        layout.agy.join("home"),
        layout.other_run.clone(),
        alias.join("home"),
        alias
            .join("runs")
            .join(layout.other_run.file_name().expect("an id")),
    ] {
        let spec = with_read_root(&layout, refused.clone());
        let why = refusal(&spec).unwrap_or_else(|| panic!("{} refused", refused.display()));
        assert!(why.contains("lies inside the denied path"), "{why}");
    }
    for accepted in [
        layout.root.join("loom"),
        layout.root.join("home/.cargo"),
        layout.run_dir.clone(),
    ] {
        let spec = with_read_root(&layout, accepted.clone());
        assert_eq!(refusal(&spec), None, "{} accepted", accepted.display());
    }
}

//! Contracts for the quick read path of `loom map --find-all` and `--outline`:
//! with a persisted graph and a `.loom` the process may not write (a stage
//! session's state), both answer from the persisted graph, patch files changed
//! since it was built in memory, and print nothing on stderr.

#[path = "integration/helpers.rs"]
// only loom_cmd() is used; the shared module serves the integration target
#[allow(dead_code)]
mod helpers;
use crate::helpers::test_support;
use test_support::git_repo::{git, TestRepo};

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::{Builder, TempDir};

const BILLING_RS: &str = "pub struct Ledger {\n    pub items: Vec<u64>,\n}\n\n\
                          pub fn compute_total(ledger: &Ledger) -> u64 {\n    \
                          ledger.items.iter().sum()\n}\n";
const REPORT_PY: &str = "def render_report(total):\n    return str(total)\n";
const FORMAT_TS: &str =
    "export function formatTotal(total: number): string {\n  return `${total}`;\n}\n";
/// Appended to `src/billing.rs` after the graph was built: lines 9-11.
const DISCOUNT_RS: &str = "\npub fn apply_discount(total: u64) -> u64 {\n    total / 2\n}\n";

/// A committed three-language git repository with the `.loom/work` directory
/// that makes loom resolve it as the project.
fn repo() -> TempDir {
    let temp = Builder::new()
        .prefix("loom-map-quick-")
        .tempdir_in(std::env::temp_dir())
        .expect("create scratch repository");
    let root = temp.path();
    TestRepo::builder().no_seed().init_in(root);
    for (path, body) in [
        ("src/billing.rs", BILLING_RS),
        ("tools/report.py", REPORT_PY),
        ("web/format.ts", FORMAT_TS),
    ] {
        let full = root.join(path);
        fs::create_dir_all(full.parent().expect("parent")).expect("create dirs");
        fs::write(&full, body).expect("write fixture file");
    }
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "seed"]);
    test_support::write_main_checkout_identity(root, &root.join(".loom/work"));
    temp
}

fn run_map(root: &Path, args: &[&str]) -> Output {
    helpers::loom_cmd()
        .arg("map")
        .args(args)
        .current_dir(root)
        .output()
        .expect("spawn loom map")
}

/// Build and persist the graph once while the cache is writable.
fn build_graph(root: &Path) {
    let output = run_map(root, &["--find-all", "compute_total"]);
    assert!(
        output.status.success(),
        "building the graph failed: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Every directory under `.loom` made 0555, as a stage session's sandbox
/// denies writes there; restored to 0755 on drop so the TempDir can go.
struct ReadOnlyLoom {
    dirs: Vec<PathBuf>,
}

impl ReadOnlyLoom {
    /// `None` when this environment does not enforce directory modes (root,
    /// some sandboxes): the contract then has nothing to exercise.
    fn lock(root: &Path) -> Option<Self> {
        let mut dirs = Vec::new();
        collect_dirs(&root.join(".loom"), &mut dirs);
        for dir in &dirs {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o555)).expect("chmod 0555");
        }
        let guard = Self { dirs };
        let probe = root.join(".loom/cache/.write-probe");
        if fs::write(&probe, b"x").is_ok() {
            let _ = fs::remove_file(&probe);
            return None;
        }
        Some(guard)
    }
}

impl Drop for ReadOnlyLoom {
    fn drop(&mut self) {
        for dir in &self.dirs {
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o755));
        }
    }
}

fn collect_dirs(dir: &Path, out: &mut Vec<PathBuf>) {
    let meta = fs::symlink_metadata(dir).expect("stat cache directory");
    if !meta.is_dir() {
        return;
    }
    out.push(dir.to_path_buf());
    for entry in fs::read_dir(dir).expect("read cache directory") {
        collect_dirs(&entry.expect("dir entry").path(), out);
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn find_all_answers_from_a_read_only_cache_with_empty_stderr() {
    let repo = repo();
    build_graph(repo.path());
    let Some(_lock) = ReadOnlyLoom::lock(repo.path()) else {
        eprintln!("SKIP: this environment does not enforce 0o555 directory permissions");
        return;
    };
    // A stage session's tree is never clean: an edit elsewhere must not make
    // find-all rebuild the graph or warn about the cache.
    let format_ts = repo.path().join("web/format.ts");
    fs::write(&format_ts, format!("{FORMAT_TS}// edited\n")).expect("edit another file");

    let output = run_map(repo.path(), &["--find-all", "compute_total"]);

    let (stdout, stderr) = (text(&output.stdout), text(&output.stderr));
    assert!(
        output.status.success(),
        "exit {:?}: {stderr}",
        output.status
    );
    assert!(
        stdout
            .lines()
            .any(|l| l.contains("src/billing.rs:5") && l.contains("compute_total")),
        "find-all must print the definition at src/billing.rs:5; stdout: {stdout}"
    );
    assert_eq!(
        stderr, "",
        "the quick path rebuilds nothing and warns about nothing; stdout: {stdout}"
    );
}

#[test]
fn outline_shows_a_function_added_since_the_graph_was_built() {
    let repo = repo();
    build_graph(repo.path());
    let Some(_lock) = ReadOnlyLoom::lock(repo.path()) else {
        eprintln!("SKIP: this environment does not enforce 0o555 directory permissions");
        return;
    };
    let billing = repo.path().join("src/billing.rs");
    fs::write(&billing, format!("{BILLING_RS}{DISCOUNT_RS}")).expect("append function");

    let output = run_map(repo.path(), &["--outline", "src/billing.rs"]);

    let (stdout, stderr) = (text(&output.stdout), text(&output.stderr));
    assert!(
        output.status.success(),
        "exit {:?}: {stderr}",
        output.status
    );
    let row = stdout.lines().find(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        words.starts_with(&["L9-L11", "function", "apply_discount"])
    });
    assert!(
        row.is_some(),
        "the outline must list the uncommitted apply_discount at L9-L11; stdout: {stdout}"
    );
    assert_eq!(stderr, "", "the quick path prints nothing on stderr");
}

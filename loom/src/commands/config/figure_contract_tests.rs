//! Contract `list-shows-the-waiting-figure`: `loom config --list` shows the waiting figure of
//! `ceilings.check_commands` on that row only, and `loom config -k ceilings.check_commands` still
//! prints the bare value. Proves the figure seeded from the project's archived plans reaches the
//! list row, and that no other row carries it.

use std::path::{Path, PathBuf};

use super::*;
use crate::plan_stats::waits::contract_tests::seed_surface_plans;

/// Restores the process's working directory when dropped.
struct CwdGuard(PathBuf);

impl CwdGuard {
    fn enter(dir: &Path) -> CwdGuard {
        let previous = std::env::current_dir().expect("current directory");
        std::env::set_current_dir(dir).expect("enter the project");
        CwdGuard(previous)
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.0);
    }
}

fn project_with_workspace() -> tempfile::TempDir {
    let repo = crate::test_git::TestRepo::new().into_temp_dir();
    let work = repo.path().join(".loom/work");
    std::fs::create_dir_all(&work).expect("create .loom/work");
    std::fs::write(work.join("config.toml"), "").expect("write the project file");
    repo
}

/// The line of `out` whose first whitespace token is `key`.
fn row<'a>(out: &'a str, key: &str) -> &'a str {
    out.lines()
        .find(|line| line.split_whitespace().next() == Some(key))
        .unwrap_or_else(|| panic!("no `{key}` row in:\n{out}"))
}

#[test]
#[serial_test::serial]
fn list_shows_the_waiting_figure() {
    let home = tempfile::tempdir().expect("home");
    let _redirect = crate::user_config::redirect_user_config(home.path().join("config.toml"));
    let repo = project_with_workspace();
    let line = seed_surface_plans(home.path(), repo.path());
    let _cwd = CwdGuard::enter(repo.path());

    let out = list().expect("--list");

    let check = row(&out, "ceilings.check_commands");
    assert!(
        check.ends_with(&line),
        "the check_commands row should end with {line:?}; row: {check:?}"
    );
    assert_eq!(
        check.split_whitespace().nth(1),
        Some("4"),
        "the check_commands row should show the bare value 4; row: {check:?}"
    );
    let waited = out.lines().filter(|text| text.contains("waited")).count();
    assert_eq!(
        waited, 1,
        "exactly one row should carry the waiting figure; output:\n{out}"
    );
    let update = row(&out, "update.check");
    assert!(
        !update.contains("waited"),
        "the update.check row should not carry the waiting figure; row: {update:?}"
    );
    assert_eq!(
        print_key("ceilings.check_commands").expect("-k read"),
        "4\n",
        "`-k` should print the bare value without the figure"
    );
}

//! Contract `config-cli-project-scope`: `loom config -k <key> <value> --project` writes the
//! project's `.loom/work/config.toml` `[planning]` table, and reads without `--project` resolve
//! the project file over the user file.

use std::path::{Path, PathBuf};

use super::*;
use crate::test_git::TestRepo;
use crate::user_config::redirect_user_config;

const USER_TEXT: &str = "[plan]\nclaude_turns = 3\n";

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
    let repo = TestRepo::new().into_temp_dir();
    let work = repo.path().join(".loom/work");
    std::fs::create_dir_all(&work).expect("create .loom/work");
    std::fs::write(work.join("config.toml"), "").expect("write the project file");
    repo
}

fn project_table(repo: &Path) -> toml::Table {
    let text = std::fs::read_to_string(repo.join(".loom/work/config.toml"))
        .expect("read the project file");
    toml::from_str::<toml::Table>(&text)
        .unwrap_or_else(|error| panic!("project file is TOML: {error}\n{text}"))
}

fn assert_project_file_holds_six(repo: &Path) {
    let table = project_table(repo);
    let planning = table
        .get("planning")
        .and_then(toml::Value::as_table)
        .unwrap_or_else(|| panic!("no [planning] table in the project file: {table:?}"));
    assert_eq!(
        planning
            .get("claude_turns")
            .and_then(toml::Value::as_integer),
        Some(6),
        "[planning] claude_turns: {table:?}"
    );
    let plan_turns = table
        .get("plan")
        .and_then(toml::Value::as_table)
        .and_then(|plan| plan.get("claude_turns"));
    assert!(
        plan_turns.is_none(),
        "a [plan] claude_turns in the project file: {table:?}"
    );
}

fn assert_list_names_project(out: &str) {
    let row = out
        .lines()
        .find(|line| line.split_whitespace().next() == Some("plan.claude_turns"))
        .unwrap_or_else(|| panic!("no plan.claude_turns row in --list:\n{out}"));
    let value = row.split_whitespace().nth(1);
    assert_eq!(value, Some("6"), "--list value: {row}");
    assert!(
        row.contains("project"),
        "--list names the project file: {row}"
    );
    assert!(
        row.contains(".loom/work/config.toml"),
        "--list names the project file: {row}"
    );
}

#[test]
#[serial_test::serial]
fn config_cli_project_scope() {
    let home = tempfile::tempdir().expect("user directory");
    let user_path = home.path().join("config.toml");
    std::fs::write(&user_path, USER_TEXT).expect("write the user file");
    let _redirect = redirect_user_config(user_path.clone());
    let repo = project_with_workspace();
    let _cwd = CwdGuard::enter(repo.path());

    execute(ConfigArgs {
        key: Some("plan.claude_turns".into()),
        value: Some("6".into()),
        list: false,
        print: false,
        project: true,
    })
    .expect("loom config -k plan.claude_turns 6 --project");

    assert_project_file_holds_six(repo.path());
    let user_after = std::fs::read_to_string(&user_path).expect("read the user file");
    assert_eq!(
        user_after, USER_TEXT,
        "--project left the user file untouched"
    );

    assert_eq!(print_key("plan.claude_turns").expect("-k read"), "6\n");
    assert_list_names_project(&list().expect("--list"));
}

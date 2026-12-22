//! Tests of the contract denies.

use super::{deny_contract_paths, ContractPaths, SessionDenies};
use anyhow::Result;
use std::path::Path;
use tempfile::TempDir;

/// A worktree holding `present`, each an empty file.
fn worktree(present: &[&str]) -> TempDir {
    let temp = TempDir::new().unwrap();
    for file in present {
        let path = temp.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }
    temp
}

fn denies(
    worktree: &Path,
    working_dir: &str,
    files: &[&str],
    harness: &[&str],
) -> Result<SessionDenies> {
    let owned = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut denies = SessionDenies::default();
    deny_contract_paths(
        &mut denies,
        worktree,
        &ContractPaths {
            working_dir,
            contract_files: &owned(files),
            harness: &owned(harness),
        },
    )?;
    denies.edit.sort();
    denies.deny_write.sort();
    Ok(denies)
}

fn absolute(worktree: &Path, paths: &[&str]) -> Vec<String> {
    let absolute = |path: &&str| worktree.join(path).display().to_string();
    paths.iter().map(absolute).collect()
}

fn edit_rules(worktree: &Path, patterns: &[&str]) -> Vec<String> {
    let paths = absolute(worktree, patterns);
    paths.iter().map(|path| format!("Edit(/{path})")).collect()
}

const FILES: [&str; 2] = ["tests/orders_contract.rs", "tests/test_orders.py"];

#[test]
fn stage_session_denies_contract_paths() {
    let temp = worktree(&FILES);
    let denies = denies(temp.path(), ".", &FILES, &[]).unwrap();
    assert_eq!(denies.edit, edit_rules(temp.path(), &FILES));
    assert_eq!(denies.deny_write, absolute(temp.path(), &FILES));
}

#[test]
fn a_missing_contract_path_gets_an_edit_rule_and_no_deny_write() {
    let temp = worktree(&[]);
    let denies = denies(temp.path(), ".", &FILES, &["tests/fixtures/**"]).unwrap();
    let expected = ["tests/fixtures/**", FILES[0], FILES[1]];
    assert_eq!(denies.edit, edit_rules(temp.path(), &expected));
    assert!(denies.deny_write.is_empty(), "{denies:?}");
}

#[test]
fn a_contract_file_beneath_a_denied_harness_directory_gets_no_second_deny_write() {
    let file = "tests/contracts/test_orders.py";
    let temp = worktree(&[file]);
    let denies = denies(temp.path(), ".", &[file], &["tests/contracts/**"]).unwrap();
    let expected = ["tests/contracts/**", file];
    assert_eq!(denies.edit, edit_rules(temp.path(), &expected));
    let held = absolute(temp.path(), &["tests/contracts"]);
    assert_eq!(denies.deny_write, held);
}

#[test]
fn nested_harness_directories_give_one_deny_write_whatever_their_order() {
    let temp = worktree(&["tests/fixtures/deep/a.json"]);
    let harness = ["tests/fixtures/deep/**", "tests/fixtures/**"];
    let denies = denies(temp.path(), ".", &[], &harness).unwrap();
    assert_eq!(denies.edit.len(), 2, "{denies:?}");
    let held = absolute(temp.path(), &["tests/fixtures"]);
    assert_eq!(denies.deny_write, held);
}

#[test]
fn a_harness_directory_glob_is_denied_as_a_directory() {
    let temp = worktree(&["tests/fixtures/orders.json"]);
    let denies = denies(temp.path(), ".", &[], &["tests/fixtures/**"]).unwrap();
    assert_eq!(denies.edit, edit_rules(temp.path(), &["tests/fixtures/**"]));
    let held = absolute(temp.path(), &["tests/fixtures"]);
    assert_eq!(denies.deny_write, held);
}

/// `**` alone names the whole working directory, which the session must write.
#[test]
fn a_harness_glob_with_an_inner_wildcard_is_left_out_and_the_spawn_succeeds() {
    let temp = worktree(&["tests/a/fixtures/orders.json"]);
    let harness = ["tests/**/fixtures/*.json", "tests/*.json", "**", "./**"];
    let denies = denies(temp.path(), ".", &[], &harness).unwrap();
    assert_eq!(denies, SessionDenies::default());
}

#[test]
fn a_working_dir_prefixes_the_denied_path() {
    let temp = worktree(&["pkg/tests/test_a.py", "tests/test_a.py"]);
    let denies = denies(temp.path(), "pkg", &["./tests/test_a.py"], &[]).unwrap();
    let expected = ["pkg/tests/test_a.py"];
    assert_eq!(denies.edit, edit_rules(temp.path(), &expected));
    assert_eq!(denies.deny_write, absolute(temp.path(), &expected));
}

#[test]
fn a_contract_path_leaving_the_worktree_refuses_the_spawn() {
    let temp = worktree(&[]);
    for path in ["../x", "/etc/x", "tests/../../x", ""] {
        assert!(denies(temp.path(), ".", &[path], &[]).is_err(), "{path}");
        assert!(denies(temp.path(), ".", &[], &[path]).is_err(), "{path}");
    }
    for dir in ["..", "/etc"] {
        assert!(denies(temp.path(), dir, &["x"], &[]).is_err(), "{dir}");
    }
}

#[test]
fn a_refused_contract_path_is_named_without_its_control_characters() {
    let temp = worktree(&[]);
    for path in ["../\u{1b}[2Jx", "tests/../\u{1b}*.py"] {
        let error = denies(temp.path(), ".", &[path], &[]).unwrap_err();
        let text = format!("{error:#}");
        assert!(!text.contains(char::is_control), "{text:?}");
        assert!(text.contains(&path.replace('\u{1b}', "")), "{text:?}");
    }
}

/// Next.js routes: plan validation, the freeze and the commit guard read these
/// as plain paths, and no rule can name them.
#[test]
fn a_path_no_rule_can_name_is_left_out_and_the_spawn_succeeds() {
    let file = "app/[id]/page.test.ts";
    let temp = worktree(&[file, "tests/a.py"]);
    let harness = ["app/{a,b}.ts", "what?/**"];
    let found = denies(temp.path(), ".", &[file, "tests/a.py"], &harness).unwrap();
    assert_eq!(found.edit, edit_rules(temp.path(), &["tests/a.py"]));
    assert_eq!(found.deny_write, absolute(temp.path(), &["tests/a.py"]));
}

#[test]
fn a_working_dir_no_rule_can_name_gives_no_denies() {
    let temp = worktree(&["apps/[tenant]/tests/a.py"]);
    let found = denies(
        temp.path(),
        "apps/[tenant]",
        &["tests/a.py"],
        &["tests/**", "conftest.py"],
    );
    assert_eq!(found.unwrap(), SessionDenies::default());
    assert!(denies(temp.path(), "apps/[tenant]", &["../x"], &[]).is_err());
}

#[test]
fn a_harness_entry_naming_the_whole_worktree_is_left_out() {
    let temp = worktree(&[]);
    for entry in [".", "./"] {
        let found = denies(temp.path(), ".", &[], &[entry]).unwrap();
        assert_eq!(found, SessionDenies::default(), "{entry}");
    }
}

#[test]
fn no_deny_write_lies_beneath_another() {
    let temp = worktree(&["tests/support/a.py", "tests/test_a.py"]);
    for harness in [
        ["tests/support/**", "tests/"],
        ["tests/", "tests/support/**"],
    ] {
        let found = denies(temp.path(), ".", &["tests/test_a.py"], &harness).unwrap();
        let held = absolute(temp.path(), &["tests"]);
        assert_eq!(found.deny_write, held, "{harness:?}");
        assert_eq!(found.edit.len(), 3, "{found:?}");
    }
}

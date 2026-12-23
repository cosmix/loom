//! Contract of stage admission: `loom config` lists, sets and reads each key of
//! `[ceilings]` on its own, and prints the waiting figures beside them.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::*;
use crate::plan_stats::waits::contract_tests::seed_plan;
use crate::user_config::redirect_user_config;

/// Each field with its default, a user value and a project value.
const FIELDS: [(&str, u32, u32, u32); 5] = [
    ("claude_workers", 0, 3, 13),
    ("codex_workers", 0, 4, 14),
    ("agy_workers", 0, 5, 15),
    ("max_parallel", 6, 7, 17),
    ("shift_percent", 75, 60, 61),
];
const CODEX_LINE: &str = "ready codex workers waited 40 s behind a limit after a throttle \
    (waits: 2) and 0 s behind the ceiling (waits: 0), runs: 1";
const SHIFT_LINE: &str = "units shifted (runs: 1): 5 from claude on quota headroom";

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

/// Archive one record of the project at `root` with Codex waits and Claude shifts.
fn publish_waits(home: &Path, root: &Path) {
    let project = crate::planning::runtime::project_name(root).expect("project name");
    seed_plan(home, &project, 1, 0, 1);
    let archive = std::fs::read_dir(home.join("stats/plans"))
        .expect("list the archive")
        .map(|file| file.expect("archive entry").path())
        .next()
        .expect("the archived record");
    let bytes = std::fs::read(&archive).expect("read the record");
    let mut record: Value = serde_json::from_slice(&bytes).expect("the record is JSON");
    let provider = |waited: Value, shifted: u64| {
        json!({
            "behind_limit": waited,
            "behind_ceiling": {"secs": 0, "count": 0},
            "shifted_leading": shifted,
            "shifted_no_room": 0,
            "shifted_unavailable": 0,
        })
    };
    record["waits"] = json!({
        "stages": {"secs": 90, "count": 4},
        "claude": provider(json!({"secs": 11, "count": 1}), 5),
        "codex": provider(json!({"secs": 40, "count": 2}), 0),
        "agy": provider(json!({"secs": 13, "count": 3}), 0),
    });
    std::fs::write(&archive, record.to_string()).expect("write the record");
}

fn set(field: &str, value: u32, project: bool) {
    execute(ConfigArgs {
        key: Some(format!("ceilings.{field}")),
        value: Some(value.to_string()),
        list: false,
        print: false,
        project,
    })
    .unwrap_or_else(|error| panic!("set ceilings.{field}, project {project}: {error:#}"));
}

/// The `[ceilings]` table of a configuration file, by field name.
fn ceilings_in(file: &Path) -> Vec<(String, i64)> {
    let text = std::fs::read_to_string(file).expect("read the configuration file");
    let table: toml::Table = toml::from_str(&text).expect("the file is TOML");
    let mut fields: Vec<(String, i64)> = table["ceilings"]
        .as_table()
        .expect("a [ceilings] table")
        .iter()
        .map(|(field, value)| (field.clone(), value.as_integer().expect("an integer")))
        .collect();
    fields.sort();
    fields
}

/// What `ceilings_in` gives for a file that holds `pick` of every field.
fn expected(pick: fn(&(&str, u32, u32, u32)) -> u32) -> Vec<(String, i64)> {
    let mut fields: Vec<(String, i64)> = FIELDS
        .iter()
        .map(|row| (row.0.to_owned(), i64::from(pick(row))))
        .collect();
    fields.sort();
    fields
}

/// The line of `--list` for one field.
fn row(out: &str, field: &str) -> String {
    let key = format!("ceilings.{field}");
    out.lines()
        .find(|line| line.split_whitespace().next() == Some(key.as_str()))
        .unwrap_or_else(|| panic!("no {key} row in:\n{out}"))
        .to_owned()
}

/// Every field reads back as `pick` of its row, by `-k` and in `--list`.
fn assert_reads(pick: fn(&(&str, u32, u32, u32)) -> u32) {
    let out = list().expect("--list");
    for field in &FIELDS {
        let value = pick(field).to_string();
        let read = print_key(&format!("ceilings.{}", field.0)).expect("-k read");
        assert_eq!(read, format!("{value}\n"), "ceilings.{}", field.0);
        let listed = row(&out, field.0);
        assert_eq!(listed.split_whitespace().nth(1), Some(value.as_str()));
    }
}

#[test]
#[serial_test::serial]
fn ceilings_keys_on_the_cli() {
    let home = tempfile::tempdir().expect("home");
    let user_file = home.path().join("config.toml");
    let _redirect = redirect_user_config(user_file.clone());
    let repo = project_with_workspace();
    let project_file = repo.path().join(".loom/work/config.toml");
    let _cwd = CwdGuard::enter(repo.path());
    assert_reads(|field| field.1);

    for (field, _, user, _) in FIELDS {
        set(field, user, false);
    }
    assert_reads(|field| field.2);
    assert_eq!(ceilings_in(&user_file), expected(|field| field.2));
    let project_text = std::fs::read_to_string(&project_file).expect("project file");
    assert_eq!(project_text, "", "a user write left the project file alone");

    for (field, _, _, project) in FIELDS {
        set(field, project, true);
    }
    assert_reads(|field| field.3);
    assert_eq!(ceilings_in(&project_file), expected(|field| field.3));
    assert_eq!(ceilings_in(&user_file), expected(|field| field.2));

    publish_waits(home.path(), repo.path());
    let out = list().expect("--list");
    let codex = row(&out, "codex_workers");
    assert!(codex.ends_with(CODEX_LINE), "{codex}");
    let shift = row(&out, "shift_percent");
    assert!(shift.ends_with(SHIFT_LINE), "{shift}");
}

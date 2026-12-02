use std::path::Path;

use serde_json::{json, Value};

use crate::hooks::guard::block_ledger::{record, Row};
use crate::hooks::guard::context::Context;

fn row(subject: &str) -> Row<'_> {
    Row {
        guard: "g",
        rule: "r",
        tool: "Bash",
        subject,
    }
}

fn record_in(work: &str, stage: &str, subject: &str) {
    let ctx = Context::for_test(
        &[
            ("LOOM_WORK_DIR", work),
            ("LOOM_STAGE_ID", stage),
            ("LOOM_SESSION_ID", "sess"),
        ],
        json!({"tool_name": "Bash"}),
    );
    record(&ctx, &row(subject));
}

fn rows(file: &Path) -> Vec<Value> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).expect("json row"))
        .collect()
}

#[test]
fn a_row_has_the_shell_key_order_and_a_utc_second_stamp() {
    let dir = tempfile::tempdir().expect("temp dir");
    record_in(dir.path().to_str().expect("utf-8"), "s1", "cmd");
    let file = dir.path().join("heartbeat/s1.blocks.jsonl");
    let text = std::fs::read_to_string(&file).expect("ledger written");
    assert!(text.starts_with("{\"ts\":\""), "{text}");
    assert!(text.ends_with(",\"stage\":\"s1\",\"session\":\"sess\",\"role\":\"main\",\"guard\":\"g\",\"rule\":\"r\",\"tool\":\"Bash\",\"subject\":\"cmd\"}\n"), "{text}");
    let ts = rows(&file)[0]["ts"].as_str().expect("ts").to_string();
    assert!(
        chrono::DateTime::parse_from_rfc3339(&ts).is_ok() && ts.ends_with('Z'),
        "{ts}"
    );
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&file).expect("meta").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn the_subject_is_cut_on_a_character_boundary() {
    let dir = tempfile::tempdir().expect("temp dir");
    let subject = format!("{}é", "a".repeat(299));
    record_in(dir.path().to_str().expect("utf-8"), "s1", &subject);
    let rows = rows(&dir.path().join("heartbeat/s1.blocks.jsonl"));
    assert_eq!(rows[0]["subject"].as_str(), Some("a".repeat(299).as_str()));
}

#[test]
fn unsafe_places_write_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    let work = dir.path().to_str().expect("utf-8");
    record_in(work, "../escape", "x");
    record_in("relative/work", "s1", "x");
    assert!(!dir
        .path()
        .join("heartbeat")
        .join("../escape.blocks.jsonl")
        .exists());

    let target = dir.path().join("target.jsonl");
    std::fs::create_dir_all(dir.path().join("heartbeat")).expect("heartbeat");
    std::os::unix::fs::symlink(&target, dir.path().join("heartbeat/link.blocks.jsonl"))
        .expect("symlink");
    record_in(work, "link", "x");
    assert!(!target.exists(), "a symlinked ledger is never followed");

    let big = dir.path().join("heartbeat/big.blocks.jsonl");
    std::fs::write(&big, vec![b'x'; 4 * 1024 * 1024 + 1]).expect("big ledger");
    record_in(work, "big", "x");
    assert_eq!(
        std::fs::metadata(&big).expect("meta").len(),
        4 * 1024 * 1024 + 1
    );
}

#[test]
fn a_symlinked_heartbeat_directory_writes_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).expect("dir");
    let work = dir.path().join("work");
    std::fs::create_dir(&work).expect("work");
    std::os::unix::fs::symlink(&elsewhere, work.join("heartbeat")).expect("symlink");
    record_in(work.to_str().expect("utf-8"), "s1", "x");
    assert!(!elsewhere.join("s1.blocks.jsonl").exists());
}

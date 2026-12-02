use std::os::unix::fs::PermissionsExt;

use serde_json::json;

use crate::hooks::guard::context::Context;
use crate::hooks::guard::session_ledger::{
    append, count, ledger_file, ledger_file_for, sanitize_id, MAX_ROWS,
};

#[test]
fn ids_that_could_escape_become_main() {
    assert_eq!(sanitize_id("agent-1.x_y"), "agent-1.x_y");
    for raw in ["", ".", "..", "../x", "_shared", "a/b", "a b"] {
        assert_eq!(sanitize_id(raw), "main", "{raw:?}");
    }
}

#[test]
fn a_stage_session_keeps_ledgers_under_the_work_dir() {
    let dir = tempfile::tempdir().expect("temp dir");
    let work = dir.path().to_str().expect("utf-8");
    let env = [
        ("LOOM_WORK_DIR", work),
        ("LOOM_SESSION_ID", "sess"),
        ("LOOM_STAGE_ID", "st"),
    ];
    let ctx = Context::for_test(
        &env,
        json!({"tool_name": "Bash", "agent_id": "a1", "session_id": "p"}),
    );
    assert_eq!(
        ledger_file(&ctx, "polls"),
        dir.path().join("hooks/polls/sess/a1.tsv")
    );
    assert_eq!(
        ledger_file_for(&ctx, "reads", "../x"),
        dir.path().join("hooks/reads/sess/main.tsv")
    );
}

#[test]
fn any_other_session_keeps_ledgers_under_tmpdir() {
    let ctx = Context::for_test(
        &[("TMPDIR", "/t")],
        json!({"tool_name": "Bash", "session_id": "p"}),
    );
    assert_eq!(
        ledger_file(&ctx, "polls"),
        std::path::Path::new("/t/loom-polls/p/main.tsv")
    );
    let bare = Context::for_test(&[], json!({"tool_name": "Bash"}));
    assert_eq!(
        ledger_file(&bare, "reads"),
        std::path::Path::new("/tmp/loom-reads/unknown/main.tsv")
    );
}

#[test]
fn append_writes_tab_rows_with_a_stamp_and_counts_by_first_column() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("kind/sess/main.tsv");
    append(&file, &["key\tone", "two\nlines"]);
    append(&file, &["key", "x"]);
    append(&file, &["other", "x"]);
    let text = std::fs::read_to_string(&file).expect("ledger");
    let first: Vec<&str> = text.lines().next().expect("row").split('\t').collect();
    assert_eq!(&first[..2], ["keyone", "twolines"]);
    assert!(
        first[2].ends_with(".000Z") && first[2].len() == 24,
        "{}",
        first[2]
    );
    assert_eq!(
        (
            count(&file, "key"),
            count(&file, "keyone"),
            count(&file, "nope")
        ),
        (1, 1, 0)
    );
    let mode =
        |p: &std::path::Path| std::fs::metadata(p).expect("meta").permissions().mode() & 0o777;
    assert_eq!(
        (mode(&file), mode(file.parent().expect("dir"))),
        (0o600, 0o700)
    );
    assert_eq!(count(&dir.path().join("absent.tsv"), "key"), 0);
}

#[test]
fn append_keeps_the_newest_rows() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("k/s/main.tsv");
    for i in 0..MAX_ROWS + 5 {
        append(&file, &[&i.to_string()]);
    }
    let text = std::fs::read_to_string(&file).expect("ledger");
    assert_eq!(text.lines().count(), MAX_ROWS);
    assert_eq!(count(&file, "4"), 0);
    assert_eq!(count(&file, "5"), 1);
}

#[test]
fn append_refuses_symlinks() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("target");
    std::fs::create_dir(&target).expect("target");
    std::fs::create_dir(dir.path().join("k")).expect("k");
    std::os::unix::fs::symlink(&target, dir.path().join("k/s")).expect("dir link");
    append(&dir.path().join("k/s/main.tsv"), &["x"]);
    assert!(!target.join("main.tsv").exists());

    std::fs::create_dir_all(dir.path().join("k2/s")).expect("dir");
    let victim = dir.path().join("victim");
    std::os::unix::fs::symlink(&victim, dir.path().join("k2/s/main.tsv")).expect("file link");
    append(&dir.path().join("k2/s/main.tsv"), &["x"]);
    assert!(!victim.exists());
}

#[test]
fn a_planted_fifo_neither_blocks_nor_takes_a_row() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("k/s/main.tsv");
    std::fs::create_dir_all(file.parent().expect("dir")).expect("ledger dir");
    let made = std::process::Command::new("mkfifo")
        .arg(&file)
        .status()
        .expect("mkfifo");
    assert!(made.success());
    append(&file, &["key"]);
    assert_eq!(count(&file, "key"), 0);
}

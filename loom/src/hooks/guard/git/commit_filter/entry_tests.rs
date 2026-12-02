use std::fs;
use std::io::Cursor;

use serde_json::{json, Value};

use crate::hooks::guard::entry;

use super::tests::SESSION;
use super::NO_GIT_COMMIT;

#[test]
fn registered_entry_reports_the_rule_and_appends_one_ledger_row() {
    let work = tempfile::tempdir().unwrap();
    let env = |key: &str| match key {
        "LOOM_WORK_DIR" => Some(work.path().to_str().unwrap().to_owned()),
        _ => SESSION
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| (*value).to_owned()),
    };
    let command = "GIT_AUTHOR_NAME=Example git commit -qm x";
    let payload = json!({"tool_name": "Bash", "tool_input": {"command": command}}).to_string();
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(
        entry::run(
            "commit-filter",
            Cursor::new(payload.into_bytes()),
            &env,
            &mut out,
            &mut err,
        ),
        2
    );
    assert!(out.is_empty());
    assert_eq!(
        String::from_utf8(err).unwrap(),
        format!("[commit-filter/no-git-commit]{NO_GIT_COMMIT}")
    );
    let ledger = fs::read_to_string(work.path().join("heartbeat/s1.blocks.jsonl")).unwrap();
    let row: Value = serde_json::from_str(&ledger).unwrap();
    for (field, expected) in [
        ("guard", "commit-filter"),
        ("rule", "no-git-commit"),
        ("tool", "Bash"),
        ("subject", command),
        ("role", "main"),
        ("stage", "s1"),
        ("session", "sess"),
    ] {
        assert_eq!(row[field], expected, "{field}");
    }
}

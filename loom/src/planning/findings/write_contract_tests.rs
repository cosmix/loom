//! Contracts `writers-are-all-or-nothing` and `sort-result-applies-once`: the locked ledger
//! writers of common.md D11 write every id or none, and a sort result is consumed once.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;
use tempfile::TempDir;

use super::apply::SubmittedBatch;
use super::write::{add_entry, apply_result_file, set_statuses};
use super::{parse, Finding, FindingStatus, Importance};

const LEDGER: &str = "doc/plans/alpha/findings.md";

/// A temporary project holding `src/a.rs` and a ledger of open entries `F-1` to `F-<count>`.
fn project(count: usize) -> (TempDir, PathBuf, String) {
    let temp = TempDir::new().unwrap();
    let root = temp.path().to_path_buf();
    fs::create_dir_all(root.join("doc/plans/alpha")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/a.rs"), "fn a() {}\n").unwrap();
    let mut text = String::from("# Findings\n");
    for n in 1..=count {
        text.push_str(&format!(
            "\n## F-{n} Entry {n}\n\nWhere: src/a.rs\nStatus: open\n\nText of entry {n}.\n"
        ));
    }
    fs::write(root.join(LEDGER), &text).unwrap();
    (temp, root, text)
}

fn read(root: &Path) -> String {
    fs::read_to_string(root.join(LEDGER)).unwrap()
}

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn find<'a>(findings: &'a [Finding], id: &str) -> &'a Finding {
    let found = findings.iter().find(|f| f.id == id);
    found.unwrap_or_else(|| panic!("no entry {id}"))
}

#[test]
fn writers_are_all_or_nothing() {
    let (_temp, root, text) = project(2);
    let chat = "claude (chat)";
    let dropped = FindingStatus::Dropped("x".into());
    assert!(set_statuses(&root, "alpha", &ids(&["F-1", "F-99"]), &dropped, chat).is_err());
    assert_eq!(read(&root), text, "a refused request wrote the ledger");

    let closed = FindingStatus::Closed("spec changed, section 3".into());
    set_statuses(&root, "alpha", &ids(&["F-1", "F-2"]), &closed, chat).unwrap();
    let ledger = parse(&read(&root));
    for id in ["F-1", "F-2"] {
        let finding = find(&ledger.findings, id);
        assert_eq!(finding.status, closed, "{id}");
        assert_eq!(finding.decided_by.as_deref(), Some(chat), "{id}");
    }

    let text = "Login drops the session";
    let added = add_entry(
        &root,
        "alpha",
        text,
        Some("src/auth.ts:4"),
        Importance::High,
        chat,
    );
    assert_eq!(added.unwrap(), "F-3");
    let ledger = parse(&read(&root));
    let entry = find(&ledger.findings, "F-3");
    assert_eq!(entry.status, FindingStatus::Open);
    assert_eq!(entry.text, text);
    assert_eq!(entry.where_.as_deref(), Some("src/auth.ts:4"));
    assert_eq!(entry.importance, Importance::High);
}

#[test]
fn sort_result_applies_once() {
    let (_temp, root, text) = project(3);
    let batch = SubmittedBatch::of(&text, &ids(&["F-1", "F-2", "F-3"]));
    let result = root.join("runtime/findings-sort-s1.json");
    fs::create_dir_all(result.parent().unwrap()).unwrap();
    let body = json!({
        "groups": [{"id": "new-1", "title": "Sign-in", "summary": "Two sign-in faults.",
                    "importance": "high"}],
        "entries": [
            {"id": "F-1", "group": "new-1"},
            {"id": "F-2", "group": "new-1"},
            {"id": "F-3", "close": {"reason": "fixed", "citation": {"path": "src/a.rs"}}},
        ],
    });
    fs::write(&result, body.to_string()).unwrap();

    let outcome = apply_result_file(&root, "alpha", &result, &batch).unwrap();
    let outcome = outcome.expect("the result file was not applied");
    assert_eq!(outcome.applied, 3, "{:?}", outcome.refused);
    assert!(!result.exists(), "the result file is still on disk");
    let after = read(&root);
    let ledger = parse(&after);
    assert_eq!(ledger.groups.len(), 1, "{after}");
    assert_eq!(ledger.groups[0].id, "G-1");
    assert_eq!(ledger.groups[0].title, "Sign-in");
    for id in ["F-1", "F-2"] {
        assert_eq!(find(&ledger.findings, id).group.as_deref(), Some("G-1"));
    }
    let closed = find(&ledger.findings, "F-3");
    assert!(matches!(closed.status, FindingStatus::Closed(_)), "{after}");
    assert_eq!(closed.decided_by.as_deref(), Some("claude"));

    let again = apply_result_file(&root, "alpha", &result, &batch).unwrap();
    assert!(again.is_none(), "a consumed result applied again");
    assert_eq!(read(&root), after, "a replay wrote the ledger");
}

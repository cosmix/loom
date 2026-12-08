//! The writers beyond the contracts: reopening, new ledgers, refusals and the tree's citations.

use std::fs;
use std::path::Path;

use serde_json::json;
use tempfile::TempDir;

use super::apply::SubmittedBatch;
use super::write::{add_entry, apply_result_file, set_statuses, UnreadableResult};
use super::{parse, FindingStatus, Importance};

const LEDGER: &str = "doc/plans/alpha/findings.md";
const PLAN: &str = "# Later

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: build
      name: Build
      working_dir: \".\"
```

<!-- END loom METADATA -->
";

fn put(root: &Path, rel: &str, content: &str) {
    fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
    fs::write(root.join(rel), content).unwrap();
}

fn project() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "doc/product/alpha/index.md", "# Alpha\n");
    dir
}

#[test]
fn adding_creates_the_ledger_and_reopening_pins() {
    let dir = project();
    let root = dir.path();
    let id = add_entry(root, "alpha", "Text", None, Importance::Low, "you").unwrap();
    let ids = [id];
    let dropped = FindingStatus::Dropped(String::new());
    set_statuses(root, "alpha", &ids, &dropped, "you").unwrap();
    set_statuses(root, "alpha", &ids, &FindingStatus::Open, "you").unwrap();

    let ledger = parse(&fs::read_to_string(root.join(LEDGER)).unwrap());
    assert!(ledger.findings[0].pinned);
    assert_eq!(ledger.findings[0].decided_by, None);
}

#[test]
fn an_unknown_feature_and_an_escaping_place_are_refused() {
    let dir = project();
    let root = dir.path();
    let add = |feature, place| add_entry(root, feature, "Text", place, Importance::Low, "you");

    assert!(add("beta", None).is_err());
    assert!(add("alpha", Some("../outside.rs")).is_err());
    assert!(add("alpha", Some("/etc/passwd")).is_err());
    assert!(!root.join("doc/plans").exists());
}

#[test]
fn a_result_that_cannot_be_read_is_consumed_and_writes_nothing() {
    let dir = project();
    let root = dir.path();
    let text = "# Findings\n\n## F-1 One\n\nStatus: open\n\nOne.\n";
    put(root, LEDGER, text);
    let result = root.join("result.json");
    fs::write(
        &result,
        "{\"entries\": [{\"id\": \"F-1\", \"surprise\": 1}]}",
    )
    .unwrap();

    let batch = SubmittedBatch::of(text, &["F-1".to_owned()]);
    let error = apply_result_file(root, "alpha", &result, &batch).unwrap_err();

    assert!(format!("{error:#}").contains("could not be read"));
    assert!(error.downcast_ref::<UnreadableResult>().is_some());
    assert!(!result.exists());
    assert_eq!(fs::read_to_string(root.join(LEDGER)).unwrap(), text);
}

#[test]
fn a_ledger_that_cannot_take_a_result_is_no_unreadable_result() {
    let dir = project();
    let root = dir.path();
    let result = root.join("result.json");
    fs::write(&result, "{\"entries\": []}").unwrap();

    let error = apply_result_file(root, "alpha", &result, &SubmittedBatch::default()).unwrap_err();

    assert!(
        error.downcast_ref::<UnreadableResult>().is_none(),
        "{error:#}"
    );
}

#[test]
fn citations_are_checked_against_the_tree() {
    let dir = project();
    let root = dir.path();
    put(root, "doc/plans/alpha/PLAN-later.md", PLAN);
    put(root, "src/two-lines.py", "a\nb\n");
    std::os::unix::fs::symlink("two-lines.py", root.join("src/link.py")).unwrap();
    let entry = |n: u32| format!("\n## F-{n} E\n\nStatus: open\n\nText {n}.\n");
    let text = format!("# Findings\n{}", (1..=5).map(entry).collect::<String>());
    put(root, LEDGER, &text);
    let close = |citation| json!({"reason": "done", "citation": citation});
    let body = json!({"entries": [
        {"id": "F-1", "close": close(json!({"path": "src/two-lines.py", "line": 2}))},
        {"id": "F-2", "close": close(json!({"path": "src/two-lines.py", "line": 3}))},
        {"id": "F-3", "close": close(json!({"path": "src/link.py"}))},
        {"id": "F-4", "close": close(json!({"plan": "later", "stage": "build"}))},
        {"id": "F-5", "close": close(json!({"plan": "later", "stage": "other"}))},
    ]});
    let result = root.join("result.json");
    fs::write(&result, body.to_string()).unwrap();
    let ids: Vec<String> = (1..=5).map(|n| format!("F-{n}")).collect();

    let batch = SubmittedBatch::of(&text, &ids);
    let outcome = apply_result_file(root, "alpha", &result, &batch).unwrap();

    let refused = outcome.unwrap().refused;
    let refused: Vec<&str> = refused.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(refused, ["F-2", "F-3", "F-5"]);
}

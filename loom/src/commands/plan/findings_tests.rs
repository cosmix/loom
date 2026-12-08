//! What `loom plan findings` writes, and what it refuses.

use std::path::Path;

use tempfile::TempDir;

use super::run;
use crate::cli::{FindingStatusArg, FindingsCommands, ImportanceArg};

const LEDGER: &str = "doc/plans/alpha/findings.md";

fn project() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("doc/plans/alpha")).unwrap();
    dir
}

fn read(root: &Path) -> String {
    std::fs::read_to_string(root.join(LEDGER)).unwrap()
}

fn set(status: FindingStatusArg, reason: Option<&str>, ids: &[&str]) -> FindingsCommands {
    FindingsCommands::Set {
        feature: "alpha".into(),
        ids: ids.iter().map(|id| (*id).to_owned()).collect(),
        status,
        reason: reason.map(str::to_owned),
    }
}

#[test]
fn add_then_set_writes_as_the_chat() {
    let dir = project();
    let add = FindingsCommands::Add {
        feature: "alpha".into(),
        text: "The retry flag is misnamed".into(),
        where_: Some("src/retry.py:3".into()),
        importance: ImportanceArg::Low,
    };

    assert_eq!(run(add, dir.path()).unwrap(), "Added F-1");
    run(set(FindingStatusArg::Dropped, None, &["F-1"]), dir.path()).unwrap();

    let ledger = read(dir.path());
    assert!(ledger.contains("\nWhere: src/retry.py:3\n"), "{ledger}");
    assert!(ledger.contains("\nStatus: dropped\n"), "{ledger}");
    assert!(ledger.contains("\nDecided-by: claude (chat)\n"), "{ledger}");
}

#[test]
fn a_closure_without_a_reason_and_a_reopen_with_one_write_nothing() {
    let dir = project();
    let text = "# Findings\n\n## F-1 Flag\n\nStatus: open\n\nRename the flag.\n";
    std::fs::write(dir.path().join(LEDGER), text).unwrap();

    for command in [
        set(FindingStatusArg::Closed, None, &["F-1"]),
        set(FindingStatusArg::Open, Some("again"), &["F-1"]),
        set(FindingStatusArg::Dropped, None, &["F-1", "F-9"]),
    ] {
        assert!(run(command, dir.path()).is_err());
        assert_eq!(read(dir.path()), text);
    }
}

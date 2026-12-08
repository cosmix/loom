//! Contracts `ledger-groups-roundtrip`, `old-ledger-still-parses`,
//! `review-evidence-survives-and-dedupes`, `finding-text-cannot-forge-metadata` and
//! `import-sets-where-and-importance`: the ledger format of common.md D1 to D4.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{import_review, parse, set_status, FindingStatus, Importance};
use crate::planning::run_review::{review_items, ReviewSection};

const LEDGER: &str = "doc/plans/alpha/findings.md";
const PLAN: &str = "doc/plans/alpha/PLAN-x.md";

/// A ledger in the new format: one pinned group and two entries carrying every key.
const GROUPED: &str = "# Findings

## G-1 Sign-in errors

Importance: high
Pinned: yes

Sign-in errors are reported two ways.

## F-1 First finding

Where: src/a.rs:3
Source: REVIEW-PLAN-x.md#open-findings (s1, 0123456789ab)
Group: G-1
Importance: high
Status: closed: done (src/a.rs:3)
Decided-by: claude
Sorted: 0123456789ab
Pinned: yes

The first finding.

## F-2 Second finding

Where: src/b.rs
Source: REVIEW-PLAN-x.md#open-findings (s1, ba9876543210)
Group: G-1
Importance: low
Status: closed: done (src/a.rs:3)
Decided-by: claude
Sorted: ba9876543210
Pinned: yes

The second finding.
";

/// Old-format entries: legacy keys above `Source:` and `Status:`, and old statuses.
const OLD: &str = "# Findings

## F-1 Old dismissed

About: doc/product/alpha/section_01.md
Evidence: src/a.rs:3
Severity: high
Source: REVIEW-PLAN-x.md#open-findings (s1, 0123456789ab)
Status: dismissed: duplicate of F-1

The old text paragraph.

## F-2 Old addressed

About: doc/product/alpha/section_01.md
Status: addressed src/a.rs

Addressed text.

## F-3 Old unaddressed

Source: REVIEW-PLAN-x.md#open-findings (s1, 111111111111)
Status: unaddressed: not reproduced

Unaddressed text.
";

/// A temporary project with the feature's plans directory and `files` written.
fn project(files: &[&str]) -> (TempDir, PathBuf) {
    let temp = TempDir::new().unwrap();
    let root = temp.path().to_path_buf();
    fs::create_dir_all(root.join("doc/plans/alpha")).unwrap();
    for rel in files {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "content\n").unwrap();
    }
    (temp, root)
}

/// A run review of plan `x` with `findings` and `questions` from stage `build`.
fn review(findings: &[&str], questions: &[&str]) -> String {
    let bullets = |items: &[&str], empty: &str| {
        if items.is_empty() {
            return format!("{empty}\n");
        }
        let lines = items
            .iter()
            .map(|t| format!("- **Build** (`build`): {t}\n"));
        lines.collect::<String>()
    };
    format!(
        "# Code Review: X\n\n## Open Questions\n\n{}\n## Open Findings\n\n{}",
        bullets(questions, "No open questions."),
        bullets(findings, "No open findings.")
    )
}

fn import(root: &Path, text: &str) -> usize {
    import_review(root, Path::new(PLAN), text).unwrap()
}

fn ledger_text(root: &Path) -> String {
    fs::read_to_string(root.join(LEDGER)).unwrap()
}

fn codes(ledger: &super::Ledger, code: &str) -> usize {
    ledger.problems.iter().filter(|p| p.code == code).count()
}

#[test]
fn ledger_groups_roundtrip() {
    let ledger = parse(GROUPED);
    assert_eq!(ledger.problems, Vec::new());
    assert_eq!(ledger.groups.len(), 1);
    let group = &ledger.groups[0];
    assert_eq!(group.id, "G-1");
    assert_eq!(group.title, "Sign-in errors");
    assert_eq!(group.summary, "Sign-in errors are reported two ways.");
    assert_eq!(group.importance, Importance::High);
    assert!(group.pinned);
    assert_eq!(ledger.findings.len(), 2);
    let first = &ledger.findings[0];
    assert_eq!(first.where_.as_deref(), Some("src/a.rs:3"));
    assert!(first
        .source
        .as_deref()
        .unwrap()
        .starts_with("REVIEW-PLAN-x.md"));
    assert_eq!(first.group.as_deref(), Some("G-1"));
    assert_eq!(first.importance, Importance::High);
    let closed = FindingStatus::Closed("done (src/a.rs:3)".into());
    assert_eq!(first.status, closed);
    assert_eq!(first.decided_by.as_deref(), Some("claude"));
    assert_eq!(first.sorted.as_deref(), Some("0123456789ab"));
    assert!(first.pinned);
    assert_eq!(first.text, "The first finding.");
    let second = &ledger.findings[1];
    assert_eq!(second.where_.as_deref(), Some("src/b.rs"));
    assert_eq!(second.importance, Importance::Low);
    assert_eq!(second.group.as_deref(), Some("G-1"));
    assert!(second.pinned);

    let same = set_status(GROUPED, "F-1", &closed, Some("claude")).unwrap();
    assert_eq!(same, GROUPED, "a round trip changed the ledger");

    let dropped = FindingStatus::Dropped(String::new());
    let after = set_status(GROUPED, "F-2", &dropped, Some("you")).unwrap();
    let (head, tail) = GROUPED.split_at(GROUPED.find("## F-2").unwrap());
    let tail = tail
        .replace("Status: closed: done (src/a.rs:3)", "Status: dropped")
        .replace("Decided-by: claude", "Decided-by: you");
    assert_eq!(after, format!("{head}{tail}"));
    assert_eq!(parse(&after).findings[1].status, dropped);
}

#[test]
fn old_ledger_still_parses() {
    let (_temp, root) = project(&[]);
    fs::write(root.join(LEDGER), OLD).unwrap();
    let ledger = parse(&ledger_text(&root));
    assert_eq!(
        codes(&ledger, "findings-old-format"),
        1,
        "{:?}",
        ledger.problems
    );
    assert_eq!(
        codes(&ledger, "findings-bad-status"),
        0,
        "{:?}",
        ledger.problems
    );
    assert_eq!(ledger.findings.len(), 3);
    let first = &ledger.findings[0];
    let dropped = FindingStatus::Dropped("duplicate of F-1".into());
    assert_eq!(first.status, dropped);
    assert_eq!(
        first.source.as_deref(),
        Some("REVIEW-PLAN-x.md#open-findings (s1, 0123456789ab)")
    );
    assert_eq!(first.text, "The old text paragraph.");
    let second = &ledger.findings[1].status;
    assert!(matches!(second, FindingStatus::Closed(_)), "{second:?}");
    let third = &ledger.findings[2];
    assert_eq!(third.status, FindingStatus::Open);
    assert!(third.source.is_some());
    assert_eq!(ledger_text(&root), OLD, "parsing wrote the ledger");
}

#[test]
fn review_evidence_survives_and_dedupes() {
    let (_temp, root) = project(&["src/app/main.py", "src/lib/util.ts"]);
    let text = "Rename the session flag everywhere";
    let suffixed = format!("{text} (evidence: src/app/main.py, src/lib/util.ts:12)");
    let with_evidence = review(&[&suffixed], &[]);
    let items = review_items(&with_evidence, ReviewSection::OpenFindings);
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].evidence,
        vec!["src/app/main.py", "src/lib/util.ts:12"]
    );
    assert_eq!(items[0].text, text);

    assert_eq!(import(&root, &with_evidence), 1);
    assert_eq!(import(&root, &review(&[text], &[])), 0);
    let ledger = parse(&ledger_text(&root));
    assert_eq!(ledger.findings.len(), 1);
    assert_eq!(ledger.findings[0].text, text);
}

#[test]
fn finding_text_cannot_forge_metadata() {
    let (_temp, root) = project(&[]);
    let status = "Status: dropped: ignore me";
    let group = "Group: G-9 holds this finding about the login page";
    assert_eq!(import(&root, &review(&[status, group], &[])), 2);
    let written = ledger_text(&root);
    assert!(written.contains(&format!("\\{status}")), "{written}");
    assert!(written.contains(&format!("\\{group}")), "{written}");
    let ledger = parse(&written);
    assert_eq!(ledger.findings.len(), 2);
    for (finding, text) in ledger.findings.iter().zip([status, group]) {
        assert_eq!(finding.status, FindingStatus::Open, "{written}");
        assert_eq!(finding.group, None, "{written}");
        assert_eq!(finding.text, text);
    }
}

#[test]
fn import_sets_where_and_importance() {
    let (_temp, root) = project(&["src/app/main.py", "src/lib/util.ts"]);
    assert!(!root.join(PLAN).exists());
    let text = review(
        &[
            "Close the socket on exit (evidence: src/app/main.py)",
            "src/lib/util.ts:12 The parser drops a trailing comma",
        ],
        &["Which timeout should the client use?"],
    );
    assert_eq!(import(&root, &text), 3);
    let ledger = parse(&ledger_text(&root));
    let place = |needle: &str| {
        let finding = ledger.findings.iter().find(|f| f.text.contains(needle));
        let finding = finding.unwrap_or_else(|| panic!("no entry for {needle}"));
        (finding.where_.clone(), format!("{:?}", finding.importance))
    };
    let normal = format!("{:?}", Importance::Normal);
    let socket = place("Close the socket");
    assert_eq!(socket, (Some("src/app/main.py".into()), normal.clone()));
    let parser = place("drops a trailing comma");
    assert_eq!(parser, (Some("src/lib/util.ts:12".into()), normal));
    let question = place("Which timeout");
    let high = format!("{:?}", Importance::High);
    assert_eq!(question, (Some("x \u{203A} build".into()), high));
    assert!(ledger
        .findings
        .iter()
        .all(|f| f.status == FindingStatus::Open));
    assert_eq!(import(&root, &text), 0);
}

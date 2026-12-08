//! Contracts `apply-refuses-uncited-closure` and `apply-checks-batch-gone-note-and-cap`: the
//! apply rules of common.md D12 never trust the sorter.

use std::collections::BTreeSet;

use serde_json::{json, Value};

use super::apply::{apply_sort, ApplyContext, ApplyOutcome, SortResult, SubmittedBatch};
use super::{parse, Finding, FindingStatus};
use crate::planning::sections::normalized_hash;
use crate::planning::trace::settle::short_hash;

/// One open entry with `extra` metadata lines above its `Status:` line.
fn entry(id: &str, extra: &str, status: &str) -> String {
    format!("\n## {id} Entry {id}\n\n{extra}Status: {status}\n\nText of {id}.\n")
}

/// A group heading with its importance and summary.
fn group(id: &str) -> String {
    format!("\n## {id} Group {id}\n\nImportance: normal\n\nSummary of {id}.\n")
}

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// Apply `result` with a batch over `batch_ids` of `batch_text`, against `text`, where the
/// paths in `existing` exist and no plan does.
fn apply(text: &str, batch_text: &str, batch_ids: &[&str], result: Value) -> ApplyOutcome {
    let existing: BTreeSet<&str> = ["src/a.rs", "../outside.rs"].into();
    let batch = SubmittedBatch::of(batch_text, &ids(batch_ids));
    let result: SortResult = serde_json::from_value(result).unwrap();
    let context = ApplyContext::new(
        batch,
        move |path: &str, _| existing.contains(path),
        |_: &str, _| false,
    );
    apply_sort(text, &result, &context)
}

fn find<'a>(findings: &'a [Finding], id: &str) -> &'a Finding {
    let found = findings.iter().find(|f| f.id == id);
    found.unwrap_or_else(|| panic!("no entry {id}"))
}

/// The lines of entry `id` in `text`, up to the next level-2 heading.
fn lines_of(text: &str, id: &str) -> String {
    let start = text.find(&format!("## {id} ")).unwrap();
    let rest = &text[start..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |at| at + 4);
    rest[..end].to_owned()
}

fn refused(outcome: &ApplyOutcome) -> BTreeSet<String> {
    outcome.refused.iter().map(|r| r.id.clone()).collect()
}

fn reason_of<'a>(outcome: &'a ApplyOutcome, id: &str) -> &'a str {
    let refusal = outcome.refused.iter().find(|r| r.id == id);
    &refusal
        .unwrap_or_else(|| panic!("{id} was not refused"))
        .reason
}

fn first_ledger() -> String {
    let grouped = "Group: G-1\n";
    let entries = [
        entry("F-1", "", "open"),
        entry("F-2", "", "open"),
        entry("F-3", grouped, "open\nPinned: yes"),
        entry("F-4", "", "open"),
        entry("F-5", "", "dropped: noise\nDecided-by: you"),
        entry("F-6", "", "open"),
    ];
    format!(
        "# Findings\n{}{}{}",
        group("G-1"),
        group("G-2"),
        entries.concat()
    )
}

#[test]
fn apply_refuses_uncited_closure() {
    let text = first_ledger();
    let long = "word ".repeat(50);
    let close = |reason: &str, citation: Value| json!({"reason": reason, "citation": citation});
    let result = json!({"groups": [], "entries": [
        {"id": "F-1", "close": close("gone", json!({"path": "src/missing.rs"}))},
        {"id": "F-2", "close": close(&long, json!({"path": "src/a.rs", "line": 3}))},
        {"id": "F-3", "group": "G-2"},
        {"id": "F-4", "duplicate_of": "F-99"},
        {"id": "F-5", "close": close("fixed", json!({"path": "src/a.rs"}))},
        {"id": "F-6", "close": close("fixed", json!({"path": "../outside.rs"}))},
    ]});
    let all = ["F-1", "F-2", "F-3", "F-4", "F-5", "F-6"];
    let outcome = apply(&text, &text, &all, result);
    assert_eq!(outcome.applied, 1, "{:?}", outcome.refused);
    let expected: BTreeSet<String> = ids(&["F-1", "F-3", "F-4", "F-5", "F-6"])
        .into_iter()
        .collect();
    assert_eq!(refused(&outcome), expected);
    assert!(reason_of(&outcome, "F-3").contains("pinned"));
    assert!(reason_of(&outcome, "F-5").contains("not open"));
    let ledger = parse(&outcome.text);
    assert_eq!(find(&ledger.findings, "F-1").status, FindingStatus::Open);
    let closed = find(&ledger.findings, "F-2");
    let FindingStatus::Closed(detail) = &closed.status else {
        panic!("F-2 reads {:?}", closed.status);
    };
    let kept = detail
        .strip_suffix(" (src/a.rs:3)")
        .expect("the citation was cut");
    assert!(!kept.trim().is_empty() && kept.chars().count() < long.chars().count());
    assert!(
        long.starts_with(kept.trim_end_matches('…').trim_end()),
        "{kept}"
    );
    assert!(detail.chars().count() <= 200, "{detail}");
    assert_eq!(closed.decided_by.as_deref(), Some("claude"));
    let hash = short_hash(&normalized_hash("Text of F-2."));
    assert_eq!(closed.sorted.as_deref(), Some(hash.as_str()));
    let f3 = find(&ledger.findings, "F-3");
    assert_eq!(f3.group.as_deref(), Some("G-1"));
    assert_eq!(lines_of(&outcome.text, "F-5"), lines_of(&text, "F-5"));
    assert_eq!(find(&ledger.findings, "F-6").status, FindingStatus::Open);
}

/// F-1 to F-8 with F-1's and F-3's Where, two groups, and 200 members F-9 to F-208 in G-1.
fn second_ledger(f2_text: &str, with_f4: bool) -> String {
    let mut text = format!("# Findings\n{}{}", group("G-1"), group("G-2"));
    for n in 1..=8 {
        let id = format!("F-{n}");
        let extra = match n {
            1 => "Where: src/a.rs:3\n",
            3 => "Where: src/gone.rs:9\n",
            _ => "",
        };
        let body = entry(&id, extra, "open");
        match n {
            2 => text.push_str(&body.replace("Text of F-2.", f2_text)),
            4 if !with_f4 => {}
            _ => text.push_str(&body),
        }
    }
    for n in 9..=208 {
        text.push_str(&entry(&format!("F-{n}"), "Group: G-1\n", "open"));
    }
    text
}

#[test]
fn apply_checks_batch_gone_note_and_cap() {
    let before = second_ledger("Text of F-2.", true);
    let after = second_ledger("Text of F-2, reworded since.", false);
    let gone = json!({"reason": "the file was removed", "citation": {"gone": "src/gone.rs"}});
    let result = json!({"groups": [], "entries": [
        {"id": "F-1", "close": gone.clone()},
        {"id": "F-2", "group": "G-2"},
        {"id": "F-3", "close": gone},
        {"id": "F-4", "importance": "low"},
        {"id": "F-7", "importance": "low"},
        {"id": "F-5", "note": "needs a person: two readings"},
        {"id": "F-8", "group": "G-1"},
    ]});
    let batch = ["F-1", "F-2", "F-3", "F-4", "F-5", "F-8"];
    let outcome = apply(&after, &before, &batch, result);
    let expected: BTreeSet<String> = ids(&["F-1", "F-2", "F-4", "F-7", "F-8"])
        .into_iter()
        .collect();
    assert_eq!(refused(&outcome), expected, "{:?}", outcome.refused);
    assert!(reason_of(&outcome, "F-2").contains("changed since the sort read it"));
    assert!(reason_of(&outcome, "F-4").contains("unknown id"));
    assert!(reason_of(&outcome, "F-7").contains("not in batch"));
    assert!(reason_of(&outcome, "F-8").contains("group full"));
    let ledger = parse(&outcome.text);
    assert_eq!(find(&ledger.findings, "F-1").status, FindingStatus::Open);
    assert_eq!(find(&ledger.findings, "F-2").group, None);
    let f3 = find(&ledger.findings, "F-3");
    let status =
        FindingStatus::Closed("the file was removed (src/gone.rs no longer exists)".into());
    assert_eq!(f3.status, status);
    assert_eq!(f3.decided_by.as_deref(), Some("claude"));
    let f5 = find(&ledger.findings, "F-5");
    assert_eq!(f5.status, FindingStatus::Open);
    assert_eq!(f5.note.as_deref(), Some("needs a person: two readings"));
    let hash = short_hash(&normalized_hash("Text of F-5."));
    assert_eq!(f5.sorted.as_deref(), Some(hash.as_str()));
    assert!(lines_of(&outcome.text, "F-5").contains("\nNote: needs a person: two readings\n"));
    assert_eq!(find(&ledger.findings, "F-8").group, None);
    let members = ledger
        .findings
        .iter()
        .filter(|f| f.group.as_deref() == Some("G-1"));
    assert_eq!(members.count(), 200);
}

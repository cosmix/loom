//! Apply rules the contracts leave open: groups, duplicates, plans and pinned groups.

use std::collections::BTreeSet;

use serde_json::{json, Value};

use super::apply::{apply_sort, ApplyContext, ApplyOutcome, SortResult, SubmittedBatch};
use super::{parse, set_sorted, sorted_hash, FindingStatus, Importance};

const LEDGER: &str = "# Findings

## G-1 Pinned group

Importance: low
Pinned: yes

Kept as a person wrote it.

## G-2 Open group

Importance: normal

Old summary.

## F-1 One

Where: src/link.rs:1
Status: open
Note: an earlier note

Text one.

## F-2 Two

Status: open

Text two.

## F-3 Three

Status: open

Text three.
";

fn apply(result: Value) -> ApplyOutcome {
    let ids = ["F-1".to_owned(), "F-2".to_owned(), "F-3".to_owned()];
    let batch = SubmittedBatch::of(LEDGER, &ids);
    let context = ApplyContext::new(
        batch,
        |_, _| false,
        |plan, stage| plan == "later" && stage != Some("missing"),
    )
    .with_blocked(|path| path == "src/link.rs");
    let result: SortResult = serde_json::from_value(result).unwrap();
    apply_sort(LEDGER, &result, &context)
}

fn reasons(outcome: &ApplyOutcome) -> BTreeSet<(&str, &str)> {
    let refused = outcome.refused.iter();
    refused
        .map(|r| (r.id.as_str(), r.reason.as_str()))
        .collect()
}

#[test]
fn a_pinned_group_keeps_its_words_and_an_unpinned_one_takes_new_ones() {
    let outcome = apply(json!({"groups": [
        {"id": "G-1", "title": "Renamed", "importance": "high"},
        {"id": "G-2", "title": "Renamed", "summary": "New summary.", "importance": "high"},
        {"id": "G-7", "title": "Nothing"},
    ]}));

    let ledger = parse(&outcome.text);
    assert_eq!(ledger.groups[0].title, "Pinned group");
    assert_eq!(ledger.groups[1].title, "Renamed");
    assert_eq!(ledger.groups[1].summary, "New summary.");
    assert_eq!(
        reasons(&outcome),
        BTreeSet::from([("G-1", "pinned"), ("G-7", "unknown group")])
    );
}

/// A result that only revises a group still changed the ledger: it decided something.
#[test]
fn a_group_revision_counts_as_applied_and_an_unchanged_group_does_not() {
    let outcome = apply(json!({"groups": [{"id": "G-2", "title": "Renamed"}]}));
    assert_eq!(outcome.applied, 1);
    assert_ne!(outcome.text, LEDGER);

    let unchanged = json!({"groups": [{"id": "G-2", "title": "Open group"}]});
    assert_eq!(apply(unchanged).applied, 0);
}

#[test]
fn a_duplicate_names_an_earlier_entry_and_a_closure_may_cite_a_plan() {
    let outcome = apply(json!({"entries": [
        {"id": "F-1", "duplicate_of": "F-2"},
        {"id": "F-2", "duplicate_of": "F-1"},
        {"id": "F-3", "close": {"reason": "planned", "citation": {"plan": "later"}}},
    ]}));

    let ledger = parse(&outcome.text);
    assert_eq!(
        ledger.findings[1].status,
        FindingStatus::Duplicate("F-1".into())
    );
    assert_eq!(
        ledger.findings[2].status,
        FindingStatus::Closed("planned (later)".into())
    );
    assert_eq!(
        reasons(&outcome),
        BTreeSet::from([("F-1", "missing duplicate target")])
    );
}

#[test]
fn a_refused_decision_leaves_the_ledger_as_it_was() {
    let outcome = apply(
        json!({"groups": [{"id": "new-1", "title": " "}], "entries": [
            {"id": "F-1", "close": {"reason": "gone", "citation": {"gone": "src/link.rs"}}},
            {"id": "F-2", "group": "new-1", "importance": "high"},
            {"id": "F-3", "close":
                {"reason": "planned", "citation": {"plan": "later", "stage": "missing"}}},
        ]}),
    );

    assert_eq!(outcome.text, LEDGER);
    assert_eq!(outcome.applied, 0);
    assert_eq!(outcome.refused.len(), 3, "{:?}", outcome.refused);
}

#[test]
fn a_gone_citation_naming_another_path_says_it_is_not_the_entrys_own() {
    let outcome = apply(json!({"entries": [
        {"id": "F-1", "close": {"reason": "gone", "citation": {"gone": "src/other.rs"}}},
    ]}));

    assert_eq!(
        reasons(&outcome),
        BTreeSet::from([("F-1", "the gone citation is not the entry's own Where path")])
    );
}

#[test]
fn a_later_decision_replaces_the_note() {
    let outcome = apply(json!({"entries": [{"id": "F-1", "importance": "high"}]}));

    assert_eq!(parse(&outcome.text).findings[0].note, None);
}

#[test]
fn an_unused_new_group_is_not_written() {
    let outcome = apply(json!({"groups": [{"id": "new-1", "title": "Unused"}]}));

    assert_eq!(outcome.text, LEDGER);
}

#[test]
fn a_recheck_records_nothing_on_an_unsorted_entry_it_leaves_open() {
    let ids = ["F-1".to_owned(), "F-2".to_owned(), "F-3".to_owned()];
    let sorted = set_sorted(LEDGER, "F-1", &sorted_hash("Text one.")).unwrap();
    let batch = SubmittedBatch::for_recheck(&sorted, &ids);
    let context = ApplyContext::new(batch, |_, _| false, |plan, _| plan == "later");
    let result: SortResult = serde_json::from_value(json!({"entries": [
        {"id": "F-1", "importance": "high"},
        {"id": "F-2", "group": "G-2", "importance": "high"},
        {"id": "F-3", "group": "G-2",
            "close": {"reason": "planned", "citation": {"plan": "later"}}},
    ]}))
    .unwrap();

    let outcome = apply_sort(&sorted, &result, &context);

    assert_eq!(outcome.applied, 3);
    assert!(outcome.refused.is_empty(), "{:?}", outcome.refused);
    let (before, after) = (parse(&sorted), parse(&outcome.text));
    assert_eq!(after.findings[0].importance, Importance::High);
    assert_eq!(after.findings[1], before.findings[1]);
    assert_eq!(after.findings[2].group.as_deref(), Some("G-2"));
    assert_eq!(after.findings[2].sorted, Some(sorted_hash("Text three.")));
}

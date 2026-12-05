//! Contracts for comment threads: anchors follow their passage through rewrites and edit
//! batches and never jump to similar words; Accept asks before replacing a changed passage; a
//! reply never reopens a resolved thread; summary threads follow their sources across rebuilds.

use std::ops::Range;

use super::anchor::{reanchor, Anchor, Placement};
use super::follow::{apply_batch, AnchorRow, FollowOutcome, FollowState};
use super::records::{
    comments_of, insert_comment, insert_thread, thread, CommentRow, Placement as RowPlacement,
    ThreadKind, ThreadRow, ThreadState, SCHEMA as COMMENTS,
};
use super::suggest::{decide_accept, AcceptDecision};
use super::summary::{place, CitedSentence, SummaryPlacement, ThreadSpan};
use super::threads::reply;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::author::Author;
use crate::plan_server::live::docs::{EditBatch, HunkText};
use crate::plan_server::records::Records;

/// `Some((start, end))` for an anchored placement, `None` for a removed passage.
fn anchored(placement: &Placement) -> Option<(usize, usize)> {
    match placement {
        Placement::Anchored { start, end } => Some((*start, *end)),
        Placement::PassageRemoved => None,
    }
}

fn anchor_on(text: &str, quote: &str, nth: usize) -> Anchor {
    let start = text
        .match_indices(quote)
        .nth(nth)
        .map(|(at, _)| at)
        .expect("quote occurs in the old text");
    Anchor {
        quote: quote.to_string(),
        start,
        end: start + quote.len(),
    }
}

#[test]
fn a_thread_follows_its_passage_through_a_rewrite() {
    let old = "Intro.\n\nRetention keeps records for the feature life.\n\nEnd.\n";
    let anchor = anchor_on(old, "records for the feature life", 0);
    let new =
        "Added first.\n\nIntro.\n\nRetention keeps records for the whole feature life.\n\nEnd.\n";
    let (start, end) = anchored(&reanchor(&anchor, old, new))
        .expect("the passage survives the rewrite, so the thread stays anchored");
    assert_eq!(
        &new[start..end],
        "records for the whole feature life",
        "the anchor moves below the inserted paragraph and takes in the inserted word"
    );

    let appended = format!("{old}More.\n");
    let kept = anchored(&reanchor(&anchor, old, &appended))
        .expect("an edit below the passage keeps the thread anchored");
    assert_eq!(
        kept,
        (anchor.start, anchor.end),
        "an append after the passage shifts the anchor by nothing"
    );
}

#[test]
fn a_deleted_passage_never_moves_to_similar_words() {
    let old = "Alpha notes. Keep it short.\n\nBeta notes. Keep it short.\n\nEnd.\n";
    let anchor = anchor_on(old, "Keep it short.", 1);
    let new = "Alpha notes. Keep it short.\n\nEnd.\n";
    let placement = reanchor(&anchor, old, new);
    assert!(
        anchored(&placement).is_none(),
        "the commented paragraph was deleted: the thread must read passage removed, never \
         re-attach to the first paragraph's identical sentence ({:?})",
        anchored(&placement)
    );
}

fn hunk(start: usize, removed: usize, inserted: &str) -> HunkText {
    HunkText {
        old: start..start + removed,
        new: start..start + inserted.len(),
        removed: "x".repeat(removed),
        inserted: inserted.to_string(),
    }
}

fn batch(seq: u64, before_len: usize, edit: HunkText) -> EditBatch {
    let after_len = before_len - edit.removed.len() + edit.inserted.len();
    EditBatch {
        path: "doc/product/alpha/d.md".into(),
        seq,
        author: Author::Repository,
        hunks: vec![edit],
        before_len,
        after_len,
    }
}

fn row(anchor: &str, start: usize, end: usize) -> AnchorRow {
    AnchorRow {
        anchor: anchor.to_string(),
        thread: format!("thread-{anchor}"),
        start,
        end,
    }
}

/// The placement `outcome` gives `anchor`; panics on a re-map request.
fn moved_to(outcome: &FollowOutcome, anchor: &str) -> Option<(usize, usize)> {
    match outcome {
        FollowOutcome::Moved(moves) => {
            let (_, placement) = moves
                .iter()
                .find(|(id, _)| id == anchor)
                .unwrap_or_else(|| panic!("the outcome names anchor {anchor}"));
            anchored(placement)
        }
        FollowOutcome::Remap => panic!("an in-order batch of the right length is applied"),
    }
}

#[test]
fn edit_batches_move_anchors_in_order() {
    let mut state = FollowState::default();
    let first = apply_batch(
        &mut state,
        &[row("t1", 20, 30)],
        &batch(1, 100, hunk(0, 0, "12345")),
    );
    assert_eq!(
        moved_to(&first, "t1"),
        Some((25, 35)),
        "five bytes inserted above"
    );
    let second = apply_batch(
        &mut state,
        &[row("t1", 25, 35)],
        &batch(2, 105, hunk(25, 10, "")),
    );
    assert_eq!(
        moved_to(&second, "t1"),
        None,
        "the passage itself was deleted"
    );
    let gap = apply_batch(
        &mut state,
        &[row("t2", 50, 60)],
        &batch(4, 95, hunk(0, 0, "ab")),
    );
    assert!(
        matches!(gap, FollowOutcome::Remap),
        "seq 4 after seq 2 skips seq 3: the document's anchors must be re-mapped"
    );

    let mut fresh = FollowState::default();
    let ok = apply_batch(
        &mut fresh,
        &[row("t1", 20, 30)],
        &batch(1, 100, hunk(0, 0, "12345")),
    );
    assert_eq!(moved_to(&ok, "t1"), Some((25, 35)));
    let wrong_len = apply_batch(
        &mut fresh,
        &[row("t1", 25, 35)],
        &batch(2, 200, hunk(0, 0, "a")),
    );
    assert!(
        matches!(wrong_len, FollowOutcome::Remap),
        "a batch whose before_len is not the length after seq 1 must be re-mapped"
    );
}

#[test]
fn accepting_a_changed_passage_asks_first() {
    assert!(matches!(
        decide_accept(Some("alpha beta"), "alpha beta", false),
        AcceptDecision::Apply
    ));
    match decide_accept(Some("alpha gamma"), "alpha beta", false) {
        AcceptDecision::Confirm { now, then } => {
            assert_eq!(now, "alpha gamma", "now is the passage as it reads today");
            assert_eq!(
                then, "alpha beta",
                "then is the text the suggestion was written against"
            );
        }
        AcceptDecision::Apply => panic!("a changed passage must not be replaced unasked"),
        AcceptDecision::Removed => panic!("the passage still exists"),
    }
    assert!(matches!(
        decide_accept(Some("alpha gamma"), "alpha beta", true),
        AcceptDecision::Apply
    ));
    assert!(matches!(
        decide_accept(None, "alpha beta", true),
        AcceptDecision::Removed
    ));
}

const T0: &str = "2026-12-05T09:00:00Z";
const T1: &str = "2026-12-05T10:00:00Z";
const T2: &str = "2026-12-05T11:00:00Z";

fn person(id: &str) -> PersonId {
    PersonId(id.to_string())
}

/// A resolved thread started by p1 with one comment, resolved by p3 at T0.
fn resolved_thread(records: &Records) {
    records
        .write(|tx| {
            insert_thread(
                tx,
                &ThreadRow {
                    id: "th-1".to_string(),
                    feature: "alpha".to_string(),
                    doc_key: "doc/product/alpha/section_01.md".to_string(),
                    doc_path: "doc/product/alpha/section_01.md".to_string(),
                    kind: ThreadKind::Document,
                    placement: RowPlacement::Document,
                    summary_id: None,
                    summary_quote: None,
                    state: ThreadState::Resolved,
                    resolved_by: Some(person("p3")),
                    resolved_at: Some(T0.to_string()),
                    created_by: person("p1"),
                    created_at: T0.to_string(),
                    last_activity_at: T0.to_string(),
                },
            )?;
            insert_comment(
                tx,
                &CommentRow {
                    id: "c-1".to_string(),
                    thread: "th-1".to_string(),
                    feature: "alpha".to_string(),
                    author: person("p1"),
                    body: "Is this settled?".to_string(),
                    mentions_json: "[]".to_string(),
                    created_at: T0.to_string(),
                    edited_at: None,
                    deleted: false,
                },
            )
        })
        .expect("write the resolved thread");
}

#[test]
fn a_commenter_reply_does_not_reopen_a_resolved_thread() {
    let dir = tempfile::tempdir().expect("temp dir");
    let records = Records::open(dir.path(), &[COMMENTS]).expect("open records");
    resolved_thread(&records);
    for (who, at) in [("p2", T1), ("p1", T2)] {
        let state = records
            .write(|tx| {
                reply(
                    tx,
                    "th-1",
                    &person(who),
                    FeatureRole::Commenter,
                    "A reply",
                    at,
                )
            })
            .expect("the reply is stored");
        assert_eq!(
            state,
            ThreadState::Resolved,
            "a reply by {who} never reopens"
        );
    }
    let (row, comments) = records
        .read(|conn| anyhow::Ok((thread(conn, "th-1")?, comments_of(conn, "th-1")?)))
        .expect("read the thread");
    let row = row.expect("the thread exists");
    assert_eq!(row.state, ThreadState::Resolved);
    assert_eq!(
        row.resolved_by,
        Some(person("p3")),
        "resolved_by is unchanged"
    );
    assert_eq!(
        row.resolved_at.as_deref(),
        Some(T0),
        "resolved_at is unchanged"
    );
    let authors: Vec<&str> = comments.iter().map(|c| c.author.0.as_str()).collect();
    assert_eq!(
        authors,
        ["p1", "p2", "p1"],
        "both replies are stored in order"
    );
}

fn sentence(id: &str, passages: &[(&str, Range<usize>)]) -> CitedSentence {
    CitedSentence {
        id: id.to_string(),
        passages: passages
            .iter()
            .map(|(key, range)| (key.to_string(), range.clone()))
            .collect(),
    }
}

fn span(id: &str, key: &str, range: Range<usize>, summary: Option<&str>) -> ThreadSpan {
    ThreadSpan {
        id: id.to_string(),
        doc_key: key.to_string(),
        range,
        summary_id: summary.map(str::to_string),
    }
}

fn listed(placement: &SummaryPlacement, sentence: &str) -> Vec<String> {
    placement
        .by_sentence
        .get(sentence)
        .cloned()
        .unwrap_or_default()
}

fn everywhere(placement: &SummaryPlacement) -> Vec<String> {
    let mut all: Vec<String> = placement.by_sentence.values().flatten().cloned().collect();
    all.extend(placement.not_in_summary.iter().cloned());
    all
}

#[test]
fn a_summary_thread_follows_its_sources_across_a_rebuild() {
    let t1 = span("t1", "k", 10..20, Some("S"));
    let (t2a, t2b) = (
        span("t2", "k", 40..50, Some("S")),
        span("t2", "k2", 0..10, Some("S")),
    );
    let other = span("t3", "other", 10..20, None);
    let before = [
        sentence("s-1", &[("k", 0..30)]),
        sentence("s-2", &[("k", 35..55), ("k2", 0..20)]),
    ];
    let all = [t1.clone(), t2a.clone(), t2b, other.clone()];
    let placed = place(&before, &all, "S");
    assert_eq!(listed(&placed, "s-1"), ["t1"]);
    assert_eq!(
        listed(&placed, "s-2"),
        ["t2"],
        "a thread is listed once per sentence"
    );
    assert!(
        !everywhere(&placed).contains(&"t3".to_string()),
        "t3 is not this summary's"
    );

    let k2_removed = place(&before, &[t1.clone(), t2a, other.clone()], "S");
    assert_eq!(
        listed(&k2_removed, "s-2"),
        ["t2"],
        "the remaining anchor still carries t2"
    );

    let rebuilt = place(
        &[sentence("s-9", &[("k", 5..25)])],
        &[t1.clone(), other.clone()],
        "S",
    );
    assert_eq!(
        listed(&rebuilt, "s-9"),
        ["t1"],
        "t1 follows its passage to the new sentence"
    );
    assert!(listed(&rebuilt, "s-1").is_empty());

    let uncited = place(&[sentence("s-10", &[("k", 60..80)])], &[t1, other], "S");
    assert_eq!(uncited.not_in_summary, ["t1"]);
    assert!(uncited.by_sentence.values().all(|ids| ids.is_empty()));
}

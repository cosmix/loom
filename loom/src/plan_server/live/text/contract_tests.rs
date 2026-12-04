//! Contracts for `live::text`: byte-offset hunks on char boundaries, a three-way merge that
//! keeps both sides of an overlap, and range mapping that follows matched words.

use super::diff::{hunks, Hunk};
use super::merge3::merge3;
use super::position::{map_range, MappedRange};
use std::ops::Range;

/// Applies `hunks` in order to `old`, slicing `new` for each hunk's replacement text.
fn apply(old: &str, hunks: &[Hunk], new: &str) -> String {
    let mut out = String::new();
    let mut cursor = 0;
    for hunk in hunks {
        out.push_str(&old[cursor..hunk.old.start]);
        out.push_str(&new[hunk.new.clone()]);
        cursor = hunk.old.end;
    }
    out.push_str(&old[cursor..]);
    out
}

fn on_boundaries(text: &str, range: &Range<usize>) -> bool {
    range.start <= range.end
        && range.end <= text.len()
        && text.is_char_boundary(range.start)
        && text.is_char_boundary(range.end)
}

fn range_of(text: &str, needle: &str) -> Range<usize> {
    let start = text.find(needle).expect("needle present");
    start..start + needle.len()
}

#[test]
fn hunks_stay_on_char_boundaries() {
    let old = "naïve café ☕ ok";
    let new = "naïve cafè ☕ ok!";
    let found = hunks(old, new);
    assert!(!found.is_empty(), "the texts differ, so there are hunks");
    for hunk in &found {
        assert!(
            on_boundaries(old, &hunk.old),
            "old range {:?} splits a char",
            hunk.old
        );
        assert!(
            on_boundaries(new, &hunk.new),
            "new range {:?} splits a char",
            hunk.new
        );
    }
    assert_eq!(apply(old, &found, new), new);
}

#[test]
fn merge3_keeps_both_sides_of_an_overlap() {
    let merged = merge3("one two three\n", "one TWO three\n", "one 2 three\n");
    assert!(merged.text.contains("TWO"), "ours lost: {:?}", merged.text);
    assert!(merged.text.contains('2'), "theirs lost: {:?}", merged.text);
    assert_eq!(merged.text.matches("one").count(), 1, "{:?}", merged.text);
    assert_eq!(merged.text.matches("three").count(), 1, "{:?}", merged.text);
    assert_eq!(merged.overlaps.len(), 1, "{:?}", merged.overlaps);
    let overlap = &merged.text[merged.overlaps[0].clone()];
    assert!(
        overlap.contains("TWO") && overlap.contains('2'),
        "{overlap:?}"
    );

    let clean = merge3("one two three\n", "ONE two three\n", "one two THREE\n");
    assert_eq!(clean.text, "ONE two THREE\n");
    assert!(clean.overlaps.is_empty(), "{:?}", clean.overlaps);
}

#[test]
fn map_range_moves_into_matched_words() {
    let old = "Intro.\n\nThe retention period is ninety days.\n\nEnd.\n";
    let new = "Intro.\n\nRecords are kept; the retention period is ninety days at most.\n\nEnd.\n";

    match map_range(old, new, range_of(old, "retention period")) {
        MappedRange::Moved(range) => assert_eq!(range, range_of(new, "retention period")),
        MappedRange::Kept(range) => panic!("retention period reported Kept at {range:?}"),
        MappedRange::Removed => panic!("retention period survives the rewrite"),
    }

    match map_range(old, new, range_of(old, "End")) {
        MappedRange::Kept(range) => assert_eq!(range, range_of(new, "End")),
        MappedRange::Moved(range) => panic!("End is untouched, got Moved {range:?}"),
        MappedRange::Removed => panic!("End is untouched, got Removed"),
    }

    match map_range(old, new, range_of(old, "The")) {
        MappedRange::Removed => {}
        MappedRange::Kept(range) | MappedRange::Moved(range) => {
            panic!("'The' is gone from new, got {range:?}")
        }
    }
}

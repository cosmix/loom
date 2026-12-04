use std::ops::Range;

use super::diff::{hunks, Hunk};

/// Merged text and the byte ranges where both sides' edits were kept.
#[derive(Debug, PartialEq, Eq)]
pub struct Merge3 {
    pub text: String,
    pub overlaps: Vec<Range<usize>>,
}

/// Applies both sides' edits, keeping the live text first in each overlap.
pub fn merge3(base: &str, ours: &str, theirs: &str) -> Merge3 {
    let mut merged = Merge3 {
        text: String::new(),
        overlaps: Vec::new(),
    };
    if ours == theirs {
        merged.text.push_str(ours);
        return merged;
    }

    let our_edits = hunks(base, ours);
    let their_edits = hunks(base, theirs);
    let (mut our_edits, mut their_edits) = (our_edits.as_slice(), their_edits.as_slice());
    let mut cursor = 0;
    while let (Some(our_edit), Some(their_edit)) = (our_edits.first(), their_edits.first()) {
        if precedes(&our_edit.old, &their_edit.old) {
            let (edit, rest) = our_edits.split_at(1);
            append_hunks(&mut merged.text, base, ours, edit, &mut cursor);
            our_edits = rest;
        } else if precedes(&their_edit.old, &our_edit.old) {
            let (edit, rest) = their_edits.split_at(1);
            append_hunks(&mut merged.text, base, theirs, edit, &mut cursor);
            their_edits = rest;
        } else {
            let (region, our_count, their_count) = overlap_region(our_edits, their_edits);
            let (our_group, our_rest) = our_edits.split_at(our_count);
            let (their_group, their_rest) = their_edits.split_at(their_count);
            merged.text.push_str(&base[cursor..region.start]);
            append_overlap(
                &mut merged,
                project(ours, our_group, &region),
                project(theirs, their_group, &region),
            );
            cursor = region.end;
            (our_edits, their_edits) = (our_rest, their_rest);
        }
    }
    append_hunks(&mut merged.text, base, ours, our_edits, &mut cursor);
    append_hunks(&mut merged.text, base, theirs, their_edits, &mut cursor);
    merged.text.push_str(&base[cursor..]);
    merged
}

fn precedes(left: &Range<usize>, right: &Range<usize>) -> bool {
    // Endpoints are disjoint, except that two insertions at one point overlap.
    left.end <= right.start && !(left.is_empty() && left == right)
}

fn overlap_region(ours: &[Hunk], theirs: &[Hunk]) -> (Range<usize>, usize, usize) {
    let start = ours[0].old.start.min(theirs[0].old.start);
    let mut end = ours[0].old.end.max(theirs[0].old.end);
    let (mut our_count, mut their_count) = (1, 1);
    // Widen the region until all edits connected by overlaps are included.
    loop {
        let previous_end = end;
        extend_overlap(ours, &mut our_count, &mut end);
        extend_overlap(theirs, &mut their_count, &mut end);
        if end == previous_end {
            return (start..end, our_count, their_count);
        }
    }
}

fn extend_overlap(edits: &[Hunk], count: &mut usize, end: &mut usize) {
    while let Some(edit) = edits.get(*count).filter(|edit| edit.old.start < *end) {
        *end = (*end).max(edit.old.end);
        *count += 1;
    }
}

fn project<'a>(side: &'a str, edits: &[Hunk], region: &Range<usize>) -> &'a str {
    let first = &edits[0];
    let last = &edits[edits.len() - 1];
    // Translate the unchanged edges of the region into this side's byte offsets.
    let before = first.old.start - region.start;
    let after = region.end - last.old.end;
    &side[first.new.start - before..last.new.end + after]
}

fn append_overlap(merged: &mut Merge3, ours: &str, theirs: &str) {
    let start = merged.text.len();
    merged.text.push_str(theirs);
    if ours != theirs {
        merged.text.push_str(ours);
        merged.overlaps.push(start..merged.text.len());
    }
}

fn append_hunks(text: &mut String, base: &str, side: &str, edits: &[Hunk], cursor: &mut usize) {
    for edit in edits {
        text.push_str(&base[*cursor..edit.old.start]);
        text.push_str(&side[edit.new.clone()]);
        *cursor = edit.old.end;
    }
}

use std::ops::Range;

use super::position::{map_range, MappedRange};
use crate::plan_server::live::docs::{EditBatch, HunkText};

/// Map an anchor across one ordered batch in LF-normalized UTF-8 byte coordinates.
pub fn map_range_batch(batch: &EditBatch, range: Range<usize>) -> MappedRange {
    if range.start > range.end || range.end > batch.before_len {
        return MappedRange::Removed;
    }
    let hunks = &batch.hunks;
    let first = hunks.partition_point(|h| h.old.end <= range.start);
    let shift = |at| match hunks[..first].last() {
        Some(h) => h.new.end + (at - h.old.end),
        None => at,
    };
    if range.is_empty() {
        return match hunks.get(first) {
            Some(h) if h.old.contains(&range.start) => {
                map_inside(h, range).map_or(MappedRange::Removed, MappedRange::Moved)
            }
            _ => MappedRange::Kept(shift(range.start)..shift(range.end)),
        };
    }
    let count = hunks[first..].partition_point(|h| h.old.start < range.end);
    if count == 0 {
        return MappedRange::Kept(shift(range.start)..shift(range.end));
    }
    let head = &hunks[first];
    let tail = &hunks[first + count - 1];
    if head.old.start <= range.start && range.end <= head.old.end {
        return map_inside(head, range).map_or(MappedRange::Removed, MappedRange::Moved);
    }
    let start = if head.old.start < range.start {
        map_inside(head, range.start..head.old.end).map_or(head.new.end, |r| r.start)
    } else {
        shift(range.start)
    };
    let end = if range.end < tail.old.end {
        map_inside(tail, tail.old.start..range.end).map_or(tail.new.start, |r| r.end)
    } else {
        tail.new.end + (range.end - tail.old.end)
    };
    if start == end {
        MappedRange::Removed
    } else {
        MappedRange::Moved(start..end)
    }
}

fn map_inside(hunk: &HunkText, range: Range<usize>) -> Option<Range<usize>> {
    let local = range.start - hunk.old.start..range.end - hunk.old.start;
    match map_range(&hunk.removed, &hunk.inserted, local) {
        MappedRange::Kept(r) | MappedRange::Moved(r) => {
            Some(hunk.new.start + r.start..hunk.new.start + r.end)
        }
        MappedRange::Removed => None,
    }
}

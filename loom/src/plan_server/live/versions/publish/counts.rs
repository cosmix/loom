use crate::plan_server::live::text::diff::{hunks, Hunk};

/// Lines added and removed from `old` to `new`, diffing only the text between their
/// common whole-line prefix and suffix: a version that changes one line of 1 MB diffs one
/// line. Live publication and the startup reindex both count here, so a row carries the
/// same counts whichever wrote it. The counts can differ from a diff of the whole texts:
/// Patience anchors on lines unique within the diffed range, and a line repeated in a
/// trimmed edge can be unique in what remains.
pub(in super::super) fn line_counts(old: &str, new: &str) -> (u32, u32) {
    let (old, new) = changed_lines(old, new);
    hunk_line_counts(old, new, &hunks(old, new))
}

// Count each affected line once even when the word diff splits it into several hunks.
// A line survives if a single equal region maps it to a whole line on the new side.
fn hunk_line_counts(old: &str, new: &str, changes: &[Hunk]) -> (u32, u32) {
    let mut changes = changes.iter().peekable();
    let (mut old_end, mut new_end) = (0, 0);
    let (mut start, mut old_lines, mut kept) = (0, 0, 0);
    for line in old.split_inclusive('\n') {
        old_lines += 1;
        let end = start + line.len();
        while let Some(h) = changes.next_if(|h| h.old.end <= start) {
            old_end = h.old.end;
            new_end = h.new.end;
        }
        if changes.peek().is_none_or(|h| h.old.start >= end) {
            let at = new_end + (start - old_end);
            let aligned = at == 0 || new.as_bytes()[at - 1] == b'\n';
            if aligned && (line.ends_with('\n') || at + line.len() == new.len()) {
                kept += 1;
            }
        }
        start = end;
    }
    (
        new.split_inclusive('\n').count() as u32 - kept,
        old_lines - kept,
    )
}

fn changed_lines<'a>(old: &'a str, new: &'a str) -> (&'a str, &'a str) {
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let start = a[..common_prefix(a, b)]
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |at| at + 1);
    let (a, b) = (&a[start..], &b[start..]);
    let suffix = common_suffix(a, b);
    // The kept suffix starts after its first newline, a line start on both sides.
    let cut = a[a.len() - suffix..]
        .iter()
        .position(|&byte| byte == b'\n')
        .map_or(0, |at| suffix - at - 1);
    (&old[start..old.len() - cut], &new[start..new.len() - cut])
}

/// Compared a block at a time: slice equality is `memcmp`, fast in debug builds too.
const BLOCK: usize = 4096;

fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    let len = a.len().min(b.len());
    let mut at = 0;
    while at + BLOCK <= len && a[at..at + BLOCK] == b[at..at + BLOCK] {
        at += BLOCK;
    }
    let rest = a[at..len].iter().zip(&b[at..len]);
    at + rest.take_while(|(x, y)| x == y).count()
}

fn common_suffix(a: &[u8], b: &[u8]) -> usize {
    let len = a.len().min(b.len());
    let mut at = 0;
    while at + BLOCK <= len {
        let (a_end, b_end) = (a.len() - at, b.len() - at);
        if a[a_end - BLOCK..a_end] != b[b_end - BLOCK..b_end] {
            break;
        }
        at += BLOCK;
    }
    let (a_end, b_end) = (a.len() - at, b.len() - at);
    let rest = a[..a_end].iter().rev().zip(b[..b_end].iter().rev());
    at + rest.take_while(|(x, y)| x == y).count()
}

#[cfg(test)]
#[path = "counts_tests.rs"]
mod tests;

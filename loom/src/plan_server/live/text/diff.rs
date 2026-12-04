use std::iter::once;
use std::ops::Range;
use std::time::{Duration, Instant};

use similar::{Algorithm, DiffOp, TextDiff};

/// A replacement described by UTF-8 byte ranges in the two input texts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

/// Returns ordered, nonadjacent hunks that transform `old` into `new`.
pub fn hunks(old: &str, new: &str) -> Vec<Hunk> {
    if old == new {
        return Vec::new();
    }

    let deadline = Instant::now() + Duration::from_millis(100);
    let lines = TextDiff::configure()
        .algorithm(Algorithm::Patience)
        .deadline(deadline)
        .diff_lines(old, new);
    let mut result = Vec::new();
    for run in changed_runs(&lines) {
        if run.old.is_empty() || run.new.is_empty() || Instant::now() >= deadline {
            push_hunk(&mut result, run);
            continue;
        }

        let words = TextDiff::configure()
            .deadline(deadline)
            .diff_words(&old[run.old.clone()], &new[run.new.clone()]);
        for word in changed_runs(&words) {
            push_hunk(
                &mut result,
                Hunk {
                    old: run.old.start + word.old.start..run.old.start + word.old.end,
                    new: run.new.start + word.new.start..run.new.start + word.new.end,
                },
            );
        }
    }
    result
}

fn byte_offsets<'a>(tokens: impl Iterator<Item = &'a str>) -> Vec<usize> {
    once(0)
        .chain(tokens.scan(0, |offset, token| {
            *offset += token.len();
            Some(*offset)
        }))
        .collect()
}

fn changed_runs(diff: &TextDiff<'_, '_, str>) -> Vec<Hunk> {
    let old = byte_offsets(diff.iter_old_slices());
    let new = byte_offsets(diff.iter_new_slices());
    let equal_runs = diff.ops().iter().filter_map(|op| match *op {
        DiffOp::Equal {
            old_index,
            new_index,
            len,
        } => Some((old_index, new_index, len)),
        _ => None,
    });
    // A timed-out diff can leave larger gaps. Each gap still replaces the whole
    // unmatched region between two exact matches.
    let end = (diff.old_len(), diff.new_len(), 0);
    let (mut old_start, mut new_start) = (0, 0);
    let mut runs = Vec::new();
    for (old_index, new_index, len) in equal_runs.chain(once(end)) {
        let run = Hunk {
            old: old_start..old[old_index],
            new: new_start..new[new_index],
        };
        if !run.old.is_empty() || !run.new.is_empty() {
            runs.push(run);
        }
        old_start = old[old_index + len];
        new_start = new[new_index + len];
    }
    runs
}

fn push_hunk(hunks: &mut Vec<Hunk>, hunk: Hunk) {
    if let Some(last) = hunks.last_mut() {
        if last.old.end == hunk.old.start && last.new.end == hunk.new.start {
            last.old.end = hunk.old.end;
            last.new.end = hunk.new.end;
            return;
        }
    }
    hunks.push(hunk);
}

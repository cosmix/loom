//! Map UTF-8 byte positions across text edits.

use std::ops::Range;

use super::diff::{hunks, Hunk};
pub use super::position_batch::map_range_batch;

/// Which side of an insertion or a split character a position follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bias {
    Before,
    After,
}

/// A mapped position, or a position inside deleted text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mapped {
    At(usize),
    Removed,
}

/// The fate of a range across an edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MappedRange {
    /// The range survives with only a byte shift.
    Kept(Range<usize>),
    /// The range intersects an edit or follows words within a rewritten passage.
    Moved(Range<usize>),
    /// The marked text could not be located.
    Removed,
}

/// Map a position, following matching words inside a replacement when possible.
///
/// Offsets beyond the end are clamped. A position inside a UTF-8 character is
/// snapped according to its bias.
pub fn map_offset(old: &str, new: &str, offset: usize, bias: Bias) -> Mapped {
    let offset = match bias {
        Bias::Before => old.floor_char_boundary(offset),
        Bias::After => old.ceil_char_boundary(offset.min(old.len())),
    };
    map_point(
        old,
        new,
        locate(&hunks(old, new), offset, bias),
        offset,
        bias,
    )
}

/// Map a selection, keeping insertions at its edges outside the selection.
///
/// Nonempty ranges are clamped and rounded outward to UTF-8 boundaries. Empty
/// ranges follow the right side of an insertion. Reversed inputs are removed.
/// A selection on a line with replaced text is marked moved even when word-level
/// diff refinement locates it exactly.
pub fn map_range(old: &str, new: &str, range: Range<usize>) -> MappedRange {
    if range.start > range.end {
        return MappedRange::Removed;
    }
    let start = old.floor_char_boundary(range.start);
    let end = if range.is_empty() {
        start
    } else {
        old.ceil_char_boundary(range.end.min(old.len()))
    };
    let range = start..end;
    let edits = hunks(old, new);
    let start_location = locate(&edits, start, Bias::After);
    if range.is_empty() {
        return match map_point(old, new, start_location, start, Bias::After) {
            Mapped::At(at) if touched(&edits, &range) => MappedRange::Moved(at..at),
            Mapped::At(at) => MappedRange::Kept(at..at),
            Mapped::Removed => MappedRange::Removed,
        };
    }
    match start_location {
        Location::Inside(hunk) if end <= hunk.old.end => {
            return remap_replaced_range(old, new, range, hunk, &edits)
                .map_or(MappedRange::Removed, MappedRange::Moved);
        }
        _ => {}
    }
    match map_range_hunks(&edits, range.clone()) {
        MappedRange::Kept(mapped) if rewritten_line(old, &edits, &range) => {
            MappedRange::Moved(mapped)
        }
        MappedRange::Moved(mapped) => {
            let start = matched_offset(old, new, start_location, start, Bias::After)
                .unwrap_or(mapped.start);
            let end = matched_offset(
                old,
                new,
                locate(&edits, end, Bias::Before),
                end,
                Bias::Before,
            )
            .unwrap_or(mapped.end);
            MappedRange::Moved(start..end.max(start))
        }
        mapped => mapped,
    }
}

/// Map a range by hunk deltas, projecting endpoints inside a replacement to its edges.
///
/// A range contained by a deletion is removed. Supply consistent, ordered hunks
/// and in-bounds UTF-8 boundary offsets from the original text, since this
/// function has no text to clamp or snap offsets against.
pub fn map_range_hunks(hunks: &[Hunk], range: Range<usize>) -> MappedRange {
    if range.start > range.end {
        return MappedRange::Removed;
    }
    let start = match locate(hunks, range.start, Bias::After) {
        Location::Inside(hunk) if hunk.new.is_empty() && range.end <= hunk.old.end => {
            return MappedRange::Removed;
        }
        Location::Inside(hunk) => hunk.new.start,
        Location::Between(at) => at,
    };
    let end = if range.is_empty() {
        start
    } else {
        match locate(hunks, range.end, Bias::Before) {
            Location::Inside(hunk) => hunk.new.end,
            Location::Between(at) => at,
        }
    };
    let mapped = start..end.max(start);
    if touched(hunks, &range) {
        MappedRange::Moved(mapped)
    } else {
        MappedRange::Kept(mapped)
    }
}

/// Find the unique exact quote, or a unique longest run of at least half its words.
///
/// The hint is retained for callers of this interface and ignored. Ties are ambiguous
/// regardless of proximity to the previous position.
pub fn rematch_quote(text: &str, quote: &str, hint: usize) -> Option<Range<usize>> {
    let _ = hint;
    if quote.is_empty() {
        return None;
    }
    let mut exact = occurrences(text, quote);
    if let Some(first) = exact.next() {
        return exact.next().is_none().then_some(first);
    }
    let quote: Vec<_> = words(quote).collect();
    unique_word_run(text, &quote, quote.len().div_ceil(2))
}

#[derive(Clone, Copy)]
enum Location<'a> {
    Between(usize),
    Inside(&'a Hunk),
}

fn locate(hunks: &[Hunk], offset: usize, bias: Bias) -> Location<'_> {
    let index = hunks.partition_point(|hunk| {
        hunk.old.end < offset
            || (hunk.old.end == offset && (!hunk.old.is_empty() || bias == Bias::After))
    });
    match hunks.get(index) {
        Some(hunk) if offset < hunk.old.start => {
            Location::Between(hunk.new.start.saturating_sub(hunk.old.start - offset))
        }
        Some(hunk) if bias == Bias::Before && offset == hunk.old.start => {
            Location::Between(hunk.new.start)
        }
        Some(hunk) => Location::Inside(hunk),
        None => Location::Between(hunks.last().map_or(offset, |hunk| {
            hunk.new
                .end
                .saturating_add(offset.saturating_sub(hunk.old.end))
        })),
    }
}

fn touched(hunks: &[Hunk], range: &Range<usize>) -> bool {
    if range.is_empty() {
        return matches!(locate(hunks, range.start, Bias::After), Location::Inside(_));
    }
    let first = hunks.partition_point(|hunk| hunk.old.end <= range.start);
    hunks[first..]
        .iter()
        .take_while(|hunk| hunk.old.start < range.end)
        .any(|hunk| !hunk.old.is_empty() || !hunk.new.is_empty())
}

fn map_point(old: &str, new: &str, location: Location<'_>, offset: usize, bias: Bias) -> Mapped {
    match location {
        Location::Between(at) => Mapped::At(at),
        Location::Inside(hunk) if hunk.new.is_empty() => Mapped::Removed,
        Location::Inside(hunk) => {
            Mapped::At(matched_offset(old, new, location, offset, bias).unwrap_or(hunk.new.start))
        }
    }
}

fn rewritten_line(old: &str, edits: &[Hunk], range: &Range<usize>) -> bool {
    // Word refinement retains exact byte positions within a rewritten line.
    let start = old[..range.start]
        .rfind(['\r', '\n'])
        .map_or(0, |at| at + 1);
    let end = if matches!(old.as_bytes()[range.end - 1], b'\r' | b'\n') {
        range.end
    } else {
        old[range.end..]
            .find(['\r', '\n'])
            .map_or(old.len(), |at| range.end + at)
    };
    edits.iter().any(|hunk| {
        !hunk.old.is_empty() && !hunk.new.is_empty() && hunk.old.start < end && start < hunk.old.end
    })
}

fn remap_replaced_range(
    old: &str,
    new: &str,
    range: Range<usize>,
    hunk: &Hunk,
    edits: &[Hunk],
) -> Option<Range<usize>> {
    let quote = &old[range.clone()];
    let replacement = &new[hunk.new.clone()];
    let valid_edges = |candidate: &Range<usize>| {
        (!word_boundary(old, range.start) || word_boundary(new, candidate.start))
            && (!word_boundary(old, range.end) || word_boundary(new, candidate.end))
    };
    let local = occurrences(replacement, quote)
        .map(|found| translate(found, hunk.new.start))
        .filter(valid_edges);
    if let Some(found) = unique(local) {
        return Some(found);
    }
    let inserted = edits.iter().flat_map(|edit| {
        occurrences(&new[edit.new.clone()], quote).map(|found| translate(found, edit.new.start))
    });
    if let Some(found) = unique(inserted.filter(valid_edges)) {
        return Some(found);
    }
    let quote: Vec<_> = words(quote)
        .filter(|word| {
            word_boundary(old, range.start + word.start)
                && word_boundary(old, range.start + word.end())
        })
        .collect();
    unique_word_run(replacement, &quote, 1).map(|found| translate(found, hunk.new.start))
}

fn matched_offset(
    old: &str,
    new: &str,
    location: Location<'_>,
    offset: usize,
    bias: Bias,
) -> Option<usize> {
    let Location::Inside(hunk) = location else {
        return None;
    };
    let source: Vec<_> = words(&old[hunk.old.clone()]).collect();
    let target: Vec<_> = words(&new[hunk.new.clone()]).collect();
    let relative = offset - hunk.old.start;
    let index = match bias {
        Bias::Before => source.iter().rposition(|word| word.start <= relative),
        Bias::After => source.iter().position(|word| relative <= word.end()),
    }?;
    let (run, _) = longest_run(&source, &target, Some(index))?;
    let word = &source[index];
    let within = relative.saturating_sub(word.start).min(word.text.len());
    Some(hunk.new.start + target[run.new_start + (index - run.old_start)].start + within)
}

fn translate(range: Range<usize>, start: usize) -> Range<usize> {
    start + range.start..start + range.end
}

fn occurrences<'a>(text: &'a str, quote: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
    let step = quote.chars().next().map(char::len_utf8);
    let mut from = 0;
    // Advance one character to count overlapping occurrences as ambiguous too.
    std::iter::from_fn(move || {
        let start = from + text[from..].find(quote)?;
        from = start + step?;
        Some(start..start + quote.len())
    })
}

fn unique(mut matches: impl Iterator<Item = Range<usize>>) -> Option<Range<usize>> {
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn word_boundary(text: &str, at: usize) -> bool {
    !(text[..at].chars().next_back().is_some_and(is_word_char)
        && text[at..].chars().next().is_some_and(is_word_char))
}

struct Word<'a> {
    text: &'a str,
    start: usize,
}

impl Word<'_> {
    fn end(&self) -> usize {
        self.start + self.text.len()
    }
}

fn words(text: &str) -> impl Iterator<Item = Word<'_>> {
    let mut chars = text.char_indices().peekable();
    std::iter::from_fn(move || {
        let (start, _) = chars.find(|(_, ch)| is_word_char(*ch))?;
        while chars.next_if(|(_, ch)| is_word_char(*ch)).is_some() {}
        let end = chars.peek().map_or(text.len(), |&(at, _)| at);
        Some(Word {
            text: &text[start..end],
            start,
        })
    })
}

fn unique_word_run(text: &str, source: &[Word<'_>], minimum: usize) -> Option<Range<usize>> {
    if source.is_empty() {
        return None;
    }
    let target: Vec<_> = words(text).collect();
    let (run, unique) = longest_run(source, &target, None)?;
    (unique && run.len >= minimum)
        .then(|| target[run.new_start].start..target[run.new_start + run.len - 1].end())
}

struct WordRun {
    old_start: usize,
    new_start: usize,
    len: usize,
}

fn longest_run(
    source: &[Word<'_>],
    target: &[Word<'_>],
    required_word: Option<usize>,
) -> Option<(WordRun, bool)> {
    let mut ending = vec![0; source.len() + 1];
    let mut best: Option<WordRun> = None;
    let mut unique = true;
    // Traverse backward to keep the preceding row's run length at old_end.
    for (new_end, new) in target.iter().enumerate() {
        for (old_end, old) in source.iter().enumerate().rev() {
            let len = if old.text == new.text {
                ending[old_end] + 1
            } else {
                0
            };
            ending[old_end + 1] = len;
            if len == 0 || best.as_ref().is_some_and(|run| len < run.len) {
                continue;
            }
            let old_start = old_end + 1 - len;
            if required_word.is_some_and(|index| !(old_start..=old_end).contains(&index)) {
                continue;
            }
            let new_start = new_end + 1 - len;
            match &best {
                Some(run) if run.len == len => unique &= run.new_start == new_start,
                _ => {
                    best = Some(WordRun {
                        old_start,
                        new_start,
                        len,
                    });
                    unique = true;
                }
            }
        }
    }
    best.map(|run| (run, unique))
}

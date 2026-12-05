//! Passage coordinates in records are byte offsets in LF-normalised text.

use crate::plan_server::live::text::position::{map_range, MappedRange};
use anyhow::{ensure, Context, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub quote: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Placement {
    Anchored { start: usize, end: usize },
    PassageRemoved,
}

pub fn reanchor(anchor: &Anchor, old_text: &str, new_text: &str) -> Placement {
    let range = anchor.start..anchor.end;
    if range.is_empty() || old_text.get(range.clone()).is_none() {
        return Placement::PassageRemoved;
    }
    // The original quote is kept for display even after edits inside the selection.
    match map_range(old_text, new_text, range) {
        MappedRange::Moved(r) | MappedRange::Kept(r) if !r.is_empty() => Placement::Anchored {
            start: r.start,
            end: r.end,
        },
        _ => Placement::PassageRemoved,
    }
}

/// Validate the browser selection against current text before storing it.
pub fn selection(text: &str, quote: &str, start: u32, end: u32) -> Result<Anchor> {
    ensure!(start < end, "Select a passage first.");
    let start = byte_offset(text, start).context("invalid selection start")?;
    let end = byte_offset(text, end).context("invalid selection end")?;
    ensure!(
        text.get(start..end) == Some(quote),
        "The selected passage changed."
    );
    Ok(Anchor {
        quote: quote.to_owned(),
        start,
        end,
    })
}

fn byte_offset(text: &str, units: u32) -> Option<usize> {
    let mut remaining = usize::try_from(units).ok()?;
    for (offset, ch) in text.char_indices() {
        if remaining == 0 {
            return Some(offset);
        }
        remaining = remaining.checked_sub(ch.len_utf16())?;
    }
    (remaining == 0).then_some(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_selection_utf16_boundaries() {
        assert_eq!(selection("🙂🍐", "🍐", 2, 4).unwrap().start, 4);
        assert!(selection("🙂🍐", "🍐", 1, 4).is_err());
        assert!(selection("🙂🍐", "🙂", 2, 4).is_err());
    }
}

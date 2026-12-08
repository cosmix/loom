//! Sanitizers for agent-written ledger text.

use super::body::{LEGACY_KEYS, META_KEYS};
use crate::fs::knowledge::splice::strip_closing_sequence;
use crate::utils::text::single_line;

/// The longest title, in characters.
const TITLE_CHARS: usize = 80;
/// Hard cut if the first whole words provide too little of a title.
const MIN_WORD_PREFIX: usize = 8;
/// The longest dismissal reason, in characters.
const REASON_CHARS: usize = 200;
/// The title of a finding whose text leaves nothing to title it with.
const UNTITLED: &str = "Untitled finding";
/// Characters that open a heading or a code fence when they start a line.
const BLOCK_OPENERS: [char; 3] = ['#', '`', '~'];

/// `text` cut to at most `max` characters, on a char boundary.
fn cut(text: &str, max: usize) -> &str {
    match text.char_indices().nth(max) {
        Some((end, _)) => &text[..end],
        None => text,
    }
}

/// A heading title of at most 80 characters. A trailing CommonMark closing
/// sequence is dropped (`Fix ###` becomes `Fix`, `C#` stays) so the heading reads back the same
/// title, using the helper the section reader applies.
pub fn title(text: &str) -> String {
    let flat = single_line(text);
    let shortened = flat.chars().count() > TITLE_CHARS;
    let mut head = if shortened {
        title_prefix(&flat)
    } else {
        flat.as_str()
    };
    // The section reader strips a closing sequence from the written heading too, so strip until
    // nothing changes: the title then reads back unchanged.
    loop {
        let stripped = strip_closing_sequence(head).trim_end();
        if stripped.len() == head.len() {
            break;
        }
        head = stripped;
    }
    if head.is_empty() {
        UNTITLED.to_owned()
    } else if shortened {
        format!("{head}…")
    } else {
        head.to_owned()
    }
}

fn title_prefix(flat: &str) -> &str {
    let head = cut(flat, TITLE_CHARS - 1);
    if flat[head.len()..].starts_with(' ') {
        return head;
    }
    head.rsplit_once(' ')
        .map(|(prefix, _)| prefix)
        .filter(|prefix| prefix.chars().count() >= MIN_WORD_PREFIX)
        .unwrap_or(head)
        .trim_end()
}

/// Whether `text` starts with something that needs the escape: a character that opens a heading
/// (`#`) or a code fence (`` ` `` or `~`), a metadata key (the entry reader takes it as metadata
/// when it opens the text), or a backslash, so that [`unescape`] strips only the escape itself.
fn opens_structure(text: &str) -> bool {
    text.starts_with(BLOCK_OPENERS)
        || text.starts_with('\\')
        || META_KEYS
            .iter()
            .chain(&LEGACY_KEYS)
            .any(|key| text.starts_with(key))
}

/// The text paragraph: the whole text on one line, with a leading backslash when it starts with
/// something `opens_structure` names, so a finding never changes the ledger's structure.
pub fn paragraph(text: &str) -> String {
    let flat = single_line(text);
    if opens_structure(&flat) {
        format!("\\{flat}")
    } else {
        flat
    }
}

/// Undo the escape [`paragraph`] adds.
pub(super) fn unescape(text: &str) -> String {
    let text = text.trim();
    // Exactly one backslash is the escape; a second one belongs to the text.
    match text.strip_prefix('\\') {
        Some(rest) if opens_structure(rest) => rest.to_owned(),
        _ => text.to_owned(),
    }
}

/// A dismissal reason: format characters dropped, controls and whitespace collapsed,
/// trimmed, at most 200 characters. `None` when nothing is left.
pub fn reason(text: &str) -> Option<String> {
    let flat = single_line(text);
    let reason = cut(&flat, REASON_CHARS).trim_end();
    (!reason.is_empty()).then(|| reason.to_owned())
}

/// Clamp the prose without losing the trailing balanced citation.
pub(super) fn closure(text: &str) -> String {
    let text = text.trim();
    if let Some((why, citation)) = split_citation(text) {
        let why = single_line(why);
        let citation: String = citation
            .chars()
            .filter(|&c| !crate::context::format_chars::is_format(c))
            .map(|c| {
                if c.is_control() || c.is_whitespace() {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        let overhead = "closed: ".len() + citation.chars().count() + 1;
        let budget = REASON_CHARS.saturating_sub(overhead).max(1);
        if !why.is_empty() {
            return format!("{} {citation}", cut(&why, budget).trim_end());
        }
    }
    reason(text).unwrap_or_default()
}

fn split_citation(text: &str) -> Option<(&str, &str)> {
    if !text.ends_with(')') {
        return None;
    }
    let mut depth = 0;
    for (index, c) in text.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    if text[..index].ends_with(char::is_whitespace) {
                        return Some((text[..index].trim_end(), &text[index..]));
                    }
                    break;
                }
            }
            _ => {}
        }
    }
    let (why, citation) = text.rsplit_once(" (")?;
    Some((why.trim_end(), &text[text.len() - citation.len() - 1..]))
}

#[cfg(test)]
mod normalization_tests {
    use super::{paragraph, reason, title};
    use crate::planning::findings::{entry_text, Finding, FindingStatus};

    #[test]
    fn finding_fields_drop_format_characters_and_collapse_whitespace() {
        let value = "  a\u{202e}\u{200b}\n\t  b\u{7}c  ";
        assert_eq!(title(value), "a b c");
        assert_eq!(paragraph(value), "a b c");
        assert_eq!(reason(value).as_deref(), Some("a b c"));
        assert_eq!(title("a\nb\r\nc"), "a b c");
        assert_eq!(
            reason("too\u{7} late\n now").as_deref(),
            Some("too late now")
        );
        assert_eq!(paragraph("\u{200b}# Heading"), "\\# Heading");
        let rendered = entry_text(&Finding {
            id: "F-1".into(),
            title: value.into(),
            where_: Some(value.into()),
            source: Some(value.into()),
            status: FindingStatus::Closed(value.into()),
            text: value.into(),
            ..Finding::default()
        });
        assert_eq!(
            rendered,
            "## F-1 a b c\n\nWhere: a b c\nSource: a b c\nImportance: normal\n\
             Status: closed: a b c\n\na b c\n"
        );
    }

    #[test]
    fn format_only_status_details_are_invalid() {
        let detail = "\u{202e}\u{200b}".to_owned();
        assert!(!FindingStatus::Closed(detail.clone()).is_valid());
        assert_eq!(FindingStatus::Dropped(detail).render(), "dropped");
    }
}

//! One plain line of a message or a reply, for the chat list's last-message line.

use super::compose::without_mentions;
use crate::plan_session::input::{sanitize, slash_line};

/// The most characters of text an excerpt keeps; a longer one ends with `…` after them.
pub const EXCERPT_CHARS: usize = 140;

/// The most characters of one line that are read. An excerpt keeps `EXCERPT_CHARS` of reduced
/// text, so the first line's opening is all that can show; the rest of a longer line (a pasted
/// minified file, a hostile message) is never scanned. Revisit if a link target routinely
/// outgrows this and leaves its markup in the excerpt.
const LINE_WINDOW_CHARS: usize = 1024;

/// The words of a person's message. A slash command (with or without an `@claude` before it)
/// shows its name only: what follows it is the command's input, which the list does not repeat.
pub fn message_excerpt(text: &str) -> String {
    let plain = sanitize(&without_mentions(text));
    match slash_line(&plain) {
        Some((name, _)) => format!("/{name}"),
        None => excerpt(text),
    }
}

/// The markdown reduced to its words on one line: a code fence keeps its first line, a link its
/// text, and headings, quotes, list markers, tables and emphasis lose their syntax. Whitespace is
/// collapsed and the line cut at [`EXCERPT_CHARS`] characters. This is a line-by-line reduction,
/// not a markdown parser: unusual nesting may leave a stray marker.
pub fn excerpt(markdown: &str) -> String {
    let mut words = String::new();
    let mut fence: Option<bool> = None;
    for line in markdown.lines() {
        let line = window(line.trim());
        if line.starts_with("```") || line.starts_with("~~~") {
            fence = match fence {
                Some(_) => None,
                None => Some(false),
            };
            continue;
        }
        let plain = match fence {
            // Inside a fence only its first non-empty line stands for the code.
            Some(true) => continue,
            Some(false) if !line.is_empty() => {
                fence = Some(true);
                line.to_owned()
            }
            Some(false) => continue,
            None => match block_text(line) {
                Some(text) => inline_text(&text),
                None => continue,
            },
        };
        append_words(&mut words, &plain);
        if words.chars().count() > EXCERPT_CHARS {
            break;
        }
    }
    cut(words)
}

/// The line without its block syntax, or `None` for a line that holds none of the text: blank,
/// a rule or a table's separator row.
fn block_text(line: &str) -> Option<String> {
    let mut text = line;
    while let Some(rest) = text.strip_prefix('>') {
        text = rest.trim_start();
    }
    if text.trim_matches(['-', '*', '_', '|', ':', ' ']).is_empty() && text.len() >= 3 {
        return None;
    }
    let text = text.trim_start_matches('#').trim_start();
    let text = list_item_text(text);
    let text = text
        .strip_prefix("[ ] ")
        .or_else(|| text.strip_prefix("[x] "))
        .or_else(|| text.strip_prefix("[X] "))
        .unwrap_or(text);
    let text = if text.starts_with('|') {
        text.replace('|', " ")
    } else {
        text.to_owned()
    };
    (!text.trim().is_empty()).then_some(text)
}

fn list_item_text(text: &str) -> &str {
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = text.strip_prefix(marker) {
            return rest;
        }
    }
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    let rest = &text[digits..];
    if digits > 0 {
        for marker in [". ", ") "] {
            if let Some(rest) = rest.strip_prefix(marker) {
                return rest;
            }
        }
    }
    text
}

/// The first [`LINE_WINDOW_CHARS`] characters of `line`, cut on a char boundary.
fn window(line: &str) -> &str {
    match line.char_indices().nth(LINE_WINDOW_CHARS) {
        Some((end, _)) => &line[..end],
        None => line,
    }
}

/// Links and images to their text, inline code to its content, emphasis marks dropped. An
/// underscore inside a word (`snake_case`) is part of the word and stays.
fn inline_text(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let next_close = next_index(&chars, ']');
    let next_paren = next_index(&chars, ')');
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '`' | '*' | '~' => {}
            '_' => {
                let inside_word = i > 0
                    && chars[i - 1].is_alphanumeric()
                    && chars.get(i + 1).is_some_and(|n| n.is_alphanumeric());
                if inside_word {
                    out.push(c);
                }
            }
            '!' if chars.get(i + 1) == Some(&'[') => {}
            '[' => {
                if let Some((close, next)) = link_span(&chars, &next_close, &next_paren, i) {
                    let label: String = chars[i + 1..close].iter().collect();
                    out.push_str(&inline_text(&label));
                    i = next;
                    continue;
                }
                out.push(c);
            }
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

/// For each index, where `target` next occurs at or after it (`chars.len()` when it does not):
/// the lookups of [`link_span`] stay constant-time however many `[` a line holds.
fn next_index(chars: &[char], target: char) -> Vec<usize> {
    let mut next = vec![chars.len(); chars.len() + 1];
    for i in (0..chars.len()).rev() {
        next[i] = if chars[i] == target { i } else { next[i + 1] };
    }
    next
}

/// For the `[` at `chars[open]`: the index of its `]` and the index after the `(target)` that
/// follows; `None` when no `](...)` follows the label.
fn link_span(
    chars: &[char],
    next_close: &[usize],
    next_paren: &[usize],
    open: usize,
) -> Option<(usize, usize)> {
    let close = next_close[open];
    if chars.get(close + 1) != Some(&'(') {
        return None;
    }
    let end = next_paren[close + 2];
    (end < chars.len()).then_some((close, end + 1))
}

fn append_words(words: &mut String, text: &str) {
    for word in text.split_whitespace() {
        if !words.is_empty() {
            words.push(' ');
        }
        words.push_str(word);
    }
}

fn cut(words: String) -> String {
    match words.char_indices().nth(EXCERPT_CHARS) {
        Some((end, _)) => format!("{}…", words[..end].trim_end()),
        None => words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_markdown_reduces_to_its_words() {
        let text = "## Plan\n\nThe **fix** is in [`a_file.rs`](https://x.test/a) and _most_ of it\n- one\n- [ ] two\n1. three\n> quoted";
        assert_eq!(
            excerpt(text),
            "Plan The fix is in a_file.rs and most of it one two three quoted"
        );
    }

    #[test]
    fn test_code_fence_keeps_its_first_line() {
        let text = "Run this:\n```sh\ncargo test --lib\nrm -rf x\n```\nThen look.";
        assert_eq!(excerpt(text), "Run this: cargo test --lib Then look.");
        assert_eq!(excerpt("```\n\n  \nlet x = 1;\nmore\n```"), "let x = 1;");
        assert_eq!(excerpt("```rs\nunclosed"), "unclosed");
    }

    #[test]
    fn test_images_tables_and_rules_reduce_to_text() {
        let text = "![diagram](d.png) shows\n---\n| a | b |\n|---|---|\n| 1 | 2 |";
        assert_eq!(excerpt(text), "diagram shows a b 1 2");
        assert_eq!(
            excerpt("see [not a link] and [x]"),
            "see [not a link] and [x]"
        );
    }

    #[test]
    fn test_long_text_is_cut_on_a_char_boundary() {
        let long = "é".repeat(300);
        let cut = excerpt(&long);
        assert_eq!(cut.chars().count(), EXCERPT_CHARS + 1);
        assert!(cut.ends_with('…'));
        let exact = "a".repeat(EXCERPT_CHARS);
        assert_eq!(excerpt(&exact), exact);
        let words = "word ".repeat(100);
        assert!(excerpt(&words).ends_with("word…"));
    }

    #[test]
    fn test_hostile_long_line_costs_a_window_not_the_line() {
        // Each of these made `link_label` rescan the rest of the line for every `[`.
        let started = std::time::Instant::now();
        for unit in ["[", "[a](", "[a]", "![", "[[a](b)]("] {
            let hostile = unit.repeat(100_000 / unit.len());
            let one_window = unit.repeat(LINE_WINDOW_CHARS / unit.len());
            assert_eq!(excerpt(&hostile), excerpt(&one_window), "unit {unit:?}");
            assert_eq!(message_excerpt(&hostile), excerpt(&one_window));
        }
        assert!(excerpt(&"[".repeat(100_000)).ends_with('…'));
        // Generous: the unbounded scan takes minutes in a debug build.
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn test_window_cuts_on_a_char_boundary_and_keeps_later_lines_out() {
        let wide = format!("{}\nnext", "é".repeat(LINE_WINDOW_CHARS + 10));
        let cut = excerpt(&wide);
        assert_eq!(cut.chars().count(), EXCERPT_CHARS + 1);
        assert!(!cut.contains("next"));
        let long_target = format!("[label](https://x.test/{})", "a".repeat(200));
        assert_eq!(excerpt(&long_target), "label");
    }

    #[test]
    fn test_blank_text_has_no_excerpt() {
        assert_eq!(excerpt(" \n\n"), "");
        assert_eq!(excerpt("```\n```"), "");
    }

    #[test]
    fn test_slash_command_shows_its_name_only() {
        assert_eq!(message_excerpt("/loom-review secret args"), "/loom-review");
        assert_eq!(message_excerpt("  /review"), "/review");
        assert_eq!(message_excerpt("@claude /compact mail@x.dev"), "/compact");
        assert_eq!(message_excerpt("see /review"), "see /review");
    }
}

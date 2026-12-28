//! How a comma-separated list key reads on screen: a count where the whole
//! value will not fit, and one entry per line in the tall panel.

use ratatui::text::{Line, Span};

use super::super::theme;
use crate::commands::status::ui::tui::ledger::text::{text_width, truncate};
use crate::fs::sensitive::split_list;
use crate::user_config::keys::ValueKind;

fn count_word(count: usize) -> String {
    format!("{count} {}", if count == 1 { "entry" } else { "entries" })
}

/// A value for a tier cell `width` cells wide. A list that would be cut, or
/// would run into the next cell, is counted instead; an empty one is `none`.
pub(super) fn tier_value(kind: &ValueKind, value: String, width: u16) -> String {
    if !matches!(kind, ValueKind::List) {
        return value;
    }
    match split_list(&value).count() {
        0 => "none".to_owned(),
        count if text_width(&value) >= usize::from(width) => count_word(count),
        _ => value,
    }
}

/// One line per entry in at most `room` lines, the last of them saying how
/// many did not fit.
pub(super) fn entry_lines(raw: &str, width: usize, room: usize) -> Vec<Line<'static>> {
    let all: Vec<&str> = split_list(raw).collect();
    if room == 0 {
        return Vec::new();
    }
    if all.is_empty() {
        return vec![Line::from(Span::styled("no entries", theme::secondary()))];
    }
    let shown = if all.len() <= room {
        all.len()
    } else {
        room - 1
    };
    let mut lines: Vec<Line<'static>> = all[..shown]
        .iter()
        .map(|entry| Line::from(Span::styled(truncate(entry, width), theme::primary())))
        .collect();
    if shown < all.len() {
        lines.push(Line::from(Span::styled(
            format!("… {} more", all.len() - shown),
            theme::secondary(),
        )));
    }
    lines
}

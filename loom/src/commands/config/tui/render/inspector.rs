//! The selected key's detail: its help, its type, and all three tiers at once.
//!
//! The three tiers are the point of it. They say which file sets the key,
//! which tier the daemon actually reads, and what loom would fall back to —
//! the questions an operator otherwise answers by opening two files.
//!
//! [`render_panel`] is the tall column beside the table. On a narrow terminal,
//! or one too short for the panel to hold the selected key's waiting figure,
//! [`render_strip`] puts the help and facts on two lines under the table, with
//! room below them for that figure.

use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Block, Padding, Paragraph, Wrap},
    Frame,
};

use super::super::state::{ConfigRow, ConfigState, Scope, Source, SCOPES};
use super::super::theme;
use super::list;
use crate::commands::status::ui::tui::ledger::text::{cut_line, padded, spans_width, text_width};
use crate::user_config::keys::ValueKind;

/// The tier column's width, which the three tier lines align on.
const TIER_WIDTH: u16 = 10;
/// The value column's width on a tier line.
const VALUE_WIDTH: u16 = 11;
/// The source column's width, so the `◆` lands in the same place every row.
const SOURCE_WIDTH: u16 = 11;
/// The tier block: one blank line and the three tiers.
const TIER_HEIGHT: u16 = 4;
/// The closing block: the editing destination and all pending save targets.
const WRITE_HEIGHT: u16 = 2;
/// Two borders and two content rows, before any waiting figure.
const INSPECTOR_HEIGHT: u16 = 4;

/// Render the tall panel beside the table.
pub(super) fn render_panel(frame: &mut Frame, area: Rect, state: &ConfigState) {
    let row = state.selected_row();
    let block = key_block(row);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    // Three stacked areas rather than one paragraph: the summary has to wrap,
    // and `Wrap { trim: true }` strips leading whitespace, which would pull
    // the tier lines out of their columns. The tier block is anchored from the
    // bottom because ratatui gives no public way to ask how tall a wrap came
    // out, and a tier block that moves with the length of the help text is
    // harder to read than one that never moves at all.
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(TIER_HEIGHT),
            Constraint::Length(WRITE_HEIGHT),
        ])
        .split(inner);
    frame.render_widget(
        Paragraph::new(panel_summary(state, areas[0])).wrap(Wrap { trim: true }),
        areas[0],
    );
    frame.render_widget(Paragraph::new(tier_lines(row, state.scope())), areas[1]);
    frame.render_widget(
        Paragraph::new(write_line(state)).wrap(Wrap { trim: true }),
        areas[2],
    );
}

/// The summary, followed for a list key by as many of the active scope's
/// entries (the buffer's while editing) as `area` has rows left for.
fn panel_summary(state: &ConfigState, area: Rect) -> Vec<Line<'static>> {
    let row = state.selected_row();
    let mut lines = summary_lines(row);
    if !matches!(row.spec().kind, ValueKind::List) {
        return lines;
    }
    let raw = state
        .edit_buffer()
        .map(str::to_owned)
        .or_else(|| row.displayed_text(state.scope()));
    if let Some(raw) = raw {
        let width = usize::from(area.width);
        // The help as wrapped, then the blank line and the kind.
        let used = wrapped_rows(row.spec().help, width).saturating_add(2);
        let room = usize::from(area.height.saturating_sub(used));
        lines.extend(list::entry_lines(&raw, width, room));
    }
    lines
}

/// Whether a panel `width` by `height` shows everything it must. Only a waiting
/// figure can be too tall for it: the panel clips its summary to the rows the
/// tier and write blocks leave.
pub(super) fn panel_holds(row: &ConfigRow, width: u16, height: u16) -> bool {
    if row.figure().is_none() {
        return true;
    }
    // The block takes one border cell and one padding cell on each side.
    let inner_width = usize::from(width.saturating_sub(4));
    let summary = summary_lines(row).iter().fold(0u16, |rows, line| {
        let text: String = line.spans.iter().map(|span| &*span.content).collect();
        rows.saturating_add(wrapped_rows(&text, inner_width).max(1))
    });
    // Two more rows for the top and bottom borders.
    summary.saturating_add(TIER_HEIGHT + WRITE_HEIGHT + 2) <= height
}

/// Render the condensed strip under the table, for a frame too narrow or too
/// short to carry a second column.
pub(super) fn render_strip(frame: &mut Frame, area: Rect, state: &ConfigState) {
    let row = state.selected_row();
    let block = key_block(row);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(
        Paragraph::new(vec![
            strip_help(row, inner.width),
            strip_facts(row, state, inner.width),
        ]),
        inner,
    );
    if let Some(figure) = row.figure().filter(|_| inner.height > 2) {
        let figure_area = Rect::new(inner.x, inner.y + 2, inner.width, inner.height - 2);
        frame.render_widget(
            Paragraph::new(Span::styled(figure, theme::secondary())).wrap(Wrap { trim: true }),
            figure_area,
        );
    }
}

/// Reserve room below the two fixed content rows for the wrapped figure.
pub(in super::super) fn strip_height(row: &ConfigRow, width: u16) -> u16 {
    // The block takes one border cell and one padding cell on each side.
    let inner_width = usize::from(width.saturating_sub(4));
    let figure_rows = row
        .figure()
        .map_or(0, |figure| wrapped_rows(figure, inner_width));
    INSPECTOR_HEIGHT.saturating_add(figure_rows)
}

fn wrapped_rows(text: &str, width: usize) -> u16 {
    if width == 0 {
        return 0;
    }
    let mut rows = 0;
    let mut used = 0;
    for word in text.split_whitespace() {
        let word_width = text_width(word);
        if word_width > width {
            rows += usize::from(used > 0) + word_width.div_ceil(width);
            used = 0;
        } else if used == 0 {
            used = word_width;
        } else if used + 1 + word_width <= width {
            used += 1 + word_width;
        } else {
            rows += 1;
            used = word_width;
        }
    }
    u16::try_from(rows + usize::from(used > 0)).unwrap_or(u16::MAX)
}

/// The bordered block both forms sit in, titled with the key's full dotted
/// name — the one place on the screen it still appears now that the table
/// shows bare field names.
///
/// Padded a column in, so its text does not sit against the border the way no
/// other block's does.
fn key_block(row: &ConfigRow) -> Block<'static> {
    theme::block(Line::from(Span::styled(
        format!(" {} ", row.spec().name),
        theme::emphasis(theme::GOLD),
    )))
    .padding(Padding::horizontal(1))
}

/// The strip's first line: the key's description, with an enum's variants
/// appended when both fit.
fn strip_help(row: &ConfigRow, width: u16) -> Line<'static> {
    let mut spans = vec![Span::styled(row.spec().help, theme::primary())];
    if let ValueKind::Enum(variants) = &row.spec().kind {
        let variants = format!("  {}", variants.join(" · "));
        if spans_width(&spans) + text_width(&variants) <= usize::from(width) {
            spans.push(Span::styled(variants, theme::secondary()));
        }
    }
    cut_line(Line::from(spans), width)
}

/// The strip's second line: the kind, all three tiers, the built-in default,
/// and the staged scopes `s` writes, separated by rules — the same facts the panel
/// stacks, laid flat.
///
/// The write segment is laid out FIRST and its width reserved out of the
/// budget, because it is the one segment that must never drop: dropping it
/// would leave `s` a guess again. Everything else is cut to fit whatever room
/// is left, from the right — built-in first, then the tiers — through the
/// same `cut_line` every other narrow-width degradation on this screen goes
/// through. A final pass over the assembled line is only a safety net: the
/// two pieces already sum to at most `width`.
fn strip_facts(row: &ConfigRow, state: &ConfigState, width: u16) -> Line<'static> {
    let write = strip_write(state);
    let room = (usize::from(width).saturating_sub(spans_width(&write))) as u16;

    let mut spans = vec![Span::styled(
        kind_word(&row.spec().kind),
        theme::secondary(),
    )];
    for scope in SCOPES {
        spans.push(separator());
        spans.extend(strip_tier(row, scope));
    }
    spans.push(separator());
    spans.push(Span::styled("built-in ", theme::secondary()));
    spans.push(Span::styled(built_in_value(row), theme::primary()));

    let mut spans = cut_line(Line::from(spans), room).spans;
    spans.extend(write);
    cut_line(Line::from(spans), width)
}

/// One tier on the strip: `{tier} {value} {source}`, with `◆` when this is the
/// tier in force, or `{tier} —` when the scope has no value for the key.
fn strip_tier(row: &ConfigRow, scope: Scope) -> Vec<Span<'static>> {
    let mut spans = vec![Span::styled(
        format!("{} ", scope.word()),
        theme::plain(theme::scope_color(scope)),
    )];
    let Some(value) = row.displayed(scope) else {
        spans.push(Span::styled("—", theme::secondary()));
        return spans;
    };
    let source = row.source(scope);
    let value = list::tier_value(&row.spec().kind, value.to_string(), VALUE_WIDTH);
    spans.push(Span::styled(format!("{value} "), theme::primary()));
    spans.push(Span::styled(
        source.label(),
        if source == Source::Set {
            theme::written()
        } else {
            theme::secondary()
        },
    ));
    if row.in_force().is(scope) {
        spans.push(Span::styled(" ◆", theme::written()));
    }
    spans
}

/// The strip's closing segment names every scope with a pending write.
fn strip_write(state: &ConfigState) -> Vec<Span<'static>> {
    let targets = save_scopes(state);
    vec![
        separator(),
        Span::styled("s", theme::key_hint()),
        Span::styled(" → ", theme::secondary()),
        Span::styled(targets, theme::primary()),
    ]
}

/// Scope names are short enough to survive the strip's narrow layout; paths
/// live in the scope tabs and the tall inspector.
fn save_scopes(state: &ConfigState) -> &'static str {
    match state.staged_counts() {
        (0, 0) => "no pending edits",
        (0, _) => "project",
        (_, 0) => "user",
        (_, _) => "user + project",
    }
}

/// The rule that separates the strip's segments.
fn separator() -> Span<'static> {
    Span::styled(" · ", theme::rule())
}

/// The key's description, type, and any waiting figure.
fn summary_lines(row: &ConfigRow) -> Vec<Line<'static>> {
    let mut lines = vec![
        Line::from(Span::styled(row.spec().help, theme::primary())),
        Line::default(),
        meta_line("kind", kind_word(&row.spec().kind).to_owned()),
    ];
    if let ValueKind::Enum(variants) = &row.spec().kind {
        lines.push(meta_line("variants", variants.join(" · ")));
    }
    if let Some(figure) = row.figure() {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            figure.to_owned(),
            theme::secondary(),
        )));
    }
    lines
}

/// One `label  value` line of the type block.
fn meta_line(label: &'static str, value: String) -> Line<'static> {
    Line::from(vec![
        Span::styled(padded(label, TIER_WIDTH), theme::secondary()),
        Span::styled(value, theme::primary()),
    ])
}

/// The registry kind, in the words the operator sees elsewhere in loom.
fn kind_word(kind: &ValueKind) -> &'static str {
    match kind {
        ValueKind::Bool => "bool",
        ValueKind::Number => "number",
        ValueKind::String => "text",
        ValueKind::List => "list",
        ValueKind::Enum(_) => "enum",
    }
}

/// The three tiers: both files and the built-in under them.
fn tier_lines(row: &ConfigRow, active: Scope) -> Vec<Line<'static>> {
    let mut lines = vec![Line::default()];
    for scope in SCOPES {
        lines.push(tier_line(row, scope, active));
    }
    lines.push(Line::from(vec![
        Span::raw("  "),
        Span::styled(padded("built-in", TIER_WIDTH), theme::secondary()),
        Span::styled(padded(&built_in_value(row), VALUE_WIDTH), theme::primary()),
    ]));
    lines
}

fn built_in_value(row: &ConfigRow) -> String {
    list::tier_value(&row.spec().kind, row.built_in().to_string(), VALUE_WIDTH)
}

/// One tier: the scope the keyboard is on is marked, the tier in force is
/// marked separately — they are different questions and often different rows.
fn tier_line(row: &ConfigRow, scope: Scope, active: Scope) -> Line<'static> {
    let value = row.displayed(scope).map_or_else(
        || "—".to_owned(),
        |value| list::tier_value(&row.spec().kind, value.to_string(), VALUE_WIDTH),
    );
    Line::from(vec![
        Span::styled(if scope == active { "▸ " } else { "  " }, theme::staged()),
        Span::styled(
            padded(scope.word(), TIER_WIDTH),
            theme::emphasis(theme::scope_color(scope)),
        ),
        Span::styled(padded(&value, VALUE_WIDTH), theme::primary()),
        Span::styled(
            padded(row.source(scope).label(), SOURCE_WIDTH),
            theme::secondary(),
        ),
        Span::styled(
            if row.in_force().is(scope) { "◆" } else { " " },
            theme::written(),
        ),
    ])
}

/// The active editing file and every scope with staged edits. The scope tabs
/// show each file's full path; this fixed-width panel keeps their names visible.
fn write_line(state: &ConfigState) -> Vec<Line<'static>> {
    let editing = match state.active_path() {
        Some(path) => format!(
            "editing {}: {}",
            state.scope().word(),
            super::tail(path, 18)
        ),
        None => "editing project: unavailable".to_owned(),
    };
    let saving = format!("s writes: {}", save_scopes(state));
    vec![Line::from(editing), Line::from(saving)]
}

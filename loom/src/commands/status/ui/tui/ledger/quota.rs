//! The provider quota line in the ledger footer: one meter per usage window with its
//! reset countdown, a dimmed "no reading" placeholder for Claude or Codex when it has no
//! data while the other has (agy shows only once a reading exists), and right-aligned notes
//! when a provider's data is stale or errored.

use ratatui::{
    style::Style,
    text::{Line, Span},
};

use super::text::{cut_line, spans_width, text_width, truncate};
use super::tokens_pane::quota_left_text;
use crate::commands::status::ui::theme::Theme;
use crate::quota::{
    age_secs, format_reset, reset_text, ProviderQuota, QuotaSnapshot, QuotaWindow, WindowKind,
    STALE_AFTER_SECS,
};
use crate::tokens::{QuotaLeft, QuotaProvider};

/// Width at which the quota line shows its richest layout.
const QUOTA_FULL_WIDTH: u16 = 120;

/// Narrowest width at which six-segment bars and countdowns are laid out.
pub const MEDIUM_WIDTH: u16 = 90;

/// What a provider without data shows in place of its windows.
const NO_READING: &str = "no reading";

/// Cells kept clear between the meters and the suffixes, and between suffixes.
const SUFFIX_GAP: usize = 2;
/// Fewest cells a suffix is shown truncated into rather than dropped.
const SUFFIX_MIN_CELLS: usize = 16;

/// How much of each window the quota line shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaLayout {
    /// Bar length in cells; `0` renders the percentage alone.
    pub bar: u16,
    /// Whether the reset countdown follows the percentage.
    pub countdown: bool,
}

const FULL: QuotaLayout = QuotaLayout {
    bar: 8,
    countdown: true,
};
const MEDIUM: QuotaLayout = QuotaLayout {
    bar: 6,
    countdown: true,
};
const COMPACT: QuotaLayout = QuotaLayout {
    bar: 0,
    countdown: true,
};
const NARROW: QuotaLayout = QuotaLayout {
    bar: 0,
    countdown: false,
};

/// Every layout the line can fall back to, richest first.
const LAYOUTS: [QuotaLayout; 4] = [FULL, MEDIUM, COMPACT, NARROW];

/// Whether any provider has cached quota data to show.
pub fn has_quota(snapshot: &QuotaSnapshot) -> bool {
    snapshot.claude.is_some() || snapshot.codex.is_some() || snapshot.agy.is_some()
}

/// The richest layout a terminal of `width` cells is allowed to show.
pub fn quota_layout(width: u16) -> QuotaLayout {
    if width >= QUOTA_FULL_WIDTH {
        FULL
    } else if width >= MEDIUM_WIDTH {
        MEDIUM
    } else {
        NARROW
    }
}

/// Build the quota line for `width` cells: the meters in the richest layout that
/// fits the data, then the stale and error notes that fit after them. `left` adds the
/// time-left estimate after a provider's five-hour window in the wider layouts.
pub fn quota_line(
    snapshot: &QuotaSnapshot,
    left: &[QuotaLeft],
    now: i64,
    width: u16,
) -> Line<'static> {
    let mut spans = fitting_meters(snapshot, left, now, width);
    append_suffixes(&mut spans, suffix_texts(snapshot, now), width);
    cut_line(Line::from(spans), width)
}

/// The meters in the richest layout at or below the width's tier whose content fits;
/// the narrowest layout when nothing does.
fn fitting_meters(
    snapshot: &QuotaSnapshot,
    left: &[QuotaLeft],
    now: i64,
    width: u16,
) -> Vec<Span<'static>> {
    let ceiling = quota_layout(width);
    let mut spans = Vec::new();
    for layout in LAYOUTS
        .into_iter()
        .filter(|layout| layout.bar <= ceiling.bar && (ceiling.countdown || !layout.countdown))
    {
        // The time-left estimate never costs the layout its bars: drop it before the layout.
        spans = meter_spans(snapshot, left, now, layout);
        if spans_width(&spans) > usize::from(width) {
            spans = meter_spans(snapshot, &[], now, layout);
        }
        if spans_width(&spans) <= usize::from(width) {
            break;
        }
    }
    spans
}

fn meter_spans(
    snapshot: &QuotaSnapshot,
    left: &[QuotaLeft],
    now: i64,
    layout: QuotaLayout,
) -> Vec<Span<'static>> {
    let mut spans = vec![Span::raw(" ")];
    let mut providers = vec![
        ("claude", QuotaProvider::Claude, &snapshot.claude),
        ("codex", QuotaProvider::Codex, &snapshot.codex),
    ];
    // agy is drawn only when a reading exists, so it never gets a ghost meter.
    if snapshot.agy.is_some() {
        providers.push(("agy", QuotaProvider::Agy, &snapshot.agy));
    }
    for (index, (name, provider, quota)) in providers.into_iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled(" │ ", Theme::dimmed()));
        }
        match quota {
            Some(quota) => {
                let estimate = left.iter().find(|entry| entry.provider == provider);
                spans.extend(provider_spans(name, quota, estimate, now, layout));
            }
            None => spans.extend(ghost_spans(name, layout)),
        }
    }
    spans
}

/// A provider with no reading, dimmed throughout: an empty bar and the words where the
/// layout has bars, a bare dash where it does not.
fn ghost_spans(name: &str, layout: QuotaLayout) -> Vec<Span<'static>> {
    let mut spans = vec![Span::styled(format!("{name} "), Theme::dimmed())];
    if layout.bar > 0 {
        spans.push(Span::styled(
            format!("{} {NO_READING}", "╌".repeat(usize::from(layout.bar))),
            Theme::dimmed(),
        ));
    } else {
        spans.push(Span::styled("—", Theme::dimmed()));
    }
    spans
}

fn provider_spans(
    name: &str,
    quota: &ProviderQuota,
    left: Option<&QuotaLeft>,
    now: i64,
    layout: QuotaLayout,
) -> Vec<Span<'static>> {
    let mut spans = vec![
        Span::styled(name.to_owned(), Theme::header()),
        Span::raw(" "),
    ];
    for (index, kind) in [WindowKind::FiveHour, WindowKind::SevenDay]
        .into_iter()
        .enumerate()
    {
        if index > 0 {
            spans.push(window_join(layout));
        }
        let window = quota.windows.iter().find(|window| window.kind == kind);
        spans.extend(window_spans(kind, window, now, layout));
        if kind == WindowKind::FiveHour && window.is_some() && layout.bar > 0 {
            spans.extend(left_spans(left));
        }
    }
    spans
}

/// The time-left estimate after the five-hour window, or nothing without one.
fn left_spans(left: Option<&QuotaLeft>) -> Vec<Span<'static>> {
    let Some(entry) = left else {
        return Vec::new();
    };
    match quota_left_text(entry) {
        Some((text, style)) => vec![Span::raw(" "), Span::styled(text, style)],
        None => Vec::new(),
    }
}

/// Bars and countdowns separate the windows on their own; bare percentages need a dot.
fn window_join(layout: QuotaLayout) -> Span<'static> {
    if layout == NARROW {
        Span::styled(" · ", Theme::dimmed())
    } else {
        Span::raw("  ")
    }
}

/// One window slot: label, then bar, percentage and countdown as the layout allows,
/// or a dash when the provider reported no such window.
fn window_spans(
    kind: WindowKind,
    window: Option<&QuotaWindow>,
    now: i64,
    layout: QuotaLayout,
) -> Vec<Span<'static>> {
    let mut spans = vec![Span::styled(format!("{} ", kind.label()), Theme::dimmed())];
    let Some(window) = window else {
        spans.push(Span::styled("—", Theme::dimmed()));
        return spans;
    };
    let percent = window.used_percent.round() as u32;
    let style = Theme::context_style(percent, 100);
    if layout.bar > 0 {
        spans.extend(bar_spans(window.used_percent, layout.bar, style));
        spans.push(Span::raw(" "));
    }
    spans.push(Span::styled(format!("{percent}%"), style));
    if layout.countdown {
        if let Some(reset) = reset_text(window.resets_at, now) {
            spans.push(Span::styled(format!(" · {reset}"), Theme::dimmed()));
        }
    }
    spans
}

fn bar_spans(used_percent: f64, bar: u16, style: Style) -> Vec<Span<'static>> {
    let filled = ((used_percent / 100.0 * f64::from(bar)).round() as u16).min(bar);
    vec![
        Span::styled("━".repeat(usize::from(filled)), style),
        Span::styled("╌".repeat(usize::from(bar - filled)), Theme::dimmed()),
    ]
}

/// A note after the meters and the style it is drawn in.
type Suffix = (String, Style);

/// Stale and error notes, claude first, in the order they are offered to the line.
/// A stale reading is dimmed; a poll error carries a warning glyph in the warning style.
fn suffix_texts(snapshot: &QuotaSnapshot, now: i64) -> Vec<Suffix> {
    let mut texts = Vec::new();
    for (name, quota) in [
        ("claude", &snapshot.claude),
        ("codex", &snapshot.codex),
        ("agy", &snapshot.agy),
    ] {
        let Some(quota) = quota else {
            continue;
        };
        let age = age_secs(quota.observed_at, now);
        if age >= STALE_AFTER_SECS {
            texts.push((format!("· {name} {} old", age_text(age)), Theme::dimmed()));
        }
        if let Some(error) = &quota.error {
            texts.push((format!("⚠ {name}: {error}"), Theme::status_warning()));
        }
    }
    texts
}

fn age_text(age: i64) -> String {
    if age < 86_400 {
        format!("{}m", age / 60)
    } else {
        format_reset(age)
    }
}

/// Append the suffixes that fit after the meters, right-aligned to `width`. A suffix
/// that overflows is shown truncated when at least `SUFFIX_MIN_CELLS` remain; the
/// meters are never cut to make room.
fn append_suffixes(spans: &mut Vec<Span<'static>>, texts: Vec<Suffix>, width: u16) {
    let mut room = usize::from(width).saturating_sub(spans_width(spans));
    let mut shown = Vec::new();
    for (text, style) in texts {
        let available = room.saturating_sub(SUFFIX_GAP);
        let needed = text_width(&text);
        if needed + SUFFIX_GAP <= room {
            room -= SUFFIX_GAP + needed;
            shown.push((text, style));
        } else if available >= SUFFIX_MIN_CELLS {
            room = 0;
            shown.push((truncate(&text, available), style));
            break;
        } else {
            break;
        }
    }
    if shown.is_empty() {
        return;
    }
    spans.push(Span::raw(" ".repeat(room + SUFFIX_GAP)));
    for (index, (text, style)) in shown.into_iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw(" ".repeat(SUFFIX_GAP)));
        }
        spans.push(Span::styled(text, style));
    }
}

#[cfg(test)]
#[path = "quota_tests.rs"]
mod tests;

#[cfg(test)]
mod contract_tests;

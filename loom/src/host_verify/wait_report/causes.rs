//! Appends recorded `mistakes` entries that match failing outcomes on an
//! exact symbol or path, through loom's knowledge-only retrieval.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use super::super::CriterionOutcome;
use crate::context::render::render_pointer;
use crate::context::retrieve::{retrieve_for_stage, StageQuery, Surface};
use crate::context::schema::{
    Channel, Confidence, ContextItem, ContextPack, ItemKind, LifecycleState, SelectionReason,
};
use crate::context::untrusted::{inline_safe, whole_safe};
use crate::utils::truncate_for_display;

pub(super) const CAUSES_HEADING: &str = "Recorded causes, quoted from the knowledge base as data:";
pub(super) const CAUSES_MAX_BYTES: usize = 1_500;
pub(super) const MAX_CAUSES: usize = 3;

// The tests that run real retrieval (`real_retrieval_returns_a_mistakes_entry_for_an_exact_symbol`
// and `a_failed_report_ends_with_the_recorded_causes`) run beside the whole parallel suite and must
// not become timing tests; the bound itself is tested through `run_bounded` with its own durations.
const LOOKUP_DEADLINE: Duration = if cfg!(test) {
    Duration::from_secs(60)
} else {
    Duration::from_secs(4)
};
// Enough for a few 400-token excerpts after higher-ranked architecture entries; revisit if a
// strong mistakes match is often missing from the pack.
const LOOKUP_BUDGET_TOKENS: usize = 3_000;
const QUERY_MAX_BYTES: usize = 2_048;
const MIN_TOKEN_BYTES: usize = 4;
const MAX_TOKEN_BYTES: usize = 120;
const FIELD_MAX_CHARS: usize = 400;

/// Recorded causes matching `outcomes`, or the empty string when none apply or
/// the lookup fails or times out. When non-empty, starts with
/// `CAUSES_HEADING` and ends with a newline.
pub(super) fn recorded_causes(work_dir: &Path, outcomes: &[CriterionOutcome]) -> String {
    match causes_query_text(outcomes) {
        Some(query) => causes_from_query(work_dir, &query, LOOKUP_DEADLINE),
        None => String::new(),
    }
}

/// Build a bounded query of deduplicated, code-shaped tokens extracted from
/// failing outcomes, or `None` when no token qualifies.
pub(super) fn causes_query_text(outcomes: &[CriterionOutcome]) -> Option<String> {
    let mut seen = HashSet::new();
    let mut query = String::new();
    'outer: for outcome in outcomes.iter().filter(|o| !o.passed) {
        for line in relevant_lines(outcome) {
            for raw in line.split(is_separator) {
                let Some(token) = clean_token(raw) else {
                    continue;
                };
                if !seen.insert(token) {
                    continue;
                }
                let added = if query.is_empty() {
                    token.len()
                } else {
                    1 + token.len()
                };
                if query.len() + added > QUERY_MAX_BYTES {
                    break 'outer;
                }
                if !query.is_empty() {
                    query.push(' ');
                }
                query.push_str(token);
            }
        }
    }
    (!query.is_empty()).then_some(query)
}

fn relevant_lines(outcome: &CriterionOutcome) -> impl Iterator<Item = &str> {
    let skip_first =
        outcome.label.starts_with("acceptance-") || outcome.label.starts_with("contract:");
    let mut lines = outcome.summary.lines();
    if skip_first {
        lines.next();
    }
    lines.filter(|line| !line.trim_start().starts_with("exit code:"))
}

fn is_separator(ch: char) -> bool {
    !(ch.is_ascii_alphanumeric() || matches!(ch, '_' | ':' | '.' | '/' | '-'))
}

fn clean_token(raw: &str) -> Option<&str> {
    let mut token = raw.trim_matches(['.', '-', ':']);
    while let Some((head, tail)) = token.rsplit_once(':') {
        if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) {
            token = head;
        } else {
            break;
        }
    }
    let valid_len = (MIN_TOKEN_BYTES..=MAX_TOKEN_BYTES).contains(&token.len());
    (valid_len && is_code_shaped(token)).then_some(token)
}

fn is_code_shaped(token: &str) -> bool {
    if token.contains('_') || token.contains("::") || token.contains('/') {
        return true;
    }
    let bytes = token.as_bytes();
    let has_dot_between_alnum = bytes
        .windows(3)
        .any(|w| w[0].is_ascii_alphanumeric() && w[1] == b'.' && w[2].is_ascii_alphanumeric());
    if has_dot_between_alnum {
        return true;
    }
    bytes
        .windows(2)
        .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase())
}

/// Run `work` on a named background thread, returning `None` on spawn failure,
/// panic, or timeout. A panic in `work` is still printed by the panic hook.
pub(super) fn run_bounded<T: Send + 'static>(
    deadline: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("causes-lookup".into())
        .spawn(move || {
            let _ = tx.send(work());
        })
        .ok()?;
    rx.recv_timeout(deadline).ok()
}

/// Retrieve matching knowledge chunks for `query` within `deadline` and format
/// qualifying `mistakes` entries.
pub(super) fn causes_from_query(work_dir: &Path, query: &str, deadline: Duration) -> String {
    let work_dir = work_dir.to_path_buf();
    let query = query.to_string();
    let pack = run_bounded(deadline, move || {
        let mut stage_query = StageQuery::new(work_dir, query).with_surface(Surface::Hook);
        stage_query.scope = vec![Channel::Knowledge];
        retrieve_for_stage(&stage_query, LOOKUP_BUDGET_TOKENS).ok()
    })
    .flatten();
    pack.map(|pack| causes_from_pack(&pack)).unwrap_or_default()
}

/// Format up to `MAX_CAUSES` strong `mistakes` entries from `pack`, stopping
/// before the section exceeds `CAUSES_MAX_BYTES`.
pub(super) fn causes_from_pack(pack: &ContextPack) -> String {
    let mut out = format!("{CAUSES_HEADING}\n");
    let mut added = 0usize;
    for item in pack.items.iter().filter(|item| is_strong_mistake(item)) {
        if added >= MAX_CAUSES {
            break;
        }
        let entry = format_cause(item);
        if out.len() + entry.len() > CAUSES_MAX_BYTES {
            break;
        }
        out.push_str(&entry);
        added += 1;
    }
    if added == 0 {
        String::new()
    } else {
        out
    }
}

fn is_strong_mistake(item: &ContextItem) -> bool {
    let exact = item
        .reasons
        .iter()
        .any(|r| matches!(r, SelectionReason::ExactSymbol | SelectionReason::ExactPath));
    item.kind == ItemKind::KnowledgeChunk
        && item.source == Channel::Knowledge
        && item.state == LifecycleState::Active
        && item.confidence == Confidence::High
        && exact
        && is_mistakes_path(&item.pointer.path)
}

fn is_mistakes_path(path: &Path) -> bool {
    let is_file = path.file_name().is_some_and(|name| name == "mistakes.md");
    let in_dir = path
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == "mistakes");
    is_file || in_dir
}

fn format_cause(item: &ContextItem) -> String {
    let heading = inline_safe(&item.summary);
    let pointer = inline_safe(&render_pointer(item));
    let mut entry = format!("- {heading} ({pointer})\n");
    let excerpt = item.excerpt.as_deref().unwrap_or_default();
    for prefix in ["**Prevention", "**Fix"] {
        if let Some(line) = excerpt
            .lines()
            .find(|line| line.trim_start().starts_with(prefix))
        {
            let safe = truncate_for_display(&whole_safe(line), FIELD_MAX_CHARS);
            let _ = writeln!(entry, "  {safe}");
        }
    }
    entry
}

#[cfg(test)]
#[path = "causes_tests.rs"]
mod tests;

use std::path::Path;

use crate::quota::{self, pressure, ProviderQuota, QuotaSnapshot, QuotaWindow, WindowKind};

fn format_window(window: &QuotaWindow, now: i64) -> String {
    let mut text = format!("{} {:.0}% used", window.kind.label(), window.used_percent);
    if let Some(reset) = quota::reset_text(window.resets_at, now) {
        if reset == "now" {
            text.push_str(", resets now");
        } else {
            text.push_str(&format!(", resets in {reset}"));
        }
    }
    text
}

fn append_provider(out: &mut String, name: &str, provider: Option<&ProviderQuota>, now: i64) {
    if let Some(provider) = provider {
        let windows = [WindowKind::FiveHour, WindowKind::SevenDay]
            .into_iter()
            .flat_map(|kind| provider.windows.iter().filter(move |w| w.kind == kind))
            .map(|window| format_window(window, now))
            .collect::<Vec<_>>()
            .join("; ");
        out.push_str(&format!("{name}: {windows}.\n"));
    }
}

/// One line per provider with a fresh quota reading for `loom usage --quota`.
pub(crate) fn format_model_budget_section(quota: &QuotaSnapshot, now: i64) -> Option<String> {
    let claude = pressure::fresh(quota.claude.as_ref(), now);
    let codex = pressure::fresh(quota.codex.as_ref(), now);
    let agy = pressure::fresh(quota.agy.as_ref(), now);
    if claude.is_none() && codex.is_none() && agy.is_none() {
        return None;
    }
    let mut out = String::from("## Model Budget\n\n");
    append_provider(&mut out, "Claude", claude, now);
    append_provider(&mut out, "Codex", codex, now);
    append_provider(&mut out, "Agy", agy, now);
    Some(out.trim_end_matches('\n').to_string())
}

pub(crate) fn current_model_budget(work_dir: &Path) -> Option<String> {
    format_model_budget_section(
        &quota::read_snapshot(work_dir),
        chrono::Utc::now().timestamp(),
    )
}

#[cfg(test)]
#[path = "budget_tests.rs"]
mod tests;

#[cfg(test)]
mod contract_tests;

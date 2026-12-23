//! Contracts for agy in the `## Model Budget` section: without a fresh agy
//! reading the section holds the Claude and Codex lines only; a fresh agy
//! reading adds its line last. No pressure combination prints a routing line.

use super::format_model_budget_section;
use crate::quota::{ProviderQuota, QuotaSnapshot, QuotaWindow, WindowKind};

const NOW: i64 = 1_800_000_000;

fn reading(observed_at: i64, kind: WindowKind, used_percent: f64) -> ProviderQuota {
    ProviderQuota {
        observed_at,
        windows: vec![QuotaWindow {
            kind,
            used_percent,
            resets_at: None,
        }],
        plan: None,
        error: None,
    }
}

fn snapshot(claude: Option<f64>, codex: Option<f64>, agy: Option<ProviderQuota>) -> QuotaSnapshot {
    QuotaSnapshot {
        claude: claude.map(|p| reading(NOW, WindowKind::FiveHour, p)),
        codex: codex.map(|p| reading(NOW, WindowKind::SevenDay, p)),
        agy,
    }
}

fn fresh_agy(used_percent: f64) -> Option<ProviderQuota> {
    Some(reading(NOW, WindowKind::FiveHour, used_percent))
}

fn section(snapshot: &QuotaSnapshot) -> String {
    format_model_budget_section(snapshot, NOW).expect("a fresh reading prints a section")
}

fn last_line(text: &str) -> &str {
    text.lines().last().unwrap_or_default()
}

#[test]
fn agy_absent_keeps_the_provider_lines() {
    let cases = [(80.0, 80.0), (80.0, 40.0), (40.0, 80.0), (40.0, 40.0)];
    let stale_agy = Some(reading(NOW - 900, WindowKind::FiveHour, 90.0));
    for agy in [None, stale_agy] {
        for (claude, codex) in cases {
            let expected = format!(
                "## Model Budget\n\nClaude: 5h {claude:.0}% used.\nCodex: 7d {codex:.0}% used."
            );
            let got = section(&snapshot(Some(claude), Some(codex), agy.clone()));
            assert_eq!(got, expected, "claude {claude}, codex {codex}, agy {agy:?}");
        }
    }
}

#[test]
fn agy_line_comes_last() {
    let got = section(&snapshot(Some(40.0), Some(40.0), fresh_agy(80.0)));
    assert_eq!(last_line(&got), "Agy: 5h 80% used.", "{got}");

    let alone = format_model_budget_section(&snapshot(None, None, fresh_agy(10.0)), NOW);
    assert_eq!(
        alone.as_deref(),
        Some("## Model Budget\n\nAgy: 5h 10% used.")
    );
}

#[test]
fn no_pressure_combination_prints_a_routing_line() {
    for claude in [40.0, 80.0] {
        for codex in [40.0, 80.0] {
            for agy in [40.0, 80.0] {
                let got = section(&snapshot(Some(claude), Some(codex), fresh_agy(agy)));
                assert!(
                    !got.lines().any(|l| l.starts_with("Routing:")),
                    "claude {claude}, codex {codex}, agy {agy}:\n{got}"
                );
                assert_eq!(
                    got.lines().count(),
                    5,
                    "claude {claude}, codex {codex}, agy {agy}:\n{got}"
                );
            }
        }
    }
}

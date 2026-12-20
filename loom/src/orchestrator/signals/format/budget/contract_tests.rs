//! Contracts for agy in the `## Model Budget` section: without a fresh agy
//! reading the section is what it was before agy; a fresh agy reading adds
//! its line and replaces, never extends, the routing line.

use super::format_model_budget_section;
use crate::quota::{ProviderQuota, QuotaSnapshot, QuotaWindow, WindowKind};

const NOW: i64 = 1_800_000_000;

const CLAUDE_ROUTING: &str = "Routing: Claude quota is under pressure. Give every straightforward, well-specified piece to codex where this stage licenses codex and its Codex Implementers section says codex is available, and every piece whose brief settles every decision to haiku. Never move a piece below the tier Rule 7 names for it.";
const CODEX_ROUTING: &str = "Routing: Codex quota is under pressure. Give straightforward, well-specified pieces to the matching Claude tier: terra- and sol-tier work to sonnet, boilerplate and simple unit tests to haiku.";
const BOTH_ROUTING: &str = "Routing: both providers are under pressure. Allocate as Rule 7 says.";

const AGY_ROUTING: &str = "Routing: Agy quota is under pressure. Give straightforward, well-specified pieces to codex where this stage licenses codex and its Codex Implementers section says codex is available, else to the matching Claude tier: helium- and neon-tier work to sonnet, boilerplate and simple unit tests to haiku.";
const CLAUDE_ROUTING_AGY: &str = "Routing: Claude quota is under pressure. Give each straightforward, well-specified piece to one lane: codex where this stage licenses codex and its Codex Implementers section says codex is available, or agy where this stage licenses agy and its Agy Implementers section says agy is available; choose by the nature of the piece and by quota. Give every piece whose brief settles every decision to haiku. Never move a piece below the tier Rule 7 names for it.";
const CODEX_ROUTING_AGY: &str = "Routing: Codex quota is under pressure. Give straightforward, well-specified pieces to agy where this stage licenses agy and its Agy Implementers section says agy is available, else to the matching Claude tier: terra- and sol-tier work to sonnet, boilerplate and simple unit tests to haiku.";
const BOTH_ROUTING_AGY: &str = "Routing: Claude and Codex quota are under pressure. Give straightforward, well-specified pieces to agy where this stage licenses agy and its Agy Implementers section says agy is available; otherwise allocate as Rule 7 says.";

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
fn agy_absent_keeps_routing() {
    let cases = [
        (80.0, 80.0, Some(BOTH_ROUTING)),
        (80.0, 40.0, Some(CLAUDE_ROUTING)),
        (40.0, 80.0, Some(CODEX_ROUTING)),
        (40.0, 40.0, None),
    ];
    let stale_agy = Some(reading(NOW - 900, WindowKind::FiveHour, 90.0));
    for agy in [None, stale_agy] {
        for (claude, codex, routing) in cases {
            let mut expected = format!(
                "## Model Budget\n\nClaude: 5h {claude:.0}% used.\nCodex: 7d {codex:.0}% used."
            );
            if let Some(routing) = routing {
                expected.push('\n');
                expected.push_str(routing);
            }
            let got = section(&snapshot(Some(claude), Some(codex), agy.clone()));
            assert_eq!(got, expected, "claude {claude}, codex {codex}, agy {agy:?}");
        }
    }
}

#[test]
fn agy_pressure_routes_away() {
    let got = section(&snapshot(Some(40.0), Some(40.0), fresh_agy(80.0)));
    let lines: Vec<&str> = got.lines().collect();
    assert!(lines.len() >= 2, "{got}");
    assert_eq!(lines[lines.len() - 1], AGY_ROUTING, "{got}");
    assert_eq!(lines[lines.len() - 2], "Agy: 5h 80% used.", "{got}");

    let alone = format_model_budget_section(&snapshot(None, None, fresh_agy(10.0)), NOW);
    assert_eq!(
        alone.as_deref(),
        Some("## Model Budget\n\nAgy: 5h 10% used.")
    );
}

#[test]
fn claude_pressure_offers_agy() {
    let cases = [
        (80.0, 40.0, CLAUDE_ROUTING_AGY),
        (40.0, 80.0, CODEX_ROUTING_AGY),
        (80.0, 80.0, BOTH_ROUTING_AGY),
    ];
    for (claude, codex, routing) in cases {
        let got = section(&snapshot(Some(claude), Some(codex), fresh_agy(10.0)));
        assert_eq!(
            last_line(&got),
            routing,
            "claude {claude}, codex {codex}:\n{got}"
        );
        let routing_lines = got.lines().filter(|l| l.starts_with("Routing:")).count();
        assert_eq!(routing_lines, 1, "exactly one routing line:\n{got}");
        for banned in [
            "Give every straightforward",
            "both providers",
            "Agy quota has room",
        ] {
            assert!(!got.contains(banned), "section holds {banned:?}:\n{got}");
        }
    }
}

#[test]
fn agy_multi_pressure_names_providers() {
    let cases = [
        (
            80.0,
            40.0,
            "Routing: Claude and Agy quota are under pressure. Allocate as Rule 7 says.",
        ),
        (
            40.0,
            80.0,
            "Routing: Codex and Agy quota are under pressure. Allocate as Rule 7 says.",
        ),
        (
            80.0,
            80.0,
            "Routing: Claude, Codex and Agy quota are under pressure. Allocate as Rule 7 says.",
        ),
    ];
    for (claude, codex, routing) in cases {
        let got = section(&snapshot(Some(claude), Some(codex), fresh_agy(80.0)));
        assert_eq!(
            last_line(&got),
            routing,
            "claude {claude}, codex {codex}:\n{got}"
        );
    }
}

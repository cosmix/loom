use super::*;

const NOW: i64 = 1_000_000;

fn reading(percent: f64, reset: Option<i64>) -> ProviderQuota {
    ProviderQuota {
        observed_at: NOW,
        windows: vec![QuotaWindow {
            kind: WindowKind::SevenDay,
            used_percent: percent,
            resets_at: reset,
        }],
        plan: None,
        error: None,
    }
}

fn claude(reading: ProviderQuota) -> QuotaSnapshot {
    QuotaSnapshot {
        claude: Some(reading),
        codex: None,
        agy: None,
    }
}

#[test]
fn missing_stale_and_failed_readings_are_omitted() {
    assert_eq!(
        format_model_budget_section(&QuotaSnapshot::default(), NOW),
        None
    );
    let mut stale = reading(80.0, None);
    stale.observed_at = NOW - quota::STALE_AFTER_SECS;
    let mut failed = reading(80.0, None);
    failed.error = Some("failed".into());
    let snapshot = QuotaSnapshot {
        claude: Some(stale),
        codex: Some(failed),
        agy: None,
    };
    assert_eq!(format_model_budget_section(&snapshot, NOW), None);
}

#[test]
fn claude_pressure_depends_on_percent_and_reset_boundaries() {
    for (percent, seconds, expected) in [
        (80.0, 172_800, true),
        (80.0, 600, false),
        (75.0, 1801, true),
        (74.9, 1801, false),
        (80.0, 1800, false),
        (80.0, 1801, true),
    ] {
        let text = format_model_budget_section(&claude(reading(percent, Some(NOW + seconds))), NOW)
            .unwrap();
        assert_eq!(
            text.contains(CLAUDE_ROUTING),
            expected,
            "{percent}%, {seconds}s: {text}"
        );
    }
    assert!(
        format_model_budget_section(&claude(reading(80.0, None)), NOW)
            .unwrap()
            .contains(CLAUDE_ROUTING)
    );
}

#[test]
fn codex_and_both_providers_have_distinct_routing() {
    let mut snapshot = QuotaSnapshot {
        claude: None,
        codex: Some(reading(80.0, None)),
        agy: None,
    };
    assert!(format_model_budget_section(&snapshot, NOW)
        .unwrap()
        .contains(CODEX_ROUTING));
    snapshot.claude = Some(reading(80.0, None));
    let text = format_model_budget_section(&snapshot, NOW).unwrap();
    assert!(text.contains(BOTH_ROUTING));
    assert!(!text.contains(CLAUDE_ROUTING));
    assert!(!text.contains(CODEX_ROUTING));
}

#[test]
fn windows_are_ordered_and_reset_times_render_correctly() {
    let mut provider = reading(81.0, Some(NOW + 3 * 86_400 + 4 * 3600));
    provider.windows.push(QuotaWindow {
        kind: WindowKind::FiveHour,
        used_percent: 62.4,
        resets_at: Some(NOW + 2 * 3600 + 10 * 60),
    });
    let text = format_model_budget_section(&claude(provider), NOW).unwrap();
    assert!(text.contains("Claude: 5h 62% used, resets in 2h10m; 7d 81% used, resets in 3d4h."));
    for reset in [NOW, NOW - 1] {
        let text = format_model_budget_section(&claude(reading(80.0, Some(reset))), NOW).unwrap();
        assert!(text.contains("7d 80% used, resets now."));
        assert!(!text.contains("Routing:"));
    }
}

#[test]
fn fresh_provider_without_windows_counts_as_no_reading() {
    let mut empty = reading(80.0, None);
    empty.windows.clear();
    assert_eq!(format_model_budget_section(&claude(empty), NOW), None);
}

const NOW_RESET: Option<i64> = None;

fn snap(claude: f64, codex: f64, agy: Option<f64>) -> QuotaSnapshot {
    QuotaSnapshot {
        claude: Some(reading(claude, NOW_RESET)),
        codex: Some(reading(codex, NOW_RESET)),
        agy: agy.map(|p| reading(p, NOW_RESET)),
    }
}

fn section(snapshot: &QuotaSnapshot) -> String {
    format_model_budget_section(snapshot, NOW).unwrap()
}

#[test]
fn agy_line_follows_codex_with_the_same_reset_text() {
    let mut snapshot = snap(40.0, 40.0, Some(10.0));
    snapshot.agy = Some(reading(10.0, Some(NOW + 7200)));
    let lines: Vec<String> = section(&snapshot).lines().map(str::to_owned).collect();
    assert!(lines[3].starts_with("Codex:"), "{lines:?}");
    assert_eq!(lines[4], "Agy: 7d 10% used, resets in 2h0m.");
}

#[test]
fn an_agy_reading_alone_gives_a_section() {
    let snapshot = QuotaSnapshot {
        agy: Some(reading(10.0, None)),
        ..QuotaSnapshot::default()
    };
    assert_eq!(section(&snapshot), "## Model Budget\n\nAgy: 7d 10% used.");
}

#[test]
fn a_stale_or_failed_agy_reading_is_left_out() {
    let mut stale = reading(10.0, None);
    stale.observed_at = NOW - 3600;
    let mut failed = reading(10.0, None);
    failed.error = Some("down".to_owned());
    for agy in [stale, failed] {
        let mut snapshot = snap(80.0, 40.0, None);
        snapshot.agy = Some(agy);
        let got = section(&snapshot);
        assert!(!got.contains("Agy:"), "{got}");
        assert_eq!(got.lines().last(), Some(CLAUDE_ROUTING));
    }
}

fn assert_single_decision(got: &str, expected: &str) {
    assert_eq!(got.lines().last(), Some(expected));
    assert_eq!(got.matches("Routing:").count(), 1, "{got}");
    assert!(!got.contains("Give every straightforward"), "{got}");
    assert!(!got.contains("both providers"), "{got}");
}

#[test]
fn claude_pressure_with_fresh_agy_gives_one_routing_decision() {
    assert_single_decision(&section(&snap(80.0, 40.0, Some(10.0))), CLAUDE_ROUTING_AGY);
}

#[test]
fn codex_pressure_with_fresh_agy_gives_one_routing_decision() {
    assert_single_decision(&section(&snap(40.0, 80.0, Some(10.0))), CODEX_ROUTING_AGY);
}

#[test]
fn both_pressure_with_fresh_agy_gives_one_routing_decision() {
    assert_single_decision(&section(&snap(80.0, 80.0, Some(10.0))), BOTH_ROUTING_AGY);
}

#[test]
fn agy_pressure_with_healthy_others_routes_to_codex_or_claude() {
    let got = section(&snap(40.0, 40.0, Some(80.0)));
    assert_eq!(got.lines().last(), Some(AGY_ROUTING));
}

#[test]
fn agy_room_with_no_other_pressure_adds_no_routing() {
    assert!(!section(&snap(40.0, 40.0, Some(10.0))).contains("Routing:"));
}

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
        assert_eq!(got.lines().last(), Some("Codex: 7d 40% used."));
    }
}

#[test]
fn a_pressed_provider_adds_no_routing_line() {
    for claude in [40.0, 80.0] {
        for codex in [40.0, 80.0] {
            for agy in [40.0, 80.0] {
                let got = section(&snap(claude, codex, Some(agy)));
                assert!(
                    !got.contains("Routing:"),
                    "claude {claude}, codex {codex}, agy {agy}:\n{got}"
                );
                let lines: Vec<&str> = got.lines().collect();
                assert_eq!(
                    lines.len(),
                    5,
                    "claude {claude}, codex {codex}, agy {agy}:\n{got}"
                );
                assert!(
                    lines[4].starts_with("Agy:"),
                    "claude {claude}, codex {codex}, agy {agy}:\n{got}"
                );
            }
        }
    }
}

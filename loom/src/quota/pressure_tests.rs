use super::*;
use crate::quota::{ProviderQuota, QuotaWindow, WindowKind, STALE_AFTER_SECS};

const NOW: i64 = 1_800_000_000;

fn reading(observed_at: i64, windows: Vec<(f64, Option<i64>)>) -> ProviderQuota {
    ProviderQuota {
        observed_at,
        windows: windows
            .into_iter()
            .map(|(used_percent, resets_at)| QuotaWindow {
                kind: WindowKind::SevenDay,
                used_percent,
                resets_at,
            })
            .collect(),
        plan: None,
        error: None,
    }
}

#[test]
fn a_reading_counts_only_when_recent_error_free_and_windowed() {
    let mut p = reading(NOW, vec![(80.0, None)]);
    assert!(fresh(Some(&p), NOW).is_some());
    p.observed_at = NOW - STALE_AFTER_SECS;
    assert!(fresh(Some(&p), NOW).is_none());
    p.observed_at += 1;
    assert!(fresh(Some(&p), NOW).is_some());
    p.error = Some("failed".into());
    assert!(fresh(Some(&p), NOW).is_none());
    p.error = None;
    p.windows.clear();
    assert!(fresh(Some(&p), NOW).is_none());
    assert!(fresh(None, NOW).is_none());
}

#[test]
fn a_reading_stamped_far_ahead_is_stale() {
    assert!(fresh(Some(&reading(NOW + 301, vec![(80.0, None)])), NOW).is_none());
    assert!(fresh(Some(&reading(NOW + 300, vec![(80.0, None)])), NOW).is_some());
}

#[test]
fn pressure_depends_on_percent_and_reset_boundaries() {
    for (percent, seconds, expected) in [
        (80.0, 172_800, true),
        (80.0, 600, false),
        (75.0, 1801, true),
        (74.9, 1801, false),
        (80.0, 1800, false),
        (80.0, 1801, true),
        (80.0, 0, false),
        (80.0, -1, false),
    ] {
        let p = reading(NOW, vec![(percent, Some(NOW + seconds))]);
        assert_eq!(
            under_pressure(Some(&p), NOW, QUOTA_PRESSURE_PERCENT),
            expected,
            "{percent}%, {seconds}s"
        );
    }
    let p = reading(NOW, vec![(80.0, None)]);
    assert!(under_pressure(Some(&p), NOW, QUOTA_PRESSURE_PERCENT));
}

#[test]
fn pressure_needs_one_pressed_window() {
    for (second, expected) in [(80.0, true), (70.0, false)] {
        let p = reading(NOW, vec![(40.0, None), (second, None)]);
        assert_eq!(
            under_pressure(Some(&p), NOW, QUOTA_PRESSURE_PERCENT),
            expected
        );
    }
}

#[test]
fn the_threshold_is_the_argument() {
    let p = reading(NOW, vec![(60.0, None)]);
    for (threshold, expected) in [(50.0, true), (60.0, true), (61.0, false), (75.0, false)] {
        assert_eq!(under_pressure(Some(&p), NOW, threshold), expected);
    }
}

#[test]
fn a_stale_or_failed_reading_is_never_under_pressure() {
    let mut p = reading(NOW - 900, vec![(95.0, None)]);
    assert!(!under_pressure(Some(&p), NOW, QUOTA_PRESSURE_PERCENT));
    p.observed_at = NOW;
    p.error = Some("failed".into());
    assert!(!under_pressure(Some(&p), NOW, QUOTA_PRESSURE_PERCENT));
}

#[test]
fn used_percent_is_the_highest_fresh_window() {
    for windows in [
        vec![(62.4, None), (81.0, None)],
        vec![(81.0, None), (62.4, None)],
    ] {
        assert_eq!(used_percent(Some(&reading(NOW, windows)), NOW), Some(81.0));
    }
}

#[test]
fn used_percent_is_none_without_a_fresh_reading() {
    assert_eq!(used_percent(None, NOW), None);
    let mut p = reading(NOW - STALE_AFTER_SECS, vec![(95.0, None)]);
    assert_eq!(used_percent(Some(&p), NOW), None);
    p.observed_at = NOW;
    p.error = Some("failed".into());
    assert_eq!(used_percent(Some(&p), NOW), None);
    p.error = None;
    p.windows.clear();
    assert_eq!(used_percent(Some(&p), NOW), None);
}

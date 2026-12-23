//! Contract of stage admission: a stale, failed or soon-reset quota reading
//! presses nothing, and neither a stale nor a failed one is a reading.

use super::*;
use crate::orchestrator::signals::current_model_budget;
use crate::quota::cache::write_provider;
use crate::quota::{QuotaWindow, WindowKind};

const NOW: i64 = 1_800_000_000;

/// A reading at 95% observed `age` seconds before `now`, resetting `reset` seconds after it.
fn reading(now: i64, age: i64, reset: i64, error: Option<&str>) -> ProviderQuota {
    ProviderQuota {
        observed_at: now - age,
        windows: vec![QuotaWindow {
            kind: WindowKind::FiveHour,
            used_percent: 95.0,
            resets_at: Some(now + reset),
        }],
        plan: None,
        error: error.map(str::to_owned),
    }
}

#[test]
fn stale_quota_reading_is_no_reading() {
    let good = reading(NOW, 0, 7200, None);
    assert!(under_pressure(Some(&good), NOW, 75.0));
    assert!(!under_pressure(Some(&good), NOW, 96.0));
    assert_eq!(used_percent(Some(&good), NOW), Some(95.0));

    let stale = reading(NOW, 900, 7200, None);
    let failed = reading(NOW, 0, 7200, Some("the poll failed"));
    let resets_soon = reading(NOW, 0, 1200, None);
    for quota in [&stale, &failed, &resets_soon] {
        assert!(!under_pressure(Some(quota), NOW, 75.0), "{quota:?}");
    }
    assert_eq!(used_percent(Some(&stale), NOW), None);
    assert_eq!(used_percent(Some(&failed), NOW), None);
    assert_eq!(used_percent(Some(&resets_soon), NOW), Some(95.0));

    let work = tempfile::tempdir().expect("work directory");
    let clock = chrono::Utc::now().timestamp();
    let stale = reading(clock, 900, 7200, None);
    let failed = reading(clock, 0, 7200, Some("the poll failed"));
    write_provider(work.path(), "claude", &stale).expect("write the stale reading");
    write_provider(work.path(), "codex", &failed).expect("write the failed reading");
    assert_eq!(current_model_budget(work.path()), None);

    let good = reading(clock, 0, 7200, None);
    write_provider(work.path(), "agy", &good).expect("write the good reading");
    let budget = current_model_budget(work.path()).expect("a fresh reading has a budget line");
    assert!(budget.contains("Agy: 5h 95% used"), "{budget}");
    assert!(!budget.contains("Claude: "), "{budget}");
    assert!(!budget.contains("Codex: "), "{budget}");
}

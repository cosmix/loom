//! Contracts for agy in the TUI quota line: no agy group without an agy
//! reading, and three groups that fit 120 and 90 columns with agy last.

use super::{has_quota, quota_line};
use crate::quota::{ProviderQuota, QuotaSnapshot, QuotaWindow, WindowKind};

const NOW: i64 = 1_788_523_200;

const TWO_PROVIDERS_120: &str =
    " claude 5h ━━━━╌╌╌╌ 48% · 2h13m  7d ━━╌╌╌╌╌╌ 31% · 4d2h │ codex 5h —  7d ━━━━━╌╌╌ 63% · 2d9h";
const THREE_PROVIDERS_120: &str = " claude 5h 48% · 2h13m  7d 31% · 4d2h │ codex 5h —  7d 63% · 2d9h │ agy 5h 22% · 3h30m  7d 54% · 5d12h";
const THREE_PROVIDERS_90: &str =
    " claude 5h 48% · 7d 31% │ codex 5h — · 7d 63% │ agy 5h 22% · 7d 54%";

fn window(kind: WindowKind, used_percent: f64, resets_at: i64) -> QuotaWindow {
    QuotaWindow {
        kind,
        used_percent,
        resets_at: Some(resets_at),
    }
}

fn claude() -> ProviderQuota {
    ProviderQuota {
        observed_at: NOW,
        windows: vec![
            window(WindowKind::FiveHour, 48.0, 1_788_531_180),
            window(WindowKind::SevenDay, 31.0, 1_788_876_000),
        ],
        plan: None,
        error: None,
    }
}

fn codex() -> ProviderQuota {
    ProviderQuota {
        observed_at: 1_788_522_960,
        windows: vec![window(WindowKind::SevenDay, 63.0, 1_788_728_400)],
        plan: Some("pro".to_owned()),
        error: None,
    }
}

fn agy() -> ProviderQuota {
    ProviderQuota {
        observed_at: 1_788_523_140,
        windows: vec![
            window(WindowKind::FiveHour, 22.0, 1_788_535_800),
            window(WindowKind::SevenDay, 54.0, 1_788_998_400),
        ],
        plan: None,
        error: None,
    }
}

fn snapshot(agy: Option<ProviderQuota>) -> QuotaSnapshot {
    QuotaSnapshot {
        claude: Some(claude()),
        codex: Some(codex()),
        agy,
    }
}

#[test]
fn no_agy_ghost_in_tui() {
    let line = quota_line(&snapshot(None), &[], NOW, 120).to_string();
    assert_eq!(line, TWO_PROVIDERS_120);
    assert!(!line.contains("agy"), "{line}");

    let only_agy = QuotaSnapshot {
        claude: None,
        codex: None,
        agy: Some(agy()),
    };
    assert!(
        has_quota(&only_agy),
        "an agy-only reading still shows the quota line"
    );
}

#[test]
fn three_groups_fit_120() {
    let wide = quota_line(&snapshot(Some(agy())), &[], NOW, 120);
    assert!(wide.width() <= 120, "width {}", wide.width());
    assert_eq!(wide.to_string(), THREE_PROVIDERS_120);

    let medium = quota_line(&snapshot(Some(agy())), &[], NOW, 90);
    assert_eq!(medium.to_string(), THREE_PROVIDERS_90);
}

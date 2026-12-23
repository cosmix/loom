use std::path::Path;

use tempfile::TempDir;
use uuid::Uuid;

use super::{
    figure_line, AGY_WORKERS, CLAUDE_WORKERS, CODEX_WORKERS, MAX_PARALLEL, RECENT_PLANS,
    SHIFT_PERCENT,
};
use crate::plan_stats::identity::RunIdentity;
use crate::plan_stats::record::{ProviderWaitStats, WaitStats, WaitSum};
use crate::plan_stats::sanitize::MAX_SAFE_INTEGER;
use crate::plan_stats::tests_fixture::{at, finished, two_lane_tokens};
use crate::plan_stats::{build, publish, Published};
use crate::user_config::redirect_user_config;

const ALL_KEYS: [&str; 5] = [
    CLAUDE_WORKERS,
    CODEX_WORKERS,
    AGY_WORKERS,
    MAX_PARALLEL,
    SHIFT_PERCENT,
];

fn zero_provider() -> ProviderWaitStats {
    ProviderWaitStats {
        behind_limit: WaitSum { secs: 0, count: 0 },
        behind_ceiling: WaitSum { secs: 0, count: 0 },
        shifted_leading: 0,
        shifted_no_room: 0,
        shifted_unavailable: 0,
    }
}

fn zero_waits() -> WaitStats {
    WaitStats {
        stages: WaitSum { secs: 0, count: 0 },
        claude: zero_provider(),
        codex: zero_provider(),
        agy: zero_provider(),
    }
}

fn publish_record(home: &Path, project: &str, offset_secs: i64, waits: Option<WaitStats>) {
    let id = Uuid::from_u128(u128::try_from(offset_secs).unwrap_or(0) + 1);
    let identity = RunIdentity::new(at(offset_secs), "plan-demo", id);
    let mut record = build::assemble(
        &identity,
        format!("Plan {offset_secs}"),
        vec![finished("a", 0, 60, 60)],
        &two_lane_tokens(),
        &Default::default(),
    )
    .expect("assemble record");
    record.project = Some(project.to_string());
    record.waits = waits;
    let published = publish(&record, home).expect("publish record");
    assert!(matches!(published, Published::Written(_)));
}

#[test]
fn each_key_reads_its_own_entry() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let mut waits = zero_waits();
    waits.stages = WaitSum { secs: 90, count: 2 };
    waits.claude.behind_limit = WaitSum { secs: 10, count: 1 };
    waits.codex.behind_limit = WaitSum { secs: 40, count: 2 };
    waits.codex.behind_ceiling = WaitSum { secs: 5, count: 1 };
    waits.agy.behind_ceiling = WaitSum { secs: 7, count: 4 };
    publish_record(home.path(), "demo", 60, Some(waits));

    assert_eq!(
        figure_line(MAX_PARALLEL, home.path(), Some("demo")).as_deref(),
        Some("ready stages waited 90 s behind the ceiling (waits: 2), runs: 1")
    );
    assert_eq!(
        figure_line(CLAUDE_WORKERS, home.path(), Some("demo")).as_deref(),
        Some(
            "ready claude workers waited 10 s behind a limit after a throttle (waits: 1) \
             and 0 s behind the ceiling (waits: 0), runs: 1"
        )
    );
    assert_eq!(
        figure_line(CODEX_WORKERS, home.path(), Some("demo")).as_deref(),
        Some(
            "ready codex workers waited 40 s behind a limit after a throttle (waits: 2) \
             and 5 s behind the ceiling (waits: 1), runs: 1"
        )
    );
    assert_eq!(
        figure_line(AGY_WORKERS, home.path(), Some("demo")).as_deref(),
        Some(
            "ready agy workers waited 0 s behind a limit after a throttle (waits: 0) \
             and 7 s behind the ceiling (waits: 4), runs: 1"
        )
    );
}

#[test]
fn a_quiet_run_reads_differently_from_no_record() {
    let empty = TempDir::new().unwrap();
    let _redirect = redirect_user_config(empty.path().join("config.toml"));
    for key in ALL_KEYS {
        assert_eq!(figure_line(key, empty.path(), Some("demo")), None, "{key}");
    }

    let without_waits = TempDir::new().unwrap();
    publish_record(without_waits.path(), "demo", 60, None);
    for key in ALL_KEYS {
        assert_eq!(
            figure_line(key, without_waits.path(), Some("demo")),
            None,
            "{key}"
        );
    }

    let quiet = TempDir::new().unwrap();
    publish_record(quiet.path(), "demo", 60, Some(zero_waits()));
    assert_eq!(
        figure_line(CODEX_WORKERS, quiet.path(), Some("demo")).as_deref(),
        Some("ready codex workers did not wait (runs: 1)")
    );
    assert_eq!(
        figure_line(MAX_PARALLEL, quiet.path(), Some("demo")).as_deref(),
        Some("ready stages did not wait (runs: 1)")
    );
    assert_eq!(
        figure_line(SHIFT_PERCENT, quiet.path(), Some("demo")).as_deref(),
        Some("no unit shifted to another provider (runs: 1)")
    );
}

#[test]
fn shifts_are_listed_per_provider_and_reason() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let mut waits = zero_waits();
    waits.claude.shifted_leading = 5;
    waits.claude.shifted_no_room = 1;
    waits.agy.shifted_unavailable = 2;
    publish_record(home.path(), "demo", 60, Some(waits));

    assert_eq!(
        figure_line(SHIFT_PERCENT, home.path(), Some("demo")).as_deref(),
        Some(
            "units shifted (runs: 1): 5 from claude on quota headroom, \
             1 from claude for no room, 2 from agy for an unavailable lane"
        )
    );
}

#[test]
fn totals_add_over_the_window_and_skip_other_projects() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let mut first = zero_waits();
    first.codex.behind_limit = WaitSum { secs: 10, count: 1 };
    let mut second = zero_waits();
    second.codex.behind_limit = WaitSum { secs: 20, count: 2 };
    let mut other = zero_waits();
    other.codex.behind_limit = WaitSum {
        secs: 500,
        count: 9,
    };

    publish_record(home.path(), "demo", 60, Some(first));
    publish_record(home.path(), "demo", 120, Some(second));
    publish_record(home.path(), "demo", 180, None);
    publish_record(home.path(), "other", 240, Some(other));

    assert_eq!(
        figure_line(CODEX_WORKERS, home.path(), Some("demo")).as_deref(),
        Some(
            "ready codex workers waited 30 s behind a limit after a throttle (waits: 3) \
             and 0 s behind the ceiling (waits: 0), runs: 2"
        )
    );
}

#[test]
fn only_the_newest_records_of_the_window_count() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let mut oldest = zero_waits();
    oldest.codex.behind_limit = WaitSum {
        secs: 1000,
        count: 5,
    };
    publish_record(home.path(), "demo", 60, Some(oldest));

    for i in 1..=RECENT_PLANS {
        let mut waits = zero_waits();
        waits.codex.behind_limit = WaitSum { secs: 1, count: 1 };
        let offset = i64::try_from(i + 1).unwrap() * 60;
        publish_record(home.path(), "demo", offset, Some(waits));
    }

    let line = figure_line(CODEX_WORKERS, home.path(), Some("demo")).expect("line");
    assert!(!line.contains("1000"), "{line}");
    assert_eq!(
        line,
        "ready codex workers waited 20 s behind a limit after a throttle (waits: 20) \
         and 0 s behind the ceiling (waits: 0), runs: 20"
    );
}

#[test]
fn a_summed_overflow_saturates() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    for i in 1..=3 {
        let mut waits = zero_waits();
        waits.codex.behind_limit = WaitSum {
            secs: MAX_SAFE_INTEGER,
            count: 1,
        };
        publish_record(home.path(), "demo", i * 60, Some(waits));
    }

    let line = figure_line(CODEX_WORKERS, home.path(), Some("demo")).expect("line");
    assert!(line.contains("27021597764222973"), "{line}");
}

//! Report round trip, alert thresholds and severities.
use super::*;
use chrono::Duration;
use tempfile::TempDir;

fn blocked_for(secs: i64, reason: BlockReason) -> BlockedStage {
    BlockedStage {
        stage_id: "web-features".to_string(),
        queued_since: Utc::now() - Duration::seconds(secs),
        reason,
    }
}

#[test]
fn test_roundtrip_preserves_reason() {
    let temp = TempDir::new().unwrap();
    let report = SchedulingReport {
        blocked: vec![blocked_for(
            120,
            BlockReason::Dependency {
                dependency: "backend-features".to_string(),
                detail: "Completed but not merged yet".to_string(),
                self_resolving: true,
            },
        )],
        codex_lane_unavailable: Some("codex CLI not found".to_string()),
        agy_lane_unavailable: None,
        native_subagents: Vec::new(),
        provider_limits: None,
        unbound_units: Vec::new(),
    };

    write(temp.path(), &report);
    let loaded = read(temp.path()).unwrap().expect("report should exist");

    assert_eq!(loaded, report);
}

#[test]
fn test_recently_queued_stage_is_not_reported() {
    let temp = TempDir::new().unwrap();
    write(
        temp.path(),
        &SchedulingReport {
            blocked: vec![blocked_for(5, BlockReason::Held)],
            ..SchedulingReport::default()
        },
    );

    // Normal scheduling latency must not produce alert noise.
    assert!(alerts(temp.path(), true).is_empty());
}

#[test]
fn test_long_queued_stage_reports_reason_and_duration() {
    let temp = TempDir::new().unwrap();
    write(
        temp.path(),
        &SchedulingReport {
            blocked: vec![blocked_for(
                600,
                BlockReason::Dependency {
                    dependency: "backend-features".to_string(),
                    detail: "Completed but not merged yet".to_string(),
                    self_resolving: true,
                },
            )],
            ..SchedulingReport::default()
        },
    );

    let alerts = alerts(temp.path(), true);
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].severity, Severity::Info);
    assert!(alerts[0].text.contains("web-features queued"));
    assert!(alerts[0].text.contains("backend-features"));
    assert!(alerts[0].text.contains("not merged"));
}

#[test]
fn test_non_self_resolving_block_is_a_warning() {
    let temp = TempDir::new().unwrap();
    write(
        temp.path(),
        &SchedulingReport {
            blocked: vec![blocked_for(
                600,
                BlockReason::Dependency {
                    dependency: "backend-core".to_string(),
                    detail: "Skipped — dependents can never become ready".to_string(),
                    self_resolving: false,
                },
            )],
            ..SchedulingReport::default()
        },
    );

    assert_eq!(alerts(temp.path(), true)[0].severity, Severity::Warning);
}

#[test]
fn test_concurrency_limit_is_self_resolving() {
    assert!(BlockReason::ConcurrencyLimit { running: 4, max: 4 }.self_resolving());
    assert!(!BlockReason::Held.self_resolving());
}

#[test]
fn test_uncertain_ownership_needs_an_operator() {
    let detail = "session ownership is uncertain".to_string();
    let reason = BlockReason::OwnershipUncertain { detail };
    assert!(!reason.self_resolving());
    assert_eq!(reason.describe(), "session ownership is uncertain");
}

#[test]
fn test_stopped_daemon_suppresses_stale_block_alerts() {
    // A SIGKILLed daemon cannot run its shutdown cleanup, so the report
    // outlives it. Those entries describe scheduling that is no longer
    // happening and must not render as live warnings.
    let temp = TempDir::new().unwrap();
    write(
        temp.path(),
        &SchedulingReport {
            blocked: vec![blocked_for(600, BlockReason::Held)],
            ..SchedulingReport::default()
        },
    );

    assert!(alerts(temp.path(), false).is_empty());
    assert_eq!(alerts(temp.path(), true).len(), 1);
}

#[test]
fn test_unavailable_codex_lane_alerts_only_while_the_daemon_runs() {
    let temp = TempDir::new().unwrap();
    let report = SchedulingReport {
        codex_lane_unavailable: Some("native worker boundary is unqualified".to_string()),
        ..SchedulingReport::default()
    };
    write(temp.path(), &report);

    let live = alerts(temp.path(), true);
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].severity, Severity::Warning);
    assert!(live[0]
        .text
        .starts_with("Codex lane unavailable: native worker boundary is unqualified"));
    assert!(alerts(temp.path(), false).is_empty());
}

#[test]
fn test_unavailable_agy_lane_alerts_on_its_own_line() {
    let temp = TempDir::new().unwrap();
    let report = SchedulingReport {
        agy_lane_unavailable: Some("agy CLI not found".to_string()),
        ..SchedulingReport::default()
    };
    write(temp.path(), &report);

    let live = alerts(temp.path(), true);
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].severity, Severity::Warning);
    assert_eq!(
        live[0].text,
        "Agy lane unavailable: agy CLI not found — stages listing agy run on Claude"
    );
    assert!(alerts(temp.path(), false).is_empty());
}

#[test]
fn test_missing_report_yields_no_alerts() {
    let temp = TempDir::new().unwrap();
    assert!(alerts(temp.path(), true).is_empty());
}

#[test]
fn test_severity_markers() {
    assert_eq!(Severity::Critical.marker(), "\u{2716}");
    assert_eq!(Severity::Warning.marker(), "!");
    assert_eq!(Severity::Info.marker(), "\u{00b7}");
}

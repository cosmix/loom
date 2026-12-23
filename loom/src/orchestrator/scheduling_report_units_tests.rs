//! Alert rendering and compatibility tests for unit scheduling report fields.

use chrono::{TimeZone, Utc};
use tempfile::TempDir;

use super::*;
use crate::models::stage::Implementer;
use crate::orchestrator::scheduling_report::{alerts, write, ProviderLimit, UnboundUnit};

#[test]
fn a_standing_limit_renders_one_info_line() {
    let at = Utc.with_ymd_and_hms(2026, 12, 20, 10, 0, 0).unwrap();
    let report = SchedulingReport {
        provider_limits: Some(vec![ProviderLimit {
            provider: Implementer::Codex,
            limit: 2,
            cut_from: 5,
            signal_at: at,
        }]),
        ..SchedulingReport::default()
    };

    let lines = limit_alerts(&report);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].severity, Severity::Info);
    assert_eq!(
        lines[0].text,
        "codex: working limit 2 since 2026-12-20T10:00:00Z, cut from 5 after a throttle"
    );
}

#[test]
fn an_unbound_unit_renders_one_info_line() {
    let since = Utc.with_ymd_and_hms(2026, 12, 20, 10, 0, 0).unwrap();
    let report = SchedulingReport {
        unbound_units: vec![UnboundUnit {
            stage_id: "orders-api".to_string(),
            unit_id: "w2-store".to_string(),
            agent_type: "loom-software-developer".to_string(),
            since,
        }],
        ..SchedulingReport::default()
    };

    let lines = unbound_alerts(&report);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].severity, Severity::Info);
    assert_eq!(
        lines[0].text,
        "orders-api/w2-store: its loom-software-developer start could not be tied to the unit since 2026-12-20T10:00:00Z; it ends when every unbound loom-software-developer worker of the session has returned"
    );
}

#[test]
fn a_report_without_limits_renders_no_unit_line() {
    let report = SchedulingReport::default();
    assert!(limit_alerts(&report).is_empty());
    assert!(unbound_alerts(&report).is_empty());
}

#[test]
fn a_report_without_the_new_fields_serialises_as_before() {
    let value = serde_json::to_value(SchedulingReport::default()).expect("serialise report");
    let obj = value.as_object().expect("report JSON object");
    assert_eq!(obj.len(), 1);
    assert!(obj.contains_key("blocked"));

    let legacy = r#"{"blocked":[],"codex_lane_unavailable":"codex CLI not found"}"#;
    let parsed: SchedulingReport = serde_json::from_str(legacy).expect("parse legacy report");
    assert_eq!(
        parsed.codex_lane_unavailable.as_deref(),
        Some("codex CLI not found")
    );
    assert!(parsed.native_subagents.is_empty());
    assert_eq!(parsed.provider_limits, None);
    assert!(parsed.unbound_units.is_empty());
}

#[test]
fn alerts_show_a_standing_limit_while_the_daemon_runs() {
    let temp = TempDir::new().unwrap();
    let at = Utc.with_ymd_and_hms(2026, 12, 20, 10, 0, 0).unwrap();
    let report = SchedulingReport {
        provider_limits: Some(vec![ProviderLimit {
            provider: Implementer::Codex,
            limit: 2,
            cut_from: 5,
            signal_at: at,
        }]),
        ..SchedulingReport::default()
    };
    write(temp.path(), &report);

    let live = alerts(temp.path(), true);
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].severity, Severity::Info);
    assert_eq!(
        live[0].text,
        "codex: working limit 2 since 2026-12-20T10:00:00Z, cut from 5 after a throttle"
    );
    assert!(alerts(temp.path(), false).is_empty());
}

//! Contract test: the dashboard dispatches `GET /api/statistics` and reads the
//! statistics home it was started with, never the real user directory.

use std::fs;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::tests::{body, request, skip_without_loopback, start_with, stop, workspace};
use super::ServeOptions;

const PLAN_ID: &str = "20261103T100000Z-served-0001";

fn archived_record() -> Value {
    let tokens = json!({ "input": 10, "cache_write": 20, "cache_read": 30, "output": 5 });
    json!({
        "schema_version": 1,
        "plan_id": PLAN_ID,
        "plan_name": "Served plan",
        "started_at": "2026-11-03T10:00:00Z",
        "ended_at": "2026-11-03T11:00:00Z",
        "wall_secs": 3600,
        "execution_secs": 3600,
        "totals": tokens,
        "stages": [{
            "id": "build",
            "name": "Build",
            "stage_type": "standard",
            "status": "completed",
            "started_at": "2026-11-03T10:00:00Z",
            "completed_at": "2026-11-03T11:00:00Z",
            "execution_secs": 3600,
            "model": null,
            "effort": null,
            "phases": [{
                "phase": "executing",
                "started_at": "2026-11-03T10:00:00Z",
                "ended_at": "2026-11-03T11:00:00Z",
            }],
            "tokens": tokens,
        }],
        "models": [{
            "model": "claude-sonnet-5-5",
            "effort": null,
            "lane": "claude",
            "agents": 1,
            "tokens": tokens,
        }],
    })
}

#[test]
fn get_api_statistics_serves_the_archive() {
    if skip_without_loopback("get_api_statistics_serves_the_archive") {
        return;
    }
    let home = TempDir::new().expect("stats home");
    let archive = home.path().join("stats").join("plans");
    fs::create_dir_all(&archive).expect("create archive");
    let encoded = serde_json::to_vec(&archived_record()).expect("encode record");
    fs::write(archive.join(format!("{PLAN_ID}.json")), encoded).expect("write record");
    let (_temp, base) = workspace();
    let options = ServeOptions {
        stats_home: Some(home.path().to_path_buf()),
        ..ServeOptions::default()
    };
    let (port, running, _) = start_with(base, options);

    let response = request(
        port,
        "GET /api/statistics HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    stop(running);

    assert!(
        response.starts_with("HTTP/1.1 200"),
        "expected 200: {response:.200}"
    );
    let stats: Value = serde_json::from_str(body(&response)).expect("body is JSON");
    let ids: Vec<&str> = stats["plans"]
        .as_array()
        .expect("plans array")
        .iter()
        .filter_map(|plan| plan["plan_id"].as_str())
        .collect();
    assert_eq!(ids, [PLAN_ID]);
}

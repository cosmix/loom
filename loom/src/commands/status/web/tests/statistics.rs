//! Socket tests of the statistics routes, each over a scratch loom home.

use std::path::Path;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::remote::{bootstrap_cookie, dashboard_options, skip_without_wildcard, start_dashboard};
use super::{
    assert_security_headers, body, request, skip_without_loopback, start_with, stop, workspace,
};
use crate::commands::status::web::ServeOptions;
use crate::global_stats::GlobalStats;

const PLAN_ID: &str = "20261103T100000Z-routes-0001";

/// A scratch loom home archiving one plan.
fn stats_home() -> TempDir {
    let home = TempDir::new().expect("stats home");
    let archive = home.path().join("stats/plans");
    std::fs::create_dir_all(&archive).expect("create archive");
    let record = json!({
        "schema_version": 1,
        "plan_id": PLAN_ID,
        "plan_name": "Routes",
        "started_at": "2026-11-03T10:00:00Z",
        "ended_at": "2026-11-03T11:00:00Z",
        "wall_secs": 3600,
        "execution_secs": 0,
        "totals": { "input": 0, "cache_write": 0, "cache_read": 0, "output": 0 },
        "stages": [],
        "models": [],
    });
    std::fs::write(archive.join(format!("{PLAN_ID}.json")), record.to_string())
        .expect("write record");
    home
}

fn options(home: &Path, base: ServeOptions) -> ServeOptions {
    ServeOptions {
        stats_home: Some(home.to_path_buf()),
        ..base
    }
}

fn get(path: &str, headers: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n{headers}Connection: close\r\n\r\n")
}

#[test]
fn the_statistics_routes_answer_over_a_socket() {
    if skip_without_loopback("the_statistics_routes_answer_over_a_socket") {
        return;
    }
    let home = stats_home();
    let (_temp, base) = workspace();
    let (port, running, _) = start_with(base, options(home.path(), ServeOptions::default()));

    let dataset = request(port, &get("/api/statistics", ""));
    let plan = request(port, &get(&format!("/api/statistics/plans/{PLAN_ID}"), ""));
    let missing = request(port, &get("/api/statistics/plans/absent", ""));
    let foreign = request(
        port,
        &get("/api/statistics", "Origin: http://evil.example\r\n"),
    );
    let posted = request(
        port,
        "POST /api/statistics HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\n\r\n",
    );
    stop(running);

    assert!(dataset.starts_with("HTTP/1.1 200"), "{dataset}");
    assert_security_headers(&dataset);
    assert!(dataset.contains("application/json; charset=utf-8"));
    let stats: GlobalStats = serde_json::from_str(body(&dataset)).expect("a GlobalStats body");
    assert_eq!(stats.plans.len(), 1);
    assert!(plan.starts_with("HTTP/1.1 200"), "{plan}");
    let record: Value = serde_json::from_str(body(&plan)).expect("a record body");
    assert_eq!(record["plan_id"], PLAN_ID);
    assert!(missing.starts_with("HTTP/1.1 404"), "{missing}");
    let error: Value = serde_json::from_str(body(&missing)).expect("a JSON error body");
    assert!(error["error"].is_string(), "{error}");
    assert!(foreign.starts_with("HTTP/1.1 403"), "{foreign}");
    assert!(posted.starts_with("HTTP/1.1 405"), "{posted}");
}

#[test]
fn a_remote_reader_needs_the_cookie_for_statistics_only() {
    if skip_without_wildcard("a_remote_reader_needs_the_cookie_for_statistics_only") {
        return;
    }
    let home = stats_home();
    let (_temp, base) = workspace();
    let (port, running) = start_dashboard(base, options(home.path(), dashboard_options()));
    let host = format!("Host: 127.0.0.1:{port}\r\n");
    let fetch = |path: &str, cookie: &str| {
        request(port, &format!("GET {path} HTTP/1.1\r\n{host}{cookie}\r\n"))
    };
    let plan_path = format!("/api/statistics/plans/{PLAN_ID}");

    let refused = fetch("/api/statistics", "");
    let refused_plan = fetch(&plan_path, "");
    let status = fetch("/api/status", "");
    let cookie = format!("Cookie: {}\r\n", bootstrap_cookie(port));
    let admitted = fetch("/api/statistics", &cookie);
    let admitted_plan = fetch(&plan_path, &cookie);
    stop(running);

    for response in [&refused, &refused_plan] {
        assert!(response.starts_with("HTTP/1.1 401"), "{response}");
        assert!(body(response).contains("dashboard cookie required"));
    }
    assert!(status.starts_with("HTTP/1.1 200"), "{status}");
    assert!(admitted.starts_with("HTTP/1.1 200"), "{admitted}");
    assert!(admitted_plan.starts_with("HTTP/1.1 200"), "{admitted_plan}");
}

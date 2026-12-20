//! Contract: the time-left pass covers agy, and its input fingerprint names
//! the agy snapshot and history so a new agy reading refreshes the estimate.

use super::{quota_inputs, quota_left};
use crate::quota::cache::provider_path;
use crate::tokens::model::QuotaProvider;
use crate::tokens::tests_fixture::{body, Fixture};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::DirBuilderExt;

const NOW: i64 = 1_792_000_000;
const RESET: i64 = NOW + 7_980;

fn row(at: i64, used: f64, resets_at: Option<i64>) -> Value {
    let five = json!({"kind": "five-hour", "used_percent": used, "resets_at": resets_at});
    json!({"schema_version": 1, "observed_at": at, "windows": [five], "plan": null})
}

fn write_history(fx: &Fixture, provider: &str, rows: &[Value]) {
    let dir = fx.work_root.join("quota").join("history");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .expect("history dir");
    let lines: Vec<String> = rows.iter().map(Value::to_string).collect();
    fs::write(dir.join(format!("{provider}.jsonl")), body(&lines)).expect("history");
}

#[test]
fn agy_time_left() {
    let fx = Fixture::new();
    write_history(
        &fx,
        "agy",
        &[
            row(NOW - 1_530, 40.0, Some(RESET)),
            row(NOW - 630, 50.0, Some(RESET)),
        ],
    );

    let left = quota_left(&fx.work_root, NOW);
    assert!(
        left.iter()
            .any(|entry| entry.provider == QuotaProvider::Agy),
        "no agy time-left entry in {left:?}"
    );

    let inputs = quota_inputs(&fx.work_root);
    let agy_snapshot = provider_path(&fx.work_root, "agy");
    let agy_history = fx.work_root.join("quota").join("history").join("agy.jsonl");
    assert!(
        inputs.contains(&agy_snapshot),
        "{inputs:?} misses the agy snapshot"
    );
    assert!(
        inputs.contains(&agy_history),
        "{inputs:?} misses the agy history"
    );

    assert_eq!(
        serde_json::to_value(QuotaProvider::Agy).unwrap(),
        json!("agy")
    );
}

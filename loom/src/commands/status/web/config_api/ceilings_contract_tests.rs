//! Contract of stage admission: the web configuration carries each key of
//! `[ceilings]` at both scopes, enforces its range and shows the waiting figures.

use std::path::Path;

use serde_json::{json, Value};

use super::{payload, update};
use crate::fs::work_dir::WorkDir;
use crate::plan_stats::waits::contract_tests::seed_plan;
use crate::user_config::redirect_user_config;

/// Each key with its default, a user value and a project value.
const KEYS: [(&str, u32, u32, u32); 5] = [
    ("ceilings.claude_workers", 0, 3, 13),
    ("ceilings.codex_workers", 0, 4, 14),
    ("ceilings.agy_workers", 0, 5, 15),
    ("ceilings.max_parallel", 6, 7, 17),
    ("ceilings.shift_percent", 75, 60, 61),
];
const CODEX_LINE: &str = "ready codex workers waited 40 s behind a limit after a throttle \
    (waits: 2) and 0 s behind the ceiling (waits: 0), runs: 1";
const SHIFT_LINE: &str = "units shifted (runs: 1): 5 from claude on quota headroom";

/// Archive one record of the project at `root` with Codex waits and Claude shifts.
fn publish_waits(home: &Path, root: &Path) {
    let project = crate::planning::runtime::project_name(root).expect("project name");
    seed_plan(home, &project, 1, 0, 1);
    let archive = std::fs::read_dir(home.join("stats/plans"))
        .expect("list the archive")
        .map(|file| file.expect("archive entry").path())
        .next()
        .expect("the archived record");
    let bytes = std::fs::read(&archive).expect("read the record");
    let mut record: Value = serde_json::from_slice(&bytes).expect("the record is JSON");
    let provider = |waited: Value, shifted: u64| {
        json!({
            "behind_limit": waited,
            "behind_ceiling": {"secs": 0, "count": 0},
            "shifted_leading": shifted,
            "shifted_no_room": 0,
            "shifted_unavailable": 0,
        })
    };
    record["waits"] = json!({
        "stages": {"secs": 90, "count": 4},
        "claude": provider(json!({"secs": 11, "count": 1}), 5),
        "codex": provider(json!({"secs": 40, "count": 2}), 0),
        "agy": provider(json!({"secs": 13, "count": 3}), 0),
    });
    std::fs::write(&archive, record.to_string()).expect("write the record");
}

/// The payload's entry for `key`.
fn entry(base: &Path, key: &str) -> Value {
    let body = payload(base).expect("build the config payload");
    let json: Value = serde_json::from_str(&body).expect("the payload is JSON");
    let entries = json["entries"].as_array().expect("entries is an array");
    entries
        .iter()
        .find(|entry| entry["name"] == key)
        .unwrap_or_else(|| panic!("the payload must list {key}"))
        .clone()
}

/// The status and body of a request that sets `key` to `value` at `scope`.
fn post(base: &Path, scope: &str, key: &str, value: u32) -> (u16, String) {
    let body = json!({"scope": scope, "name": key, "value": value}).to_string();
    update(base, body.as_bytes())
}

fn assert_out_of_range_is_refused(base: &Path) {
    for (key, value) in [
        ("ceilings.shift_percent", 0),
        ("ceilings.shift_percent", 101),
        ("ceilings.max_parallel", 0),
    ] {
        for scope in ["user", "project"] {
            let before = entry(base, key);
            let (status, response) = post(base, scope, key, value);
            assert_eq!(status, 400, "{key} {value} at {scope}: {response}");
            assert_eq!(entry(base, key), before, "a refused value changed {key}");
        }
    }
}

#[test]
fn ceilings_keys_on_the_web() {
    let tree = tempfile::tempdir().expect("temp tree");
    let base = tree.path();
    let _redirect = redirect_user_config(base.join("user-config.toml"));
    WorkDir::new(base)
        .expect("build work dir")
        .initialize()
        .expect("initialize work dir");
    for (key, default, _, _) in KEYS {
        let listed = entry(base, key);
        assert_eq!(listed["scopes"], json!(["user", "project"]), "{key}");
        assert_eq!(listed["default"], default, "{key}");
        assert_eq!(listed["effective"]["value"], default, "{key}");
    }

    for (key, _, user, project) in KEYS {
        for (scope, value) in [("user", user), ("project", project)] {
            let (status, response) = post(base, scope, key, value);
            assert_eq!(status, 200, "{key} at {scope}: {response}");
        }
    }
    for (key, _, user, project) in KEYS {
        let listed = entry(base, key);
        assert_eq!(listed["user"]["value"], user, "{key}");
        assert_eq!(listed["project"]["value"], project, "{key}");
    }
    assert_out_of_range_is_refused(base);

    publish_waits(base, base);
    assert_eq!(entry(base, "ceilings.codex_workers")["figure"], CODEX_LINE);
    assert_eq!(entry(base, "ceilings.shift_percent")["figure"], SHIFT_LINE);
}

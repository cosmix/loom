//! Contract `web-entry-carries-the-waiting-figure`: the dashboard's config payload gives the
//! `ceilings.check_commands` entry a `figure` holding the waiting line of the tree's own project,
//! and gives no entry a `figure` key when the tree has no initialized workspace.

use std::path::Path;

use serde_json::Value;
use tempfile::TempDir;

use crate::fs::work_dir::WorkDir;
use crate::plan_stats::waits::contract_tests::seed_surface_plans;
use crate::user_config::redirect_user_config;

/// Every entry of the payload for `base` that carries a `figure` key (null included), as
/// `(name, figure)`. Asserts the payload lists `ceilings.check_commands`.
fn figures(base: &Path) -> Vec<(String, Value)> {
    let body = super::payload(base).expect("build the config payload");
    let json: Value = serde_json::from_str(&body).expect("payload is JSON");
    let entries = json["entries"].as_array().expect("entries is an array");
    assert!(!entries.is_empty(), "entries must not be empty: {json}");
    assert!(
        entries
            .iter()
            .any(|entry| entry["name"] == "ceilings.check_commands"),
        "the payload must list ceilings.check_commands: {json}"
    );
    entries
        .iter()
        .filter(|entry| entry.get("figure").is_some())
        .map(|entry| {
            let name = entry["name"].as_str().expect("entry name is a string");
            (name.to_owned(), entry["figure"].clone())
        })
        .collect()
}

#[test]
fn web_entry_carries_the_waiting_figure() {
    {
        let tree = TempDir::new().expect("temp tree");
        let base = tree.path();
        let _redirect = redirect_user_config(base.join("user-config.toml"));
        WorkDir::new(base)
            .expect("build work dir")
            .initialize()
            .expect("initialize work dir");
        let line = seed_surface_plans(base, base);
        assert_eq!(
            figures(base),
            vec![("ceilings.check_commands".to_string(), Value::String(line))]
        );
    }
    {
        let tree = TempDir::new().expect("temp tree");
        let base = tree.path();
        let _redirect = redirect_user_config(base.join("user-config.toml"));
        seed_surface_plans(base, base);
        let archived = std::fs::read_dir(base.join("stats/plans"))
            .expect("the archive holds plans")
            .count();
        assert!(archived > 0, "the archive must hold plans under this tree");
        assert!(
            figures(base).is_empty(),
            "no initialized workspace, so no entry carries a figure"
        );
    }
}

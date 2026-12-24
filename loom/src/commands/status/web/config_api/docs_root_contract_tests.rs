//! Contract test: the dashboard's `docs.root` entry carries a note naming
//! `loom docs move` when the tree and the preference disagree, and none
//! otherwise.

use std::path::Path;

use serde_json::Value;
use tempfile::TempDir;

fn docs_root_entry(repo: &Path) -> Value {
    let body = super::payload(repo).expect("build the config payload");
    let json: Value = serde_json::from_str(&body).expect("payload is JSON");
    json["entries"]
        .as_array()
        .expect("entries is an array")
        .iter()
        .find(|entry| entry["name"] == "docs.root")
        .cloned()
        .expect("the payload must list docs.root")
}

#[test]
fn config_note_on_mismatch() {
    let repo = TempDir::new().expect("temp repo");
    std::fs::create_dir_all(repo.path().join("doc/loom/knowledge")).expect("knowledge tree");
    std::fs::write(repo.path().join("doc/loom/knowledge/INDEX.md"), "# Index\n").expect("index");
    let config = repo.path().join(".loom/work/config.toml");
    std::fs::create_dir_all(config.parent().expect("parent")).expect("work dir");
    std::fs::write(&config, "[docs]\nroot = \"docs\"\n").expect("project config");

    let mismatched = docs_root_entry(repo.path());
    let note = mismatched["note"]
        .as_str()
        .unwrap_or_else(|| panic!("a mismatch must carry a note: {mismatched}"));
    assert!(note.contains("loom docs move docs"), "note: {note}");

    std::fs::write(&config, "").expect("drop the [docs] table");
    let agreed = docs_root_entry(repo.path());
    assert!(
        agreed.get("note").is_none(),
        "no mismatch, no note key: {agreed}"
    );
}

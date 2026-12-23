//! Contracts for the deletion of code nothing reads.
//!
//! Each searched name is split inside the word with `concat!`, so a search of
//! the tree for a deleted name does not match this file.

use std::fs;
use std::path::{Path, PathBuf};

use loom::native_worker::model::Phase;
use loom::verify::review::fingerprint::fingerprint_from;
use loom::verify::review::store::ReviewRound;
use serde_json::{json, Value};

const DELETED_NAMES: [&str; 7] = [
    concat!("queued", "_after"),
    concat!("queued", "_line"),
    concat!("UNIT_DEAD", "LINE_MS"),
    concat!("is_", "mixed"),
    concat!("log_hook", "_event"),
    concat!("read_session", "_events"),
    concat!("behaviour", "_digest"),
];

const DELETED_EVENT_LOG_METHODS: [&str; 3] = [
    concat!("fn with_", "payload"),
    concat!("fn to_json", "_line"),
    concat!("fn ", "new"),
];

const EVENTS_FILE: &str = "loom/src/hooks/events.rs";
const PHASES_FILE: &str = "web/src/api/token-schema.ts";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read_source(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()))
}

/// Every `.rs` file under `dir`, without following symlinks.
fn collect_rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("failed to list {}: {error}", dir.display()));
    for entry in entries {
        let entry =
            entry.unwrap_or_else(|error| panic!("failed to list {}: {error}", dir.display()));
        let path = entry.path();
        let kind = entry
            .file_type()
            .unwrap_or_else(|error| panic!("failed to stat {}: {error}", path.display()));
        if kind.is_dir() {
            collect_rust_files(&path, files);
        } else if kind.is_file() && path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// Whether `line` holds `word` with no identifier character on either side.
fn holds_word(line: &str, word: &str) -> bool {
    let in_name = |character: char| character.is_alphanumeric() || character == '_';
    line.match_indices(word).any(|(start, _)| {
        let before = line[..start].chars().next_back();
        let after = line[start + word.len()..].chars().next();
        !before.is_some_and(in_name) && !after.is_some_and(in_name)
    })
}

fn hits(path: &str, source: &str, words: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (index, line) in source.lines().enumerate() {
        for word in words.iter().filter(|word| holds_word(line, word)) {
            found.push(format!("{path}:{}: {word}", index + 1));
        }
    }
    found
}

#[test]
fn unread_items_are_gone_from_the_source() {
    let root = repo_root();
    let this_file = root.join("loom/tests/unread_code_contracts.rs");
    let mut files = Vec::new();
    for dir in ["loom/src", "loom/tests"] {
        collect_rust_files(&root.join(dir), &mut files);
    }
    files.retain(|path| *path != this_file);
    files.sort();
    assert!(
        files.len() > 500,
        "the walk read only {} files",
        files.len()
    );

    let events = read_source(&root.join(EVENTS_FILE));
    assert!(
        events
            .lines()
            .any(|line| holds_word(line, "fn read_stage_events")),
        "{EVENTS_FILE} no longer defines read_stage_events, which stage recovery reads"
    );

    let mut found = hits(EVENTS_FILE, &events, &DELETED_EVENT_LOG_METHODS);
    for path in &files {
        let shown = path.strip_prefix(&root).unwrap_or(path).display();
        found.extend(hits(&shown.to_string(), &read_source(path), &DELETED_NAMES));
    }
    assert!(
        found.is_empty(),
        "deleted items are still in the source:\n{}",
        found.join("\n")
    );
}

fn round_without_behaviour() -> Value {
    json!({
        "version": 1,
        "round": 1,
        "agent_id": "agent-1",
        "harvested_at": "2026-01-02T03:04:05Z",
        "fingerprint": "sha256:00",
        "base": "base",
        "files": { "a.rs": "00" },
        "malformed": null,
        "findings": [],
        "resolved": [],
        "unresolved": [],
        "suggestion_memory_ids": [],
    })
}

#[test]
fn review_records_carry_no_behaviour_map() {
    let entries = [("a.rs".to_string(), Some(b"fn a() {}\n".to_vec()))];
    let fingerprint = serde_json::to_value(fingerprint_from("base", &entries))
        .expect("a change fingerprint serialises");
    let round: ReviewRound = serde_json::from_value(round_without_behaviour())
        .expect("a round without a behaviour key parses");
    let round = serde_json::to_value(round).expect("a review round serialises");

    for (record, value) in [("fingerprint", &fingerprint), ("round", &round)] {
        assert!(
            value["files"].get("a.rs").is_some_and(Value::is_string),
            "the {record} lost its files entry: {value}"
        );
        assert!(
            value.get("behaviour").is_none(),
            "the {record} still carries a behaviour map: {value}"
        );
    }

    let mut older = round_without_behaviour();
    older["behaviour"] = json!({});
    let refusal = serde_json::from_value::<ReviewRound>(older)
        .expect_err("a round with a behaviour key must be refused")
        .to_string();
    assert!(
        refusal.contains("unknown field") && refusal.contains("behaviour"),
        "the round was refused for another reason: {refusal}"
    );
}

/// The double-quoted entries of the `CODEX_PHASES` list in `source`.
fn web_phases(source: &str) -> Vec<String> {
    let (_, rest) = source
        .split_once("export const CODEX_PHASES = [")
        .unwrap_or_else(|| panic!("{PHASES_FILE} does not define CODEX_PHASES"));
    let (list, _) = rest
        .split_once(']')
        .unwrap_or_else(|| panic!("the CODEX_PHASES list of {PHASES_FILE} is not closed"));
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

#[test]
fn web_job_phases_are_the_phases_the_daemon_writes() {
    let written: Vec<String> = [
        Phase::Admitted,
        Phase::Starting,
        Phase::Running,
        Phase::Finalizing,
        Phase::Terminal,
    ]
    .iter()
    .map(|phase| {
        let value = serde_json::to_value(phase).expect("a phase serialises");
        value.as_str().expect("a phase is a string").to_string()
    })
    .collect();
    assert_eq!(
        written,
        ["admitted", "starting", "running", "finalizing", "terminal"]
    );

    let listed = web_phases(&read_source(&repo_root().join(PHASES_FILE)));
    let unknown: Vec<&String> = listed
        .iter()
        .filter(|phase| serde_json::from_value::<Phase>(json!(phase)).is_err())
        .collect();
    assert!(
        unknown.is_empty(),
        "{PHASES_FILE} lists phases the daemon never writes: {unknown:?}"
    );
    assert_eq!(
        listed, written,
        "{PHASES_FILE} does not list the phases the daemon writes"
    );
}

//! Contracts of stage native-subagents; written by its contract writer.

use std::path::PathBuf;

use chrono::Utc;

use crate::native_worker::index::family_record;
use crate::native_worker::model::{
    NativeChild, NativeManifest, NativeUnitState, Ownership, Phase, Provider,
};

const SECTION: &str = "## Subagents of this unit";
const CHANGED: [&str; 2] = ["src/alpha.rs", "docs/beta.md"];

fn child(id: &str, title: Option<&str>, live: bool, ended: bool) -> NativeChild {
    NativeChild {
        id: id.to_string(),
        title: title.map(str::to_string),
        parent: None,
        live,
        ended,
        first_seen: Utc::now(),
    }
}

fn unit_state(children: Vec<NativeChild>) -> NativeUnitState {
    let now = Utc::now();
    NativeUnitState {
        manifest: NativeManifest {
            v: 1,
            stage_id: "native-subagents".to_string(),
            unit_id: "u1".to_string(),
            invocation_id: "inv-0123456789abcdef0123456789abcdef".to_string(),
            owner_session_id: "session-1".to_string(),
            workspace_root: PathBuf::from("/work"),
            brief_path: PathBuf::from("/work/brief.md"),
            brief_sha256: "0".repeat(64),
            model: "gpt-6.1-terra".to_string(),
            effort: "medium".to_string(),
            deadline_secs: 1500,
            created_at: now,
            provider: Provider::Codex,
            subagents: true,
            subagents_off: None,
        },
        phase: Phase::Running,
        outcome: None,
        outcome_reason: None,
        ownership: Ownership::Held,
        thread_id: Some("thr-1".to_string()),
        cancel_requested: false,
        last_progress_at: now,
        report: None,
        messages: Vec::new(),
        after: Vec::new(),
        startable_since: now,
        throttle: None,
        children,
    }
}

/// The family record of a unit with `children` and the changed files of `CHANGED`.
fn record(children: Vec<NativeChild>) -> Option<String> {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let changed: Vec<String> = CHANGED.iter().map(|path| path.to_string()).collect();
    family_record(dir.path(), &unit_state(children), &changed)
}

fn lines_with<'a>(text: &'a str, needle: &str) -> Vec<&'a str> {
    text.lines().filter(|line| line.contains(needle)).collect()
}

fn assert_names_children_and_changes(text: &str) {
    assert!(
        text.lines().any(|line| line == SECTION),
        "the record must carry the line `{SECTION}`:\n{text}"
    );
    for id in ["child-one", "child-two", "Test investigator"] {
        assert!(text.contains(id), "the record must name `{id}`:\n{text}");
    }
    for path in CHANGED {
        assert!(
            text.contains(path),
            "the record must name the changed file `{path}`:\n{text}"
        );
    }
}

#[test]
fn the_family_record_names_every_child() {
    let children = vec![
        child("child-one", Some("Test investigator"), false, true),
        child("child-two", None, true, false),
    ];
    let Some(text) = record(children) else {
        panic!("a unit whose children ran must have a family record");
    };
    assert_names_children_and_changes(&text);
    let no_end = lines_with(&text, "no end");
    assert!(
        no_end
            .iter()
            .any(|line| line.contains("child-two") && !line.contains("child-one")),
        "a line must flag child-two, and only child-two, as reporting no end:\n{text}"
    );
    assert_eq!(
        record(Vec::new()),
        None,
        "a unit without children has no family record"
    );
    assert_no_end_flag_when_every_child_ended();
}

fn assert_no_end_flag_when_every_child_ended() {
    let children = vec![
        child("child-one", Some("Test investigator"), false, true),
        child("child-two", None, false, true),
    ];
    let Some(text) = record(children) else {
        panic!("a unit whose children ran must have a family record");
    };
    let no_end = lines_with(&text, "no end");
    assert!(
        no_end.is_empty(),
        "no line may report a missing end when every child ended: {no_end:?}"
    );
}

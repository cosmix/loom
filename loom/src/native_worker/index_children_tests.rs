use std::fs;
use std::path::PathBuf;

use chrono::{TimeZone, Utc};
use tempfile::TempDir;

use super::{children_line, family_record, CAPPED_MARKER};
use crate::native_worker::index::fold;
use crate::native_worker::model::{
    EventRecord, NativeChild, NativeEvent, NativeManifest, NativeUnitState, Outcome, Provider,
    NATIVE_DEADLINE_SECS,
};
use crate::native_worker::store;

fn manifest() -> NativeManifest {
    NativeManifest {
        provider: Provider::Codex,
        v: 1,
        stage_id: "stage".into(),
        unit_id: "unit-1".into(),
        invocation_id: format!("inv-{:032x}", 1),
        owner_session_id: "session".into(),
        workspace_root: PathBuf::from("/workspace"),
        brief_path: PathBuf::from("/workspace/brief.md"),
        brief_sha256: crate::utils::sha256_hex(b"brief"),
        model: "gpt-6.1-terra".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc.timestamp_opt(0, 0).unwrap(),
        subagents: true,
        subagents_off: None,
    }
}

fn child_event(id: &str, title: Option<&str>, live: bool) -> NativeEvent {
    NativeEvent::Child {
        id: id.into(),
        title: title.map(str::to_owned),
        parent: None,
        live,
    }
}

fn state_from(events: Vec<NativeEvent>) -> NativeUnitState {
    let records: Vec<EventRecord> = events
        .into_iter()
        .enumerate()
        .map(|(index, event)| EventRecord {
            seq: index as u64 + 1,
            at: Utc.timestamp_opt(index as i64 + 1, 0).unwrap(),
            event,
        })
        .collect();
    fold(manifest(), &records)
}

fn child(id: &str, title: Option<&str>, live: bool, ended: bool) -> NativeChild {
    NativeChild {
        id: id.into(),
        title: title.map(str::to_owned),
        parent: None,
        live,
        ended,
        first_seen: Utc.timestamp_opt(1, 0).unwrap(),
    }
}

#[test]
fn no_children_prints_nothing() {
    let work = TempDir::new().unwrap();
    let state = state_from(vec![NativeEvent::Admitted]);
    assert_eq!(children_line(&[]), None);
    assert_eq!(family_record(work.path(), &state, &[]), None);
}

#[test]
fn line_names_each_state() {
    let children = vec![
        child("c-live-t", Some("Investigate"), true, false),
        child("c-live", None, true, false),
        child("c-ended-t", Some("Patch store"), false, true),
        child("c-ended", None, false, true),
        child("c-stopped-t", Some("Check API"), false, false),
        child("c-stopped", None, false, false),
    ];
    let expected = concat!(
        "children: ",
        "c-live-t (Investigate) live, ",
        "c-live live, ",
        "c-ended-t (Patch store) ended, ",
        "c-ended ended, ",
        "c-stopped-t (Check API) stopped, ",
        "c-stopped stopped"
    );
    assert_eq!(children_line(&children).as_deref(), Some(expected));
}

#[test]
fn family_record_counts_and_flags_incomplete() {
    let work = TempDir::new().unwrap();
    let state = state_from(vec![
        NativeEvent::Admitted,
        child_event("c-1", Some("Write parser"), true),
        child_event("c-1", None, false),
        child_event("c-2", Some("Write tests"), true),
        NativeEvent::Terminal {
            outcome: Outcome::Succeeded,
            reason: "done".into(),
        },
    ]);
    let changed = vec!["src/parser.rs".to_owned(), "src/parser_tests.rs".to_owned()];
    let record = family_record(work.path(), &state, &changed).expect("family record");
    let expected = "\
## Subagents of this unit\n\
\n\
The worker started 2 subagent(s) of its own; they wrote in this unit's worktree, so every changed file below may hold their work.\n\
\n\
- c-1: Write parser\n\
- c-2: Write tests\n\
\n\
Files of this unit that changed: src/parser.rs, src/parser_tests.rs.\n\
Incomplete: the provider's stream reported no end for c-2.\n";
    assert_eq!(record, expected);
}

#[test]
fn family_record_without_a_title() {
    let work = TempDir::new().unwrap();
    let state = state_from(vec![
        NativeEvent::Admitted,
        child_event("c-1", None, true),
        child_event("c-1", None, false),
    ]);
    let record = family_record(work.path(), &state, &[]).expect("family record");
    let expected = "\
## Subagents of this unit\n\
\n\
The worker started 1 subagent(s) of its own; they wrote in this unit's worktree, so every changed file below may hold their work.\n\
\n\
- c-1: what it was asked was not reported\n\
\n\
Files of this unit that changed: none.\n";
    assert_eq!(record, expected);
}

#[test]
fn family_record_flags_a_capped_log() {
    let work = TempDir::new().unwrap();
    let state = state_from(vec![
        NativeEvent::Admitted,
        child_event("c-1", Some("Edit helper"), true),
        child_event("c-1", None, false),
    ]);
    let dir = store::invocation_dir(
        work.path(),
        &state.manifest.stage_id,
        &state.manifest.invocation_id,
    );
    fs::create_dir_all(&dir).unwrap();
    let mut content = "x".repeat(512);
    content.push('\n');
    content.push_str(CAPPED_MARKER);
    content.push('\n');
    fs::write(dir.join("provider.log"), content).unwrap();

    let record = family_record(work.path(), &state, &[]).expect("family record");
    let expected = "\
## Subagents of this unit\n\
\n\
The worker started 1 subagent(s) of its own; they wrote in this unit's worktree, so every changed file below may hold their work.\n\
\n\
- c-1: Edit helper\n\
\n\
Files of this unit that changed: none.\n\
Incomplete: the provider log reached its cap; the stream after it was not kept for inspection.\n";
    assert_eq!(record, expected);
}

#[test]
fn family_record_ignores_unreadable_or_uncapped_log() {
    let work = TempDir::new().unwrap();
    let state = state_from(vec![
        NativeEvent::Admitted,
        child_event("c-1", Some("Edit helper"), true),
        child_event("c-1", None, false),
    ]);
    let dir = store::invocation_dir(
        work.path(),
        &state.manifest.stage_id,
        &state.manifest.invocation_id,
    );
    fs::create_dir_all(&dir).unwrap();
    let target = work.path().join("real.log");
    fs::write(&target, format!("{CAPPED_MARKER}\n")).unwrap();
    std::os::unix::fs::symlink(&target, dir.join("provider.log")).unwrap();

    let symlink_record = family_record(work.path(), &state, &[]).expect("family record");
    assert!(!symlink_record.contains("Incomplete:"));

    fs::remove_file(dir.join("provider.log")).unwrap();
    fs::write(
        dir.join("provider.log"),
        format!("{CAPPED_MARKER}\n{{\"method\":\"ok\"}}\n"),
    )
    .unwrap();
    let later_record = family_record(work.path(), &state, &[]).expect("family record");
    assert!(!later_record.contains("Incomplete:"));
}

#[test]
fn a_child_without_an_end_prints_stopped() {
    let announced = state_from(vec![
        NativeEvent::Admitted,
        child_event("c-announced", None, false),
    ]);
    assert_eq!(
        children_line(&announced.children).as_deref(),
        Some("children: c-announced stopped")
    );
    let running = state_from(vec![
        NativeEvent::Admitted,
        child_event("c-running", Some("Check API"), true),
        NativeEvent::Terminal {
            outcome: Outcome::Succeeded,
            reason: "done".into(),
        },
    ]);
    assert_eq!(
        children_line(&running.children).as_deref(),
        Some("children: c-running (Check API) stopped")
    );
}

#[test]
fn a_child_only_announced_is_not_ended() {
    let mut events = vec![child_event("c-1", None, false)];
    let state = state_from(events.clone());
    assert_eq!(state.children, [child("c-1", None, false, false)]);
    events.push(child_event("c-1", None, false));
    assert_eq!(
        state_from(events).children,
        [child("c-1", None, false, true)]
    );
}

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::refusal;
use crate::native_worker::model::Provider;
use crate::relay::emit::RelayContext;
use crate::verify::review::store::{write_round, ReviewRound, RECORD_VERSION};

const STAGE: &str = "s1";

fn context(work_dir: Option<&Path>) -> RelayContext {
    RelayContext {
        session_id: "session-1".to_string(),
        scratch_dir: PathBuf::from("scratch"),
        stage_id: Some(STAGE.to_string()),
        session_type: Some("stage".to_string()),
        worktree_path: None,
        work_dir: work_dir.map(Path::to_path_buf),
    }
}

fn record_round(work: &Path, scope: Option<Vec<String>>, malformed: Option<String>) {
    let round = ReviewRound {
        version: RECORD_VERSION,
        round: 1,
        agent_id: "reviewer-1".to_string(),
        harvested_at: chrono::Utc::now(),
        fingerprint: "sha256:0000".to_string(),
        base: String::new(),
        behaviour: Default::default(),
        files: Default::default(),
        scope,
        malformed,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    };
    write_round(work, STAGE, &round).unwrap();
}

fn refusal_for(work: &Path) -> Option<String> {
    refusal(&context(Some(work)), Provider::Codex).unwrap()
}

#[test]
fn no_round_admits() {
    let work = TempDir::new().unwrap();

    assert_eq!(refusal_for(work.path()), None);
}

#[test]
fn a_full_round_refuses_and_names_the_ladder() {
    let work = TempDir::new().unwrap();
    record_round(work.path(), None, None);

    let text = refusal_for(work.path()).expect("a full round refuses");

    assert!(text.contains("loom-software-engineer"), "{text}");
    assert!(text.contains("'s1'"), "{text}");
}

#[test]
fn a_scoped_round_admits() {
    let work = TempDir::new().unwrap();
    record_round(work.path(), Some(vec!["src/a.rs".into()]), None);

    assert_eq!(refusal_for(work.path()), None);
}

#[test]
fn a_malformed_round_admits() {
    let work = TempDir::new().unwrap();
    record_round(work.path(), None, Some("no block".into()));

    assert_eq!(refusal_for(work.path()), None);
}

#[test]
fn a_context_without_a_work_dir_admits() {
    assert_eq!(refusal(&context(None), Provider::Codex).unwrap(), None);
}

#[test]
fn an_unreadable_round_store_is_an_error() {
    let work = TempDir::new().unwrap();
    record_round(work.path(), None, None);
    let rounds: Vec<_> = fs::read_dir(work.path().join("reviews").join(STAGE))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    assert_eq!(rounds.len(), 1, "{rounds:?}");
    fs::write(&rounds[0], "not json").unwrap();

    let error = refusal(&context(Some(work.path())), Provider::Codex).unwrap_err();

    assert!(format!("{error:#}").contains("'s1'"), "{error:#}");
}

#[test]
fn the_refusal_names_the_provider_of_the_start() {
    let work = TempDir::new().unwrap();
    record_round(work.path(), None, None);

    let text = refusal(&context(Some(work.path())), Provider::Agy)
        .unwrap()
        .expect("a full round refuses");
    assert!(text.contains("so a start on agy would be a fix"), "{text}");
    assert!(text.ends_with("never back to agy"), "{text}");
    assert!(!text.contains("codex"), "{text}");
}

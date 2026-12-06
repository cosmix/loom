//! The slim index beside a persisted view: written with it, served only while
//! it describes the view on disk, and never a reason to parse the view.

use std::fs;
use std::path::PathBuf;

use serial_test::serial;
use tempfile::TempDir;

use super::slim::{slim_graph, slim_path};
use super::tests_store::{layer_of, store_in, view_file_names, A_RS, B_RS, REV_NEW, REV_OLD};
use super::*;
use crate::context::config::RetrievalConfig;
use crate::context::graph_store::GraphStore;
use crate::context::rank::RankQuery;
use crate::context::rank_source::rank_source;

const OVERLAY: Option<(&str, &str)> = Some(("plan", "stage"));

/// A store holding `REV_OLD` with its view persisted, and that view's path.
fn persisted(temp: &TempDir) -> (ResolvedView, PathBuf) {
    let store = store_in(temp.path());
    store
        .publish_base(REV_OLD, &layer_of(REV_OLD, &[A_RS, B_RS]))
        .unwrap();
    let view = store.view(REV_OLD, None).unwrap();
    let path = store.view_path(&view.identity, None);
    (view, path)
}

/// What a prompt hook process gets: a store with nothing held in memory.
fn retrieval_graph(temp: &TempDir) -> ResolvedGraph {
    let store = store_in(temp.path());
    let read = store.graph_read(REV_OLD, None).unwrap();
    store.retrieval_graph(&read).unwrap()
}

/// [`retrieval_graph`] reduced the way the slim index is: a fall back to the
/// view serves its whole graph, which ranks the same.
fn slimmed(temp: &TempDir) -> ResolvedGraph {
    slim_graph(&retrieval_graph(temp))
}

#[test]
fn a_persisted_view_is_compact_json_that_parses_back_equal() {
    let temp = TempDir::new().unwrap();
    let (view, path) = persisted(&temp);

    let text = fs::read_to_string(&path).unwrap();

    assert!(!text.contains('\n'), "the view file is pretty-printed");
    assert!(!text.contains("  "), "the view file is indented");
    assert_eq!(serde_json::from_str::<ResolvedView>(&text).unwrap(), view);
}

#[test]
fn the_slim_index_is_written_with_the_view_and_round_trips() {
    let temp = TempDir::new().unwrap();
    let (view, path) = persisted(&temp);

    assert!(slim_path(&path).is_file(), "no slim index beside the view");
    let served = retrieval_graph(&temp);

    assert_eq!(served, slim_graph(&view.graph));
    assert!(
        fs::metadata(slim_path(&path)).unwrap().len() < fs::metadata(&path).unwrap().len(),
        "the slim index is no smaller than the view"
    );
    assert!(served.files.values().all(|entry| entry.imports.is_empty()));
}

#[test]
fn a_valid_slim_index_is_served_without_reading_the_view() {
    let temp = TempDir::new().unwrap();
    let (view, path) = persisted(&temp);
    fs::write(&path, b"unreadable as a view").unwrap();

    let served = retrieval_graph(&temp);

    assert_eq!(served, slim_graph(&view.graph));
    assert_eq!(fs::read(&path).unwrap(), b"unreadable as a view");
}

#[test]
fn a_missing_slim_index_falls_back_to_the_view_and_is_rewritten() {
    let temp = TempDir::new().unwrap();
    let (view, path) = persisted(&temp);
    fs::remove_file(slim_path(&path)).unwrap();

    assert_eq!(slimmed(&temp), slim_graph(&view.graph));
    assert!(
        slim_path(&path).is_file(),
        "the slim index was not restored"
    );
    fs::write(&path, b"unreadable as a view").unwrap();
    assert_eq!(retrieval_graph(&temp), slim_graph(&view.graph));
}

#[test]
fn a_slim_index_of_another_identity_is_never_served() {
    let temp = TempDir::new().unwrap();
    let (view, path) = persisted(&temp);
    let slim_file = slim_path(&path);
    let mut slim: serde_json::Value =
        serde_json::from_slice(&fs::read(&slim_file).unwrap()).unwrap();
    slim["identity"]["extractor_digest"] = "another extractor".into();
    slim["graph"]["files"] = serde_json::json!({});
    fs::write(&slim_file, serde_json::to_vec(&slim).unwrap()).unwrap();

    assert_eq!(slimmed(&temp), slim_graph(&view.graph));
    let rewritten: serde_json::Value =
        serde_json::from_slice(&fs::read(&slim_file).unwrap()).unwrap();
    assert_eq!(
        rewritten["identity"]["extractor_digest"],
        view.identity.extractor_digest
    );
}

#[test]
fn an_unreadable_view_and_a_mismatched_slim_index_rebuild_both() {
    let temp = TempDir::new().unwrap();
    let (view, path) = persisted(&temp);
    fs::write(&path, b"unreadable as a view").unwrap();
    fs::write(slim_path(&path), b"not json").unwrap();

    assert_eq!(slimmed(&temp), slim_graph(&view.graph));
    assert_eq!(
        serde_json::from_slice::<ResolvedView>(&fs::read(&path).unwrap()).unwrap(),
        view
    );
    assert_eq!(retrieval_graph(&temp), slim_graph(&view.graph));
}

#[test]
fn a_slim_index_without_its_view_file_is_never_served() {
    let temp = TempDir::new().unwrap();
    let (view, path) = persisted(&temp);
    fs::remove_file(&path).unwrap();

    assert_eq!(slimmed(&temp), slim_graph(&view.graph));
    assert!(path.is_file(), "the view was not rebuilt");
}

#[test]
fn removing_and_superseding_views_removes_their_slim_indexes() {
    let temp = TempDir::new().unwrap();
    let (_, path) = persisted(&temp);
    let store = store_in(temp.path());
    assert_eq!(view_file_names(&store).len(), 2);
    assert!(store
        .older_view_files(REV_NEW)
        .iter()
        .all(|file| *file != slim_path(&path)));

    store.remove_views(REV_OLD);

    assert!(view_file_names(&store).is_empty(), "a slim index survived");
}

#[test]
fn an_overlay_slim_index_follows_its_generation_and_is_discarded_with_the_view() {
    let temp = TempDir::new().unwrap();
    let store = store_in(temp.path());
    store
        .publish_base(REV_OLD, &layer_of(REV_OLD, &[A_RS]))
        .unwrap();
    let mut overlay = layer_of(REV_OLD, &[B_RS]);
    overlay.generation = "gen-1".to_string();
    store.save_overlay("plan", "stage", &overlay).unwrap();
    let view = store.view(REV_OLD, OVERLAY).unwrap();
    let path = store.view_path(&view.identity, OVERLAY);
    let read_overlay = |store: &GraphStore| {
        let read = store.graph_read(REV_OLD, OVERLAY).unwrap();
        store.retrieval_graph(&read).unwrap()
    };
    assert_eq!(
        read_overlay(&store_in(temp.path())),
        slim_graph(&view.graph)
    );

    overlay.generation = "gen-2".to_string();
    store.save_overlay("plan", "stage", &overlay).unwrap();
    let second = store_in(temp.path());
    let next = read_overlay(&second);

    let rebuilt = second.view(REV_OLD, OVERLAY).unwrap();
    assert_eq!(rebuilt.identity.overlay_generation, "gen-2");
    assert_eq!(slim_graph(&next), slim_graph(&rebuilt.graph));

    second.discard_overlay_view("plan", "stage");
    assert!(!path.exists() && !slim_path(&path).exists());
}

#[test]
#[serial]
fn source_ranking_over_the_slim_graph_equals_ranking_over_the_view() {
    let temp = TempDir::new().unwrap();
    let (view, _) = persisted(&temp);
    let query = RankQuery {
        text: "inspect `helper`".to_string(),
        ..RankQuery::default()
    };
    let config = RetrievalConfig::default();

    let full = rank_source(&query, &view.graph, &config);
    let slim = rank_source(&query, &slim_graph(&view.graph), &config);

    assert!(
        full.iter().any(|candidate| candidate.via.is_some()),
        "no graph neighbour was expanded: {full:?}"
    );
    assert_eq!(full, slim);
}

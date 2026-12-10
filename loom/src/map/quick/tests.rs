//! The quick read path against real git repositories whose layers were
//! published through the refresh and store API.

use super::*;
use crate::context::graph_store::{FileEntry, GraphLayer};
use crate::context::refresh::{reconcile_source_graph, working_tree, SourceGraphScope};
use crate::context::source_graph::read::SourceRead;
use crate::context::source_graph::GRAPH_SCHEMA_VERSION;
use crate::context::store::CACHE_RELATIVE_DIR;
use crate::git::worktree::capture_main_identity;
use crate::map::views::ViewFilters;
use crate::test_git::{git, TestRepo};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

/// A loom project committing `a.rs` and `gone.rs`, with no graph persisted.
fn project() -> TempDir {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    TestRepo::builder()
        .identity("t", "t@t.com")
        .seed("a.rs", "pub fn alpha() -> u32 {\n    1\n}\n", "seed")
        .init_in(root);
    fs::write(root.join("gone.rs"), "pub fn gone_fn() {}\n").unwrap();
    git(root, &["add", "gone.rs"]);
    git(root, &["commit", "-q", "-m", "gone"]);
    fs::create_dir_all(root.join(".loom/work")).unwrap();
    fs::write(root.join(".loom/work/config.toml"), "").unwrap();
    capture_main_identity(root, &root.join(".loom/work")).unwrap();
    temp
}

fn graph_store(root: &Path) -> GraphStore {
    GraphStore::new(&root.join(CACHE_RELATIVE_DIR), &root.join(".loom/work"))
}

/// [`project`] with a base layer published for `HEAD`.
fn project_with_base() -> TempDir {
    let temp = project();
    let root = temp.path();
    let store = ContextStore::with_root(root.join(CACHE_RELATIVE_DIR));
    let revision = git(root, &["rev-parse", "HEAD"]);
    let scope = SourceGraphScope::Base { revision };
    reconcile_source_graph(&store, &graph_store(root), root, scope).unwrap();
    temp
}

fn names(quick: &QuickGraph, name: &str) -> Vec<String> {
    definitions_in(quick, name, 10)
        .into_iter()
        .map(|definition| format!("{}:{}", definition.path, definition.line))
        .collect()
}

fn entry(path: &str, source: &str) -> FileEntry {
    SourceRead::read(source.as_bytes())
        .unwrap()
        .entry(&registry(), Path::new(path))
}

#[test]
fn stage_scope_reads_the_stage_overlay() {
    let temp = project_with_base();
    let root = temp.path();
    let tree = working_tree(root).unwrap();
    // `b.rs` exists only in the overlay: it can come from nowhere else.
    let overlay = GraphLayer {
        revision: tree.head.clone(),
        generation: tree.generation.clone(),
        files: [("b.rs".to_string(), entry("b.rs", "pub fn beta() {}\n"))].into(),
        schema_version: GRAPH_SCHEMA_VERSION,
        ..Default::default()
    };
    graph_store(root)
        .save_overlay("plan", "stage", &overlay)
        .unwrap();
    let stage = OverlayScope::Stage {
        plan: "plan".into(),
        stage: "stage".into(),
    };

    let staged = load_scoped(root, &stage).expect("a persisted graph");
    let local = load_scoped(root, &OverlayScope::Local).expect("a persisted graph");

    assert_eq!(names(&staged, "beta"), ["b.rs:1"]);
    assert_eq!(
        names(&staged, "alpha"),
        ["a.rs:1"],
        "the base stays under it"
    );
    assert!(
        names(&local, "beta").is_empty(),
        "a checkout never reads a stage overlay"
    );
}

#[test]
fn a_deleted_files_symbols_disappear_and_an_edit_appears() {
    let temp = project_with_base();
    let root = temp.path();
    fs::remove_file(root.join("gone.rs")).unwrap();
    fs::write(
        root.join("a.rs"),
        "pub fn alpha() {}\n\npub fn added() {}\n",
    )
    .unwrap();

    let quick = load_scoped(root, &OverlayScope::Local).expect("a persisted graph");

    assert!(names(&quick, "gone_fn").is_empty());
    assert_eq!(names(&quick, "added"), ["a.rs:3"]);
    assert_eq!(quick.unpatched, 0);
}

#[test]
fn more_changed_files_than_the_cap_are_left_out_with_a_note() {
    let temp = project_with_base();
    let root = temp.path();
    fs::create_dir_all(root.join("gen")).unwrap();
    for index in 0..=PATCH_CAP {
        let body = format!("pub fn generated_{index}() {{}}\n");
        fs::write(root.join(format!("gen/f{index}.rs")), body).unwrap();
    }

    let quick = load_scoped(root, &OverlayScope::Local).expect("a persisted graph");
    let options = ViewOptions {
        depth: 3,
        kinds: Vec::new(),
        limit: 50,
        min_confidence: 0.0,
        provenances: Vec::new(),
        filters: ViewFilters::new(None, None),
    };
    let text = render(&quick, None, Some("alpha"), &options);

    let note = format!(
        "note: {} files changed since the graph was built; results may miss them",
        PATCH_CAP + 1
    );
    assert_eq!(text.lines().last(), Some(note.as_str()), "{text}");
    assert!(
        text.contains("a.rs:1"),
        "the persisted graph still answers: {text}"
    );
    assert!(names(&quick, "generated_0").is_empty());
}

#[test]
fn exact_definitions_are_withheld_when_changed_files_were_left_unpatched() {
    let temp = project_with_base();
    let root = temp.path();
    let patched = load_scoped(root, &OverlayScope::Local).expect("a persisted graph");
    assert_eq!(
        definitions_of(&patched, "alpha", 10).map(|found| found.len()),
        Some(1)
    );

    fs::create_dir_all(root.join("gen")).unwrap();
    for index in 0..=PATCH_CAP {
        let body = format!("pub fn generated_{index}() {{}}\n");
        fs::write(root.join(format!("gen/f{index}.rs")), body).unwrap();
    }
    let unpatched = load_scoped(root, &OverlayScope::Local).expect("a persisted graph");

    assert_eq!(unpatched.unpatched, PATCH_CAP + 1);
    assert_eq!(definitions_of(&unpatched, "alpha", 10), None);
}

#[test]
fn no_persisted_graph_is_none_and_writes_nothing() {
    let temp = project();
    let root = temp.path();

    assert!(load_scoped(root, &OverlayScope::Local).is_none());
    assert!(definitions(root, "alpha", 10).is_none());
    assert!(
        !root.join(CACHE_RELATIVE_DIR).exists(),
        "the quick path never creates the cache"
    );
}

/// Every path under `dir` with its file bytes (empty for a directory).
fn tree_of(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            let bytes = if path.is_dir() {
                pending.push(path.clone());
                Vec::new()
            } else {
                fs::read(&path).unwrap_or_default()
            };
            found.insert(path.strip_prefix(dir).unwrap().to_path_buf(), bytes);
        }
    }
    found
}

fn options() -> ViewOptions {
    ViewOptions {
        depth: 3,
        kinds: Vec::new(),
        limit: 50,
        min_confidence: 0.0,
        provenances: Vec::new(),
        filters: ViewFilters::new(None, None),
    }
}

#[test]
fn a_read_that_patches_writes_nothing_under_loom() {
    let temp = project_with_base();
    let root = temp.path();
    // A new file and a dirty edit: the read runs `git status` through pinned
    // git, whose private directory went under `.loom/work/pinned-git`, then
    // re-extracts both files.
    fs::write(root.join("c.rs"), "pub fn gamma() {}\n").unwrap();
    fs::write(root.join("a.rs"), "pub fn alpha() {}\npub fn beta() {}\n").unwrap();
    // Building the base left the parent of pinned git's private directories
    // behind; a private directory itself is removed when its command ends, so
    // only a parent created again shows a write.
    fs::remove_dir_all(root.join(".loom/work/pinned-git")).unwrap();
    let before = tree_of(&root.join(".loom"));

    let quick = load_scoped(root, &OverlayScope::Local).expect("a persisted graph");

    assert_eq!(names(&quick, "gamma"), ["c.rs:1"]);
    assert_eq!(names(&quick, "beta"), ["a.rs:2"]);
    assert_eq!(
        tree_of(&root.join(".loom")),
        before,
        "the quick path wrote under .loom"
    );
}

#[test]
fn a_subdirectory_reads_the_checkout_it_is_in() {
    let temp = project_with_base();
    let root = temp.path();
    fs::create_dir_all(root.join("nested/deeper")).unwrap();

    let quick =
        load_scoped(&root.join("nested/deeper"), &OverlayScope::Local).expect("a persisted graph");

    assert_eq!(names(&quick, "alpha"), ["a.rs:1"]);
    // The root is found by walking up from a canonicalized `nested/deeper`;
    // macOS's temp dir sits under the `/var` -> `/private/var` symlink.
    assert_eq!(quick.root, root.canonicalize().unwrap());
}

#[test]
fn a_changed_gitattributes_drops_a_clean_file_it_marks_generated() {
    let temp = project_with_base();
    let root = temp.path();
    fs::write(root.join(".gitattributes"), "a.rs linguist-generated\n").unwrap();

    let quick = load_scoped(root, &OverlayScope::Local).expect("a persisted graph");

    assert!(
        names(&quick, "alpha").is_empty(),
        "a.rs is generated now and leaves every layer the full path builds"
    );
    assert_eq!(names(&quick, "gone_fn"), ["gone.rs:1"]);
}

#[test]
fn quick_and_full_output_share_headings_views_and_coverage() {
    use crate::context::freshness::GraphState;
    use crate::context::ResolutionStats;
    use crate::map::views::snapshot::SnapshotIdentity;
    use crate::map::views::{human_text, human_views, ViewContext, ViewQuery};

    let temp = project_with_base();
    let root = temp.path();
    let quick = load_scoped(root, &OverlayScope::Local).expect("a persisted graph");
    let quick_text = render(&quick, Some("a.rs"), Some("alpha"), &options());

    let snapshot = SnapshotIdentity {
        state: GraphState::Current,
        base_revision: String::new(),
        overlay: None,
        generation: String::new(),
        built_at: None,
        persisted: true,
        schema_version: GRAPH_SCHEMA_VERSION,
        resolver_version: 0,
        view: Default::default(),
        extractors: BTreeMap::new(),
    };
    let ctx = ViewContext {
        graph: &quick.graph,
        project_root: root,
        stats: &ResolutionStats::default(),
        snapshot: &snapshot,
    };
    let query = ViewQuery {
        outline: Some("a.rs".to_string()),
        find_all: Some("alpha".to_string()),
        impact: None,
        callers: None,
        callees: None,
        references: None,
        window: None,
        options: options(),
    };
    let full_text = human_text(&ctx, human_views(&ctx, &query));
    let full: Vec<&str> = full_text
        .lines()
        .filter(|line| !line.starts_with("resolution: "))
        .collect();

    assert_eq!(quick_text.lines().collect::<Vec<_>>(), full);
    assert!(quick_text.contains("== outline =="), "{quick_text}");
}

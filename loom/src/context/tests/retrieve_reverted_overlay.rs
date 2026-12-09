//! A file that was dirty when the overlay was built at HEAD, and was reverted
//! since, is absent from the working tree's dirty set while its overlay entry
//! still holds the edited content. Its items must carry the stale caveat.

use crate::context::graph_store::GraphStore;
use crate::context::local_overlay::local_overlay_key;
use crate::context::refresh::{reconcile_source_graph, SourceGraphScope};
use crate::context::retrieve::{retrieve_for_stage, StageQuery};
use crate::context::schema::{ContextItem, ContextPack, ItemKind};
use crate::context::store::ContextStore;
use crate::fs::work_dir::WorkDir;
use crate::test_git::{git, TestRepo};
use std::path::Path;
use tempfile::TempDir;

const ALPHA_RS: &str = "pub fn gorblax_alpha_widget() -> u32 {\n    7\n}\n";
const BETA_PY: &str = "def quuxle_beta_report():\n    return 'beta'\n";
const BETA_PY_EDITED: &str =
    "def quuxle_beta_report():\n    return 'beta'\n\n\ndef quuxle_beta_extra():\n    return 1\n";

fn committed_repository() -> TempDir {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    std::fs::create_dir_all(root.join(".loom/work")).unwrap();
    TestRepo::builder()
        .identity("t", "t@t.com")
        .no_seed()
        .init_in(root);
    crate::git::worktree::capture_main_identity(root, &root.join(".loom/work")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("tools")).unwrap();
    std::fs::write(root.join("src/alpha.rs"), ALPHA_RS).unwrap();
    std::fs::write(root.join("tools/beta.py"), BETA_PY).unwrap();
    git(root, &["add", "src", "tools"]);
    git(root, &["commit", "-q", "-m", "seed"]);
    temp
}

fn build_layers(root: &Path) {
    let work_dir = WorkDir::new(root).unwrap();
    let store = ContextStore::open(&work_dir).unwrap();
    let graph_store = GraphStore::new(store.root(), work_dir.root());
    let revision = git(root, &["rev-parse", "HEAD"]);
    let base = SourceGraphScope::Base { revision };
    reconcile_source_graph(&store, &graph_store, root, base).unwrap();
    let (plan, stage) = local_overlay_key(root);
    let overlay = SourceGraphScope::Overlay { plan, stage };
    reconcile_source_graph(&store, &graph_store, root, overlay).unwrap();
}

fn source_item<'a>(pack: &'a ContextPack, path: &str) -> &'a ContextItem {
    pack.items
        .iter()
        .find(|item| item.kind == ItemKind::SourceNode && item.pointer.path == Path::new(path))
        .unwrap_or_else(|| panic!("expected a source item from {path}"))
}

fn is_stale(item: &ContextItem) -> bool {
    item.caveat
        .as_deref()
        .is_some_and(|caveat| caveat.contains("snapshot stale"))
}

#[test]
fn a_file_reverted_since_the_overlay_was_built_carries_the_stale_caveat() {
    let temp = committed_repository();
    let root = temp.path();
    std::fs::write(root.join("tools/beta.py"), BETA_PY_EDITED).unwrap();
    build_layers(root);
    std::fs::write(root.join("tools/beta.py"), BETA_PY).unwrap();
    std::fs::write(
        root.join("src/alpha.rs"),
        format!("{ALPHA_RS}\n// edited after the build\n"),
    )
    .unwrap();

    let query = StageQuery::new(
        root,
        "Where are gorblax_alpha_widget and quuxle_beta_report defined?",
    );
    let pack = retrieve_for_stage(&query, 2000).unwrap();

    assert!(
        is_stale(source_item(&pack, "tools/beta.py")),
        "the overlay entry of the reverted file holds the edited content"
    );
    assert!(is_stale(source_item(&pack, "src/alpha.rs")));
}

#[test]
fn a_file_still_dirty_with_the_content_the_overlay_saw_stays_current() {
    let temp = committed_repository();
    let root = temp.path();
    std::fs::write(root.join("tools/beta.py"), BETA_PY_EDITED).unwrap();
    build_layers(root);
    std::fs::write(
        root.join("src/alpha.rs"),
        format!("{ALPHA_RS}\n// edited after the build\n"),
    )
    .unwrap();

    let query = StageQuery::new(
        root,
        "Where are gorblax_alpha_widget and quuxle_beta_report defined?",
    );
    let pack = retrieve_for_stage(&query, 2000).unwrap();

    assert_eq!(source_item(&pack, "tools/beta.py").caveat, None);
    assert!(is_stale(source_item(&pack, "src/alpha.rs")));
}

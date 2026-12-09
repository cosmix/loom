//! Contract for the per-file snapshot caveat: when the source layer was built
//! at HEAD and only some indexed files changed in the working tree since, only
//! items from those files carry the "snapshot stale" caveat and its score
//! demotion. An item from an unchanged file reads as current.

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

/// A committed two-language repository whose base layer and local overlay
/// were both built at HEAD, as `loom map` builds them.
fn repository_with_layers_at_head() -> TempDir {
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
    build_layers(root);
    temp
}

fn build_layers(root: &Path) {
    let work_dir = WorkDir::new(root).unwrap();
    let store = ContextStore::open(&work_dir).unwrap();
    let graph_store = GraphStore::new(store.root(), work_dir.root());
    let revision = git(root, &["rev-parse", "HEAD"]);
    reconcile_source_graph(
        &store,
        &graph_store,
        root,
        SourceGraphScope::Base { revision },
    )
    .unwrap();
    let (plan, stage) = local_overlay_key(root);
    reconcile_source_graph(
        &store,
        &graph_store,
        root,
        SourceGraphScope::Overlay { plan, stage },
    )
    .unwrap();
}

fn source_item<'a>(pack: &'a ContextPack, path: &str) -> &'a ContextItem {
    pack.items
        .iter()
        .find(|item| item.kind == ItemKind::SourceNode && item.pointer.path == Path::new(path))
        .unwrap_or_else(|| {
            let ids: Vec<&str> = pack.items.iter().map(|item| item.id.as_str()).collect();
            panic!("expected a source item from {path}, got {ids:?}")
        })
}

#[test]
fn only_items_from_files_changed_since_the_build_carry_the_stale_caveat() {
    let temp = repository_with_layers_at_head();
    let root = temp.path();
    std::fs::write(
        root.join("tools/beta.py"),
        format!("{BETA_PY}\n\n# edited after the graph was built\n"),
    )
    .unwrap();

    let query = StageQuery::new(
        root,
        "Where are gorblax_alpha_widget and quuxle_beta_report defined?",
    );
    let pack = retrieve_for_stage(&query, 2000).unwrap();

    let unchanged = source_item(&pack, "src/alpha.rs");
    let changed = source_item(&pack, "tools/beta.py");
    assert_eq!(
        unchanged.caveat, None,
        "an item from a file unchanged since the build must carry no caveat: {unchanged:#?}"
    );
    assert!(
        changed
            .caveat
            .as_deref()
            .is_some_and(|caveat| caveat.contains("snapshot stale")),
        "an item from the edited file must carry the snapshot-stale caveat: {changed:#?}"
    );
}

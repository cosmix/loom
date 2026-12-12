//! Contract `reachable-gap-keeps-its-plan-index`: a failing `reachable` entry's
//! gap is labelled with the entry's position in the plan's `reachable` list,
//! never its rank among the failing entries, so a dispute naming the label
//! patches the entry that failed.

use std::path::{Path, PathBuf};

use super::gap_labels::goal_gap_ids;
use super::reachable::verify_reachable;
use crate::context::extract::{extract_file, registry};
use crate::context::graph_store::{FileEntry, ResolvedGraph};
use crate::context::resolve::resolve_graph;
use crate::context::worktree_graph::WorktreeGraph;
use crate::plan::schema::ReachableCheck;

/// `main` calls `run`; nothing calls `orphan`.
const MAIN_RS: &str = "fn main() {\n    run();\n}\n\nfn run() {}\n\nfn orphan() {}\n";

/// The same shape in Python.
const MAIN_PY: &str =
    "def main():\n    run()\n\n\ndef run():\n    pass\n\n\ndef orphan():\n    pass\n";

/// A worktree graph built in memory from `files`.
fn graph(files: &[(&str, &str)]) -> WorktreeGraph {
    let extractors = registry();
    let mut graph = ResolvedGraph::default();
    for (path, source) in files {
        let extraction = extract_file(&extractors, Path::new(path), source.as_bytes());
        let entry = FileEntry::from_extraction(source.as_bytes(), extraction);
        graph.files.insert((*path).to_string(), entry);
    }
    resolve_graph(&mut graph);
    WorktreeGraph {
        graph,
        degraded: None,
        changed: files.iter().map(|(path, _)| PathBuf::from(path)).collect(),
    }
}

fn check(symbol: &str) -> ReachableCheck {
    ReachableCheck {
        symbol: symbol.to_string(),
        from: "main".to_string(),
        min_confidence: None,
        description: format!("{symbol} is reached from main"),
    }
}

#[test]
fn reachable_gap_keeps_its_plan_index() {
    let checks = [check("run"), check("orphan"), check("run")];
    let graphs = [
        ("rust", graph(&[("src/main.rs", MAIN_RS)])),
        ("python", graph(&[("app/main.py", MAIN_PY)])),
    ];
    for (language, graph) in graphs {
        let gaps = verify_reachable(&checks, &graph);
        assert_eq!(gaps.len(), 1, "{language}: expected one gap, got {gaps:?}");
        let description = &gaps[0].description;
        assert!(
            description.starts_with("[reachable 1] "),
            "{language}: the failing entry is entry 1 of the list: {description}"
        );
        let message = format!("Goal-backward verification failed for stage 's1': {description}");
        assert_eq!(
            goal_gap_ids(&message),
            vec!["reachable-1".to_string()],
            "{language}: {message}"
        );
    }
}

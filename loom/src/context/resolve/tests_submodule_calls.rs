//! Calls through imported Rust modules and their nested modules.

use super::fixtures::*;
use super::tests_rules::{assert_bound, first_edge};
use super::{resolve_graph_recording, EdgeRef};
use crate::context::graph_store::FileEntry;
use crate::context::source_graph::{
    EdgeProvenance, SourceEdge, SourceNodeKind as K, UNRESOLVED_TARGET,
};

const APP: &str = "src/app.rs";
const RUN: Symbols<'static> = &[(K::Function, &["run"])];

fn files(call: &str, import: &str, name: &str, extra: Vec<FileEntry>) -> Vec<FileEntry> {
    let mut files = vec![
        source_file("src/lib.rs", &[], vec![]),
        super::tests_rules::caller(
            APP,
            RUN,
            call,
            None,
            vec![binding(import, Some(name), None)],
        ),
    ];
    files.extend(extra);
    files
}

fn gap(edge: &SourceEdge) {
    assert_eq!(edge.to, UNRESOLVED_TARGET, "edge: {edge:#?}");
}

#[test]
fn imported_module_reaches_submodule_and_records_lookups() {
    let entries = files(
        "plan::serve::execute",
        "crate::commands::plan",
        "plan",
        vec![
            source_file("src/commands/plan.rs", &[], vec![]),
            source_file("src/commands/plan/serve.rs", &["execute"], vec![]),
            source_file("src/other.rs", &["execute"], vec![]),
        ],
    );
    let mut graph = graph_of_files(entries);
    let (_, keys) = resolve_graph_recording(&mut graph);
    assert_bound(
        &graph.files[APP].edges[0],
        &func_id("src/commands/plan/serve.rs", "execute"),
        EdgeProvenance::Import,
    );
    let recorded = &keys[&EdgeRef {
        path: APP.into(),
        index: 0,
    }];
    assert!(recorded.contains("pathset:rust"));
    assert!(recorded.contains("name:rust:execute"));
}

#[test]
fn unrelated_function_is_not_selected() {
    let edge = first_edge(
        files(
            "plan::serve::execute",
            "crate::commands::plan",
            "plan",
            vec![
                source_file("src/commands/plan.rs", &[], vec![]),
                source_file("src/other.rs", &["execute"], vec![]),
            ],
        ),
        APP,
    );
    gap(&edge);
}

#[test]
fn external_import_still_refuses() {
    let edge = first_edge(
        files(
            "io::sink::x",
            "std::io",
            "io",
            vec![source_file("src/other.rs", &["x"], vec![])],
        ),
        APP,
    );
    gap(&edge);
    assert!(edge.candidates.is_empty());
}

#[test]
fn imported_module_reaches_two_nested_modules() {
    let edge = first_edge(
        files(
            "a::b::c::f",
            "crate::a",
            "a",
            vec![
                source_file("src/a.rs", &[], vec![]),
                source_file("src/a/b/c.rs", &["f"], vec![]),
            ],
        ),
        APP,
    );
    assert_bound(&edge, &func_id("src/a/b/c.rs", "f"), EdgeProvenance::Import);
}

#[test]
fn reexported_type_does_not_turn_parent_module_into_submodule() {
    let plan = dialect_file(
        "src/commands/plan.rs",
        &[(K::Function, &["Other", "new"])],
        vec![],
        vec![binding("crate::foo::Foo", Some("Foo"), None)],
    );
    let edge = first_edge(
        files(
            "plan::Foo::new",
            "crate::commands::plan",
            "plan",
            vec![
                plan,
                dialect_file("src/foo.rs", &[(K::Type, &["Foo"])], vec![], vec![]),
            ],
        ),
        APP,
    );
    gap(&edge);
}

#[test]
fn definition_in_imported_module_takes_precedence() {
    let edge = first_edge(
        files(
            "plan::serve::execute",
            "crate::plan",
            "plan",
            vec![
                nested_file("src/plan.rs", &[&["serve", "execute"]], vec![]),
                source_file("src/plan/serve.rs", &["execute"], vec![]),
            ],
        ),
        APP,
    );
    assert_bound(
        &edge,
        &nested_id("src/plan.rs", K::Function, &["serve", "execute"]),
        EdgeProvenance::Import,
    );
}

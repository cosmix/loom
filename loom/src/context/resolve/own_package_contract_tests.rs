//! Contract of stage `reachable-origins`: a Rust path that starts with the package's own name
//! resolves to that package's files, and a path into an external crate never does.

use std::path::Path;

use super::resolve_graph;
use crate::context::extract::{extract_file, registry};
use crate::context::graph_store::{FileEntry, ResolvedGraph};
use crate::context::source_graph::{SourceEdge, SourceEdgeKind, UNRESOLVED_TARGET};

const MANIFEST: &str = r#"[package]
name = "my-pkg"
version = "0.1.0"
edition = "2021"

[dependencies]
serde = "1"
"#;

const LIB_RS: &str = "pub mod add;\npub mod cli;\n";

const MAIN_RS: &str = "use my_pkg::cli::run;
use serde::add;

fn main() {
    run();
    add();
}
";

const FILES: [(&str, &str); 5] = [
    ("Cargo.toml", MANIFEST),
    ("src/lib.rs", LIB_RS),
    ("src/main.rs", MAIN_RS),
    ("src/cli.rs", "pub fn run() {}\n"),
    ("src/add.rs", "pub fn add() {}\n"),
];

/// The graph of `FILES`, extracted and resolved as a real tree is.
fn package_graph() -> ResolvedGraph {
    let extractors = registry();
    let mut graph = ResolvedGraph::default();
    for (path, source) in FILES {
        let extraction = extract_file(&extractors, Path::new(path), source.as_bytes());
        let entry = FileEntry::from_extraction(source.as_bytes(), extraction);
        graph.files.insert(path.to_string(), entry);
    }
    resolve_graph(&mut graph);
    graph
}

/// The one call `main` makes to `symbol`.
fn call_to<'a>(graph: &'a ResolvedGraph, symbol: &str) -> &'a SourceEdge {
    let edges = &graph.files["src/main.rs"].edges;
    let mut calls = edges
        .iter()
        .filter(|edge| edge.kind == SourceEdgeKind::Calls && edge.symbol == symbol);
    let call = calls
        .next()
        .unwrap_or_else(|| panic!("no call to {symbol} in {edges:#?}"));
    assert!(calls.next().is_none(), "two calls to {symbol}: {edges:#?}");
    call
}

#[test]
fn own_package_path_resolves() {
    let graph = package_graph();

    // Namesakes may stay listed as candidates: the edge itself must not be bound.
    let external = call_to(&graph, "add");
    assert_eq!(
        external.to, UNRESOLVED_TARGET,
        "serde::add names an external crate, yet it is bound to a local file: {external:#?}"
    );
    let into_add: Vec<&SourceEdge> = graph.files["src/main.rs"]
        .edges
        .iter()
        .filter(|edge| edge.to.starts_with("src/add.rs"))
        .collect();
    assert!(
        into_add.is_empty(),
        "src/main.rs reaches src/add.rs through serde::add: {into_add:#?}"
    );

    let own = call_to(&graph, "run");
    assert_eq!(
        own.to, "src/cli.rs#function:run",
        "my_pkg::cli::run names this package's own library: {own:#?}"
    );
}

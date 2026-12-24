//! Tests for the plan-time origin check over graphs built in memory from a
//! small Rust crate, plus one run against a git repository on disk.

use std::path::{Path, PathBuf};

use super::{bounded_entries, judge, origin_findings, OriginFindings};
use crate::context::extract::{extract_file, registry};
use crate::context::graph_store::{FileEntry, ResolvedGraph};
use crate::context::resolve::resolve_graph;
use crate::context::worktree_graph::WorktreeGraph;
use crate::plan::parser::parse_metadata;
use crate::plan::schema::LoomMetadata;
use crate::test_git::TestRepo;
use tempfile::TempDir;

const MAIN_RS: &str = "mod helpers;

use helpers::helper;

fn main() {
    helper();
}
";

const HELPERS_RS: &str = "pub fn helper() {}\n";

const DEAD_END: &[(&str, &str)] = &[("src/main.rs", MAIN_RS), ("src/helpers.rs", HELPERS_RS)];

/// A plan of one `feature` stage owning `files`, after a `base` stage owning
/// `base_files`, with one entry wiring `symbol` into `from`.
fn plan(base_files: &str, files: &str, symbol: &str, from: &str) -> LoomMetadata {
    plan_with_confidence(base_files, files, symbol, from, 0.0)
}

fn plan_with_confidence(
    base_files: &str,
    files: &str,
    symbol: &str,
    from: &str,
    min_confidence: f32,
) -> LoomMetadata {
    let yaml = format!(
        "loom:
  version: 2
  stages:
    - id: base
      name: Base
      working_dir: \".\"
      files: {base_files}
    - id: feature
      name: Feature
      working_dir: \".\"
      dependencies: [base]
      files: {files}
      reachable:
        - symbol: \"{symbol}\"
          from: \"{from}\"
          min_confidence: {min_confidence}
          description: wired
"
    );
    parse_metadata(&yaml).expect("plan parses")
}

fn graph_of(files: &[(&str, &str)]) -> WorktreeGraph {
    let extractors = registry();
    let mut graph = ResolvedGraph::default();
    for (path, source) in files {
        let extraction = extract_file(&extractors, Path::new(path), source.as_bytes());
        let entry = FileEntry::from_extraction(source.as_bytes(), extraction);
        graph.files.insert(path.to_string(), entry);
    }
    resolve_graph(&mut graph);
    WorktreeGraph {
        graph,
        degraded: None,
        changed: files.iter().map(|&(path, _)| PathBuf::from(path)).collect(),
    }
}

/// The warnings for `metadata` over `files`, all of which exist on disk.
fn warnings(metadata: &LoomMetadata, files: &[(&str, &str)]) -> Vec<String> {
    let root = TempDir::new().unwrap();
    for (path, source) in files {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    let mut findings = OriginFindings::default();
    judge(
        &bounded_entries(metadata),
        &graph_of(files),
        root.path(),
        &mut findings,
    );
    findings.warnings
}

const BASE: &str = "[\"docs/**\"]";
const FEATURE: &str = "[\"src/feature/**\"]";

#[test]
fn a_dead_end_origin_warns_once() {
    let found = warnings(&plan(BASE, FEATURE, "feature", "main"), DEAD_END);
    assert_eq!(found.len(), 1, "{found:?}");
    for part in [
        "'feature'",
        "[reachable 0]",
        "from main",
        "loom map --impact",
    ] {
        assert!(found[0].contains(part), "{part}: {}", found[0]);
    }
}

#[test]
fn an_origin_a_dependency_may_write_is_silent() {
    for base in ["[\"src/helpers.rs\"]", "[\"src\"]", "[\"src/**\"]"] {
        let found = warnings(&plan(base, FEATURE, "feature", "main"), DEAD_END);
        assert!(found.is_empty(), "{base}: {found:?}");
    }
}

#[test]
fn an_origin_that_does_not_exist_is_silent() {
    let found = warnings(&plan(BASE, FEATURE, "feature", "serve"), DEAD_END);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn an_unresolved_call_naming_the_symbol_is_silent() {
    let files = [
        ("src/main.rs", MAIN_RS),
        ("src/helpers.rs", "pub fn helper() {\n    feature();\n}\n"),
    ];
    let found = warnings(&plan(BASE, FEATURE, "feature", "main"), &files);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn an_ambiguous_call_into_the_write_set_is_silent() {
    let files = [
        ("src/main.rs", "fn main() {\n    shared();\n}\n"),
        ("src/other.rs", "pub fn shared() {}\n"),
        ("src/feature/mod.rs", "pub fn shared() {}\n"),
    ];
    let metadata = plan_with_confidence(BASE, FEATURE, "feature", "main", 0.95);
    let found = warnings(&metadata, &files);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_path_that_already_exists_is_silent() {
    let found = warnings(&plan(BASE, FEATURE, "helper", "main"), DEAD_END);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_dependency_without_files_is_silent() {
    let found = warnings(&plan("[]", FEATURE, "feature", "main"), DEAD_END);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_new_file_named_like_the_origin_file_is_silent() {
    let files = "[\"src/feature/**\", \"src/bin/x/main.rs\"]";
    let found = warnings(&plan(BASE, files, "feature", "main"), DEAD_END);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_new_program_file_may_bring_its_own_main() {
    for entry in ["src/bin/report.rs", "src/bin/x/**", "cmd/server"] {
        let files = format!("[\"src/feature/**\", \"{entry}\"]");
        let found = warnings(&plan(BASE, &files, "feature", "main"), DEAD_END);
        assert!(found.is_empty(), "{entry}: {found:?}");
    }
}

const RUNNER: &str = "pub trait Handler {
    fn handle(&self);
}

pub fn run_all(handler: &dyn Handler) {
    handler.handle();
}
";

#[test]
fn a_call_to_a_method_an_interface_declares_is_silent() {
    let files = [("src/runner.rs", RUNNER)];
    let metadata = plan(BASE, FEATURE, "render_invoice_total", "run_all");
    let found = warnings(&metadata, &files);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_method_call_no_interface_declares_still_warns() {
    let files = [(
        "src/runner.rs",
        "pub trait Other {\n    fn other(&self);\n}\n\npub fn run_all(items: Vec<u8>) {\n    items.len();\n}\n",
    )];
    let metadata = plan(BASE, FEATURE, "render_invoice_total", "run_all");
    let found = warnings(&metadata, &files);
    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn a_repository_on_disk_is_checked_and_one_without_a_commit_is_noted() {
    let metadata = plan(BASE, FEATURE, "feature", "main");
    let root = TempDir::new().unwrap();
    crate::test_git::git(root.path(), &["init", "-q"]);
    let unborn = origin_findings(root.path(), &metadata);
    assert!(unborn.warnings.is_empty(), "{unborn:?}");
    assert_eq!(unborn.notes.len(), 1, "{unborn:?}");

    let root = TempDir::new().unwrap();
    TestRepo::builder()
        .identity("t", "t@t.com")
        .seed("main.rs", "fn main() {}\n", "seed")
        .init_in(root.path());
    let committed = origin_findings(root.path(), &metadata);
    assert_eq!(committed.warnings.len(), 1, "{committed:?}");
}

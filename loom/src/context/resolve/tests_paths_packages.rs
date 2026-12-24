//! Path conventions that need more than the module path as written: a Rust
//! path naming a crate by Cargo package name, a Rust path
//! read from the citing file's own crate in a workspace, and a Java glob
//! import recorded as the bare package.

use std::collections::BTreeSet;
use std::path::Path;

use super::fixtures::*;
use super::paths::{import_candidates, PathIndex};
use super::resolve_graph;
use crate::context::extract::{extract_file, lexical, registry};
use crate::context::graph_store::{FileEntry, ResolvedGraph};
use crate::context::source_graph::{SourceEdgeKind, UNRESOLVED_TARGET};

fn index_of(paths: &[&str]) -> PathIndex {
    let files = paths
        .iter()
        .map(|path| (*path, source_file(path, &[], vec![])))
        .collect();
    PathIndex::build(&graph_of(files))
}

/// [`index_of`] over `paths` plus one manifest per `(path, text)`.
fn index_with(paths: &[&str], manifests: &[(&str, &str)]) -> PathIndex {
    let sources = paths
        .iter()
        .map(|path| (*path, source_file(path, &[], vec![])));
    let manifests = manifests.iter().map(|(path, text)| {
        let mut entry = source_file(path, &[], vec![]);
        entry.imports = lexical::extract(Path::new(path), text.as_bytes()).imports;
        (*path, entry)
    });
    PathIndex::build(&graph_of(sources.chain(manifests).collect()))
}

fn resolve(index: &PathIndex, spec: &str, from: &str) -> Vec<String> {
    import_candidates(spec, from, index, &mut BTreeSet::new())
}

#[test]
fn package_names_without_manifest_evidence_remain_unresolved() {
    let index = index_of(&["src/lib.rs", "tests/add_test.rs"]);

    assert!(resolve(&index, "demo::add", "tests/add_test.rs").is_empty());
    assert!(resolve(&index, "serde::add", "tests/add_test.rs").is_empty());
}

#[test]
fn bench_package_prefix_cannot_be_verified() {
    let index = index_of(&["src/lib.rs", "src/util.rs", "benches/b.rs"]);

    assert!(resolve(&index, "demo::util::helper", "benches/b.rs").is_empty());
    assert!(resolve(&index, "serde::util::helper", "benches/b.rs").is_empty());
}

#[test]
fn package_name_path_inside_a_crate_root_stays_external() {
    let index = index_of(&["src/lib.rs", "src/main.rs", "src/x/y.rs"]);

    assert!(resolve(&index, "demo::add", "src/main.rs").is_empty());
    assert!(resolve(&index, "serde::de::*", "src/x/y.rs").is_empty());
}

#[test]
fn package_directory_does_not_prove_the_package_name() {
    let index = index_of(&["pkg/src/lib.rs", "other/tests/x.rs", "pkg/tests/y.rs"]);

    assert!(resolve(&index, "demo::add", "other/tests/x.rs").is_empty());
    assert!(resolve(&index, "demo::add", "pkg/tests/y.rs").is_empty());
}

#[test]
fn crate_anchor_never_selects_a_foreign_crate() {
    let index = index_of(&[
        "a/src/lib.rs",
        "a/src/caller.rs",
        "b/src/lib.rs",
        "b/src/helper.rs",
    ]);
    assert_eq!(
        resolve(&index, "crate::helper::run", "a/src/caller.rs"),
        ["a/src/lib.rs"]
    );
    let index = index_of(&[
        "a/src/lib.rs",
        "a/src/caller.rs",
        "a/src/helper.rs",
        "b/src/lib.rs",
        "b/src/helper.rs",
    ]);
    assert_eq!(
        resolve(&index, "crate::helper::run", "a/src/caller.rs"),
        ["a/src/helper.rs"]
    );
    assert!(resolve(&index, "crate::helper::run", "tests/unknown.rs").is_empty());
}

#[test]
fn an_unanchored_path_reads_only_the_citing_files_own_crate() {
    let index = index_of(&[
        "crates/a/src/lib.rs",
        "crates/a/src/log.rs",
        "crates/b/src/lib.rs",
        "crates/b/src/x.rs",
    ]);

    assert!(resolve(&index, "log::info", "crates/b/src/x.rs").is_empty());
    assert_eq!(
        resolve(&index, "log::info", "crates/a/src/lib.rs"),
        ["crates/a/src/log.rs"]
    );
}

#[test]
fn a_one_segment_go_path_is_the_standard_library() {
    let index = index_of(&["pkg/errors/errors.go", "main.go"]);

    assert!(resolve(&index, "errors", "main.go").is_empty());
    assert_eq!(
        resolve(&index, "pkg/errors", "main.go"),
        ["pkg/errors/errors.go"]
    );
}

#[test]
fn java_bare_package_spec_is_a_glob_over_the_package_directory() {
    let index = index_of(&[
        "src/main/java/a/b/C.java",
        "src/main/java/a/b/D.java",
        "src/main/java/app/Main.java",
    ]);
    let from = "src/main/java/app/Main.java";

    assert_eq!(
        resolve(&index, "a.b", from),
        ["src/main/java/a/b/C.java", "src/main/java/a/b/D.java"]
    );
    assert_eq!(resolve(&index, "a.b.C", from), ["src/main/java/a/b/C.java"]);
    assert_eq!(
        resolve(&index, "a.b.*", from),
        ["src/main/java/a/b/C.java", "src/main/java/a/b/D.java"]
    );
}

#[test]
fn the_own_package_name_reaches_its_library_from_binaries_and_tests() {
    let index = index_with(
        &["src/lib.rs", "src/cli.rs", "src/main.rs", "tests/it.rs"],
        &[("Cargo.toml", "[package]\nname = \"my-pkg\"\n")],
    );

    for from in ["src/main.rs", "tests/it.rs"] {
        assert_eq!(resolve(&index, "my_pkg::cli::run", from), ["src/cli.rs"]);
        assert_eq!(resolve(&index, "my_pkg::run", from), ["src/lib.rs"]);
        assert!(resolve(&index, "serde::add", from).is_empty());
    }
}

#[test]
fn a_local_module_wins_over_the_package_of_the_same_name() {
    let index = PathIndex::build(&resolved(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\n"),
        ("src/lib.rs", ""),
        ("src/main.rs", "mod demo;\n"),
        ("src/demo.rs", ""),
    ]));

    assert_eq!(resolve(&index, "demo::run", "src/main.rs"), ["src/demo.rs"]);
}

#[test]
fn a_library_name_and_path_override_is_honoured() {
    let manifest =
        "[package]\nname = \"my-pkg\"\n[lib]\nname = \"core\"\npath = \"./lib/entry.rs\"\n";
    let index = index_with(
        &["lib/entry.rs", "lib/cli.rs", "tests/it.rs"],
        &[("Cargo.toml", manifest)],
    );

    assert_eq!(
        resolve(&index, "core::cli::run", "tests/it.rs"),
        ["lib/cli.rs"]
    );
    assert!(resolve(&index, "my_pkg::cli::run", "tests/it.rs").is_empty());
}

#[test]
fn workspace_members_resolve_their_own_library_and_declared_dependencies() {
    let index = index_with(
        &[
            "a/src/lib.rs",
            "a/tests/it.rs",
            "b/src/lib.rs",
            "b/tests/it.rs",
        ],
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n"),
            ("a/Cargo.toml", "[package]\nname = \"a\"\n"),
            (
                "b/Cargo.toml",
                "[package]\nname = \"b\"\n[dev-dependencies]\nrenamed = { path = \"../a\", package = \"a\" }\n",
            ),
        ],
    );

    assert_eq!(resolve(&index, "a::run", "a/tests/it.rs"), ["a/src/lib.rs"]);
    assert_eq!(resolve(&index, "b::run", "b/tests/it.rs"), ["b/src/lib.rs"]);
    assert_eq!(
        resolve(&index, "renamed::run", "b/tests/it.rs"),
        ["a/src/lib.rs"]
    );
    assert!(resolve(&index, "b::run", "a/tests/it.rs").is_empty());
}

#[test]
fn a_dependency_naming_two_directories_stays_unresolved() {
    let user = "[package]\nname = \"user\"\n[dependencies]\ndemo = { path = \"../one\" }\n\
                [dev-dependencies]\ndemo = { path = \"../two\" }\n";
    let demo = "[package]\nname = \"demo\"\n";
    let index = index_with(
        &["user/src/main.rs", "one/src/lib.rs", "two/src/lib.rs"],
        &[
            ("user/Cargo.toml", user),
            ("one/Cargo.toml", demo),
            ("two/Cargo.toml", demo),
        ],
    );

    assert!(resolve(&index, "demo::run", "user/src/main.rs").is_empty());
}

#[test]
fn a_dependency_path_must_name_the_directory_of_the_library() {
    let app =
        "[package]\nname = \"app\"\n[dependencies]\ndemo = { path = \"../../outside/demo\" }\n";
    let index = index_with(
        &["app/src/main.rs", "fixtures/demo/src/lib.rs"],
        &[
            ("app/Cargo.toml", app),
            ("fixtures/demo/Cargo.toml", "[package]\nname = \"demo\"\n"),
        ],
    );

    assert!(resolve(&index, "demo::run", "app/src/main.rs").is_empty());
}

#[test]
fn a_registry_dependency_inherited_from_the_workspace_stays_external() {
    let app = "[package]\nname = \"app\"\n[dependencies]\nlog = { workspace = true }\n";
    let index = index_with(
        &["app/src/main.rs", "fixtures/log/src/lib.rs"],
        &[
            (
                "Cargo.toml",
                "[workspace]\n[workspace.dependencies]\nlog = \"0.4\"\n",
            ),
            ("app/Cargo.toml", app),
            ("fixtures/log/Cargo.toml", "[package]\nname = \"log\"\n"),
        ],
    );

    assert!(resolve(&index, "log::info", "app/src/main.rs").is_empty());
}

#[test]
fn a_workspace_dependency_follows_its_path_and_package_rename() {
    let root = "[workspace]\n[workspace.dependencies]\n\
                short = { path = \"crates/long\", package = \"long-name\" }\n";
    let app = "[package]\nname = \"app\"\n[dependencies]\nshort = { workspace = true }\n";
    let long = "[package]\nname = \"long-name\"\n";
    let index = index_with(
        &[
            "app/src/main.rs",
            "crates/long/src/lib.rs",
            "fixtures/long/src/lib.rs",
        ],
        &[
            ("Cargo.toml", root),
            ("app/Cargo.toml", app),
            ("crates/long/Cargo.toml", long),
            ("fixtures/long/Cargo.toml", long),
        ],
    );

    assert_eq!(
        resolve(&index, "short::run", "app/src/main.rs"),
        ["crates/long/src/lib.rs"]
    );
}

#[test]
fn a_dependency_with_an_overridden_library_name_is_written_by_that_name() {
    let app = "[package]\nname = \"app\"\n[dependencies]\ndemo = { path = \"../demo\" }\n";
    let demo = "[package]\nname = \"demo\"\n[lib]\nname = \"engine\"\n";
    let index = index_with(
        &["app/src/main.rs", "demo/src/lib.rs"],
        &[("app/Cargo.toml", app), ("demo/Cargo.toml", demo)],
    );

    assert_eq!(
        resolve(&index, "engine::run", "app/src/main.rs"),
        ["demo/src/lib.rs"]
    );
    assert!(resolve(&index, "demo::run", "app/src/main.rs").is_empty());
}

/// The graph of real sources, extracted and resolved.
fn resolved(files: &[(&str, &str)]) -> ResolvedGraph {
    let extractors = registry();
    let mut graph = ResolvedGraph::default();
    for (path, source) in files {
        let extraction = extract_file(&extractors, Path::new(path), source.as_bytes());
        let entry = FileEntry::from_extraction(source.as_bytes(), extraction);
        graph.files.insert(path.to_string(), entry);
    }
    resolve_graph(&mut graph);
    graph
}

/// The targets of the calls written in `file`.
fn call_targets(graph: &ResolvedGraph, file: &str) -> Vec<String> {
    let calls = graph.files[file].edges.iter();
    calls
        .filter(|edge| edge.kind == SourceEdgeKind::Calls)
        .map(|edge| edge.to.clone())
        .collect()
}

#[test]
fn a_path_that_fell_back_to_a_parent_of_the_same_name_is_not_a_submodule() {
    let graph = resolved(&[
        (
            "src/lib.rs",
            "pub mod app;\npub mod other;\npub mod plan;\n",
        ),
        (
            "src/plan.rs",
            "pub use crate::other::plan;\npub fn run() -> u8 { 1 }\n",
        ),
        (
            "src/other.rs",
            "pub mod plan {\n    pub fn run() -> u8 { 2 }\n}\n",
        ),
        (
            "src/app.rs",
            "use crate::plan;\npub fn go() -> u8 {\n    plan::plan::run()\n}\n",
        ),
    ]);

    assert_eq!(
        call_targets(&graph, "src/app.rs"),
        ["src/other.rs#function:plan::run"]
    );
}

#[test]
fn an_inline_module_wins_over_the_dependency_of_the_same_name() {
    let graph = resolved(&[
        (
            "Cargo.toml",
            "[package]\nname = \"app\"\n[dependencies]\nutil = { path = \"util\" }\n",
        ),
        (
            "src/lib.rs",
            "mod helpers;\nmod util {\n    pub use crate::helpers::go;\n}\n\
             pub fn start() -> u8 {\n    util::go()\n}\n",
        ),
        ("src/helpers.rs", "pub fn go() -> u8 { 2 }\n"),
        ("util/Cargo.toml", "[package]\nname = \"util\"\n"),
        ("util/src/lib.rs", "pub fn go() -> u8 { 1 }\n"),
    ]);

    let targets = call_targets(&graph, "src/lib.rs");
    assert!(
        !targets[0].starts_with("util/"),
        "bound to the dependency: {targets:?}"
    );
}

#[test]
fn a_name_a_dependency_does_not_show_is_not_bound_to_a_local_namesake() {
    for main in [
        "mod local;\nuse b::serde_json::from_str;\nfn main() {\n    from_str();\n}\n",
        "mod local;\nuse b::from_str;\nfn main() {\n    from_str();\n}\n",
        "mod local;\nfn main() {\n    b::serde_json::from_str();\n}\n",
        "mod local;\nuse b::serde_json::*;\nfn main() {\n    from_str();\n}\n",
        "mod local;\nuse b::serde_json::Value;\nfn main() {\n    Value::from_str();\n}\n",
        "mod local;\nfn main() {\n    b::Client::new();\n}\n",
    ] {
        let graph = resolved(&[
            (
                "a/Cargo.toml",
                "[package]\nname = \"a\"\n[dependencies]\nb = { path = \"../b\" }\n",
            ),
            ("a/src/main.rs", main),
            (
                "a/src/local.rs",
                "pub fn from_str() {}\npub struct Value;\nimpl Value {\n    pub fn from_str() {}\n}\n",
            ),
            ("b/Cargo.toml", "[package]\nname = \"b\"\n"),
            (
                "b/src/lib.rs",
                "pub use serde_json;\npub use serde_json::from_str;\npub use other_crate::Client;\n\
                 pub struct Config;\nimpl Config {\n    pub fn new() {}\n}\n",
            ),
        ]);

        let targets = call_targets(&graph, "a/src/main.rs");
        assert_eq!(targets, [UNRESOLVED_TARGET], "{main}");
    }
}

/// The call targets of `a/src/main.rs`, where `a` defines its own `Client` and
/// `helper` beside a dependency `b` that re-exports both from another crate.
fn beside_namesakes(manifest: &str, main: &str) -> Vec<String> {
    let graph = resolved(&[
        ("a/Cargo.toml", manifest),
        ("a/src/main.rs", main),
        (
            "a/src/local.rs",
            "pub struct Client;\nimpl Client {\n    pub fn new() {}\n}\npub fn helper() {}\n",
        ),
        ("b/Cargo.toml", "[package]\nname = \"b\"\n"),
        (
            "b/src/lib.rs",
            "pub mod sub;\nmod types;\npub use types::*;\npub use types::Named;\n\
             pub use other_crate::Client;\npub use other_crate::helper;\n",
        ),
        (
            "b/src/sub.rs",
            "pub use other_crate::Client;\npub use other_crate::helper;\n\
             pub struct Other;\nimpl Other {\n    pub fn new() {}\n}\n",
        ),
        (
            "b/src/types.rs",
            "pub struct Config;\nimpl Config {\n    pub fn new() {}\n}\n\
             pub struct Named;\nimpl Named {\n    pub fn new() {}\n}\n",
        ),
    ]);
    call_targets(&graph, "a/src/main.rs")
}

const PLAIN: &str = "[package]\nname = \"a\"\n[dependencies]\nb = { path = \"../b\" }\n";

#[test]
fn a_type_a_dependency_re_exports_from_outside_is_not_a_local_namesake() {
    let mut bound = Vec::new();
    for body in [
        "fn main() {\n    b::Client::new();\n}\n",
        "fn main() {\n    b::sub::Client::new();\n}\n",
        "use b::Client;\nfn main() {\n    Client::new();\n}\n",
        "use b::Client as C;\nfn main() {\n    C::new();\n}\n",
        "use b::sub::Client;\nfn main() {\n    Client::new();\n}\n",
        "use b::*;\nfn main() {\n    Client::new();\n}\n",
        "use b::sub::*;\nfn main() {\n    Client::new();\n}\n",
        "use b;\nfn main() {\n    b::Client::new();\n}\n",
        "use b::sub;\nfn main() {\n    sub::Client::new();\n}\n",
        "use b::sub::helper;\nfn main() {\n    helper();\n}\n",
        "use b::*;\nfn main() {\n    helper();\n}\n",
    ] {
        let targets = beside_namesakes(PLAIN, &format!("mod local;\n{body}"));
        if targets != [UNRESOLVED_TARGET] {
            bound.push((body, targets));
        }
    }
    let renamed = "[package]\nname = \"a\"\n[dependencies]\n\
                   alias = { package = \"b\", path = \"../b\" }\n";
    let body = "mod local;\nfn main() {\n    alias::Client::new();\n}\n";
    let targets = beside_namesakes(renamed, body);
    if targets != [UNRESOLVED_TARGET] {
        bound.push((body, targets));
    }
    assert!(bound.is_empty(), "{bound:#?}");
}

#[test]
fn a_type_a_dependency_shows_still_binds() {
    for (body, expected) in [
        ("fn main() {\n    b::Config::new();\n}\n", "Config::new"),
        ("fn main() {\n    b::Named::new();\n}\n", "Named::new"),
        (
            "use b::Config;\nfn main() {\n    Config::new();\n}\n",
            "Config::new",
        ),
        (
            "use b::*;\nfn main() {\n    Config::new();\n}\n",
            "Config::new",
        ),
    ] {
        let targets = beside_namesakes(PLAIN, &format!("mod local;\n{body}"));
        assert!(
            targets[0].starts_with("b/src/types.rs") && targets[0].ends_with(expected),
            "{body}: {targets:?}"
        );
    }
}

const NAMESAKE_APP: &str =
    "[package]\nname = \"a\"\n[dependencies]\nconfig = { path = \"../config\" }\n";

/// The call targets of `caller`, a file of package `a` holding `source`, beside
/// a module `config` of the library root and a dependency of the same name.
fn beside_a_root_module(caller: &str, source: &str) -> Vec<String> {
    let graph = resolved(&[
        ("a/Cargo.toml", NAMESAKE_APP),
        ("a/src/lib.rs", "mod config;\nmod server;\n"),
        ("a/src/config.rs", "pub fn load() {}\n"),
        (caller, source),
        ("config/Cargo.toml", "[package]\nname = \"config\"\n"),
        ("config/src/lib.rs", "pub fn load() {}\n"),
    ]);
    call_targets(&graph, caller)
}

#[test]
fn a_root_module_out_of_scope_does_not_hide_the_dependency() {
    let call = "fn run() {\n    config::load();\n}\n";
    for caller in ["a/src/server.rs", "a/src/main.rs"] {
        let targets = beside_a_root_module(caller, call);
        assert_eq!(targets, ["config/src/lib.rs#function:load"], "{caller}");
    }
    let declared = beside_a_root_module("a/src/main.rs", &format!("mod config;\n{call}"));
    assert_eq!(declared, ["a/src/config.rs#function:load"]);

    let index = index_with(
        &[
            "a/src/lib.rs",
            "a/src/config.rs",
            "a/src/server.rs",
            "a/src/nested/mod.rs",
            "a/src/main.rs",
            "config/src/lib.rs",
        ],
        &[
            ("a/Cargo.toml", NAMESAKE_APP),
            ("config/Cargo.toml", "[package]\nname = \"config\"\n"),
        ],
    );
    for from in ["a/src/server.rs", "a/src/nested/mod.rs", "a/src/main.rs"] {
        let found = resolve(&index, "config::load", from);
        assert_eq!(found, ["config/src/lib.rs"], "{from}");
    }
}

#[test]
fn a_glob_of_the_crate_root_brings_the_local_module_back() {
    let server = "use crate::*;\nfn run() {\n    config::load();\n}\n";
    let targets = beside_a_root_module("a/src/server.rs", server);
    assert_eq!(targets, ["a/src/config.rs#function:load"]);
}

//! A path or import that reaches a library through a crate name binds only what
//! that crate exposes under the written path.

use std::path::Path;

use super::paths::pathset_key;
use super::{resolve_graph, resolve_graph_recording};
use crate::context::extract::{extract_file, registry};
use crate::context::graph_store::{FileEntry, ResolvedGraph};
use crate::context::source_graph::{SourceEdgeKind, UNRESOLVED_TARGET};

const APP: &str = "[package]\nname = \"a\"\n[dependencies]\nb = { path = \"../b\" }\n";

/// The call targets of `a/src/main.rs` (`mod local;` then `main`), where `a`
/// holds `local` and depends on `b`, whose sources are `library`.
fn targets(local: &str, library: &[(&str, &str)], main: &str) -> Vec<String> {
    let main = format!("mod local;\n{main}");
    let mut files = vec![
        ("a/Cargo.toml", APP),
        ("a/src/main.rs", main.as_str()),
        ("a/src/local.rs", local),
        ("b/Cargo.toml", "[package]\nname = \"b\"\n"),
    ];
    files.extend_from_slice(library);
    calls_from(&files, "a/src/main.rs")
}

/// The call targets written in `caller` once `files` are extracted and resolved.
fn calls_from(files: &[(&str, &str)], caller: &str) -> Vec<String> {
    let extractors = registry();
    let mut graph = ResolvedGraph::default();
    for (path, source) in files {
        let extraction = extract_file(&extractors, Path::new(path), source.as_bytes());
        let entry = FileEntry::from_extraction(source.as_bytes(), extraction);
        graph.files.insert(path.to_string(), entry);
    }
    resolve_graph(&mut graph);
    let calls = graph.files[caller].edges.iter();
    calls
        .filter(|edge| edge.kind == SourceEdgeKind::Calls)
        .map(|edge| edge.to.clone())
        .collect()
}

fn assert_unbound(local: &str, library: &[(&str, &str)], mains: &[&str]) {
    let bound: Vec<_> = mains
        .iter()
        .map(|main| (main, targets(local, library, main)))
        .filter(|(_, found)| found != &[UNRESOLVED_TARGET])
        .collect();
    assert!(bound.is_empty(), "{bound:#?}");
}

#[test]
fn a_nested_definition_does_not_expose_its_name() {
    let library = "pub use other_crate::Error;\npub use tokio::spawn;\n\
                   pub struct X;\nimpl TryFrom<u8> for X {\n    type Error = ();\n}\n\
                   pub struct Pool;\nimpl Pool {\n    pub fn spawn(&self) {}\n}\n";
    let local = "pub struct Error;\nimpl Error {\n    pub fn new() {}\n}\npub fn spawn() {}\n";
    assert_unbound(
        local,
        &[("b/src/lib.rs", library)],
        &[
            "fn main() {\n    b::Error::new();\n}\n",
            "use b::Error;\nfn main() {\n    Error::new();\n}\n",
            "fn main() {\n    b::spawn();\n}\n",
            "use b::spawn;\nfn main() {\n    spawn();\n}\n",
        ],
    );
}

#[test]
fn a_derived_member_is_not_taken_from_another_crate() {
    let local = "pub struct Client;\nimpl Default for Client {\n    \
                 fn default() -> Self {\n        Client\n    }\n}\n";
    assert_unbound(
        local,
        &[("b/src/lib.rs", "#[derive(Default)]\npub struct Client;\n")],
        &[
            "fn main() {\n    b::Client::default();\n}\n",
            "use b::Client;\nfn main() {\n    Client::default();\n}\n",
            "use b::*;\nfn main() {\n    Client::default();\n}\n",
        ],
    );
}

#[test]
fn a_glob_re_export_from_outside_is_not_a_local_namesake() {
    let local = "pub struct Client;\nimpl Client {\n    pub fn new() {}\n}\npub fn helper() {}\n";
    let mains = [
        "use b::*;\nfn main() {\n    helper();\n}\n",
        "use b::*;\nfn main() {\n    Client::new();\n}\n",
        "fn main() {\n    b::helper();\n}\n",
        "fn main() {\n    b::Client::new();\n}\n",
    ];
    let through_a_module = [
        ("b/src/lib.rs", "mod types;\npub use types::*;\n"),
        ("b/src/types.rs", "pub use other_crate::{helper, Client};\n"),
    ];
    assert_unbound(local, &through_a_module, &mains);
    let direct = [("b/src/lib.rs", "pub use other_crate::*;\n")];
    assert_unbound(local, &direct, &mains);
}

#[test]
fn what_a_dependency_exposes_still_binds() {
    let library = [
        (
            "b/src/lib.rs",
            "mod types;\nmod more;\npub use types::*;\npub mod api {\n    \
             pub use crate::types::Config as Settings;\n}\n",
        ),
        ("b/src/types.rs", "pub struct Config;\npub fn helper() {}\n"),
        (
            "b/src/more.rs",
            "use crate::Config;\nimpl Config {\n    pub fn new() {}\n}\n",
        ),
    ];
    let local = "pub struct Config;\nimpl Config {\n    pub fn new() {}\n}\npub fn helper() {}\n";
    let new = "b/src/more.rs#function:Config::new";
    for (main, expected) in [
        ("fn main() {\n    b::Config::new();\n}\n", new),
        ("use b::Config;\nfn main() {\n    Config::new();\n}\n", new),
        ("use b::*;\nfn main() {\n    Config::new();\n}\n", new),
        ("fn main() {\n    b::api::Settings::new();\n}\n", new),
        (
            "use b::*;\nfn main() {\n    helper();\n}\n",
            "b/src/types.rs#function:helper",
        ),
    ] {
        assert_eq!(targets(local, &library, main), [expected], "{main}");
    }
}

#[test]
fn a_function_re_exported_under_its_modules_own_name_binds() {
    for main in [
        "use same_single::cli::dispatch;\nfn main() {\n    dispatch();\n}\n",
        "use same_single::cli::{dispatch};\nfn main() {\n    dispatch();\n}\n",
        "fn main() {\n    same_single::cli::dispatch();\n}\n",
    ] {
        let files = [
            ("Cargo.toml", "[package]\nname = \"same_single\"\n"),
            ("src/lib.rs", "pub mod cli;\n"),
            (
                "src/cli/mod.rs",
                "mod dispatch;\npub use dispatch::dispatch;\n",
            ),
            ("src/cli/dispatch.rs", "pub fn dispatch() {}\n"),
            ("src/main.rs", main),
        ];
        let found = calls_from(&files, "src/main.rs");
        assert_eq!(found, ["src/cli/dispatch.rs#function:dispatch"], "{main}");
    }
}

#[test]
fn imports_that_only_name_each_other_terminate_and_bind_nothing() {
    let library = [
        ("b/src/lib.rs", "pub mod one;\npub mod two;\n"),
        ("b/src/one.rs", "pub use crate::two::x;\n"),
        ("b/src/two.rs", "pub use crate::one::x;\n"),
    ];
    assert_unbound(
        "pub fn x() {}\n",
        &library,
        &[
            "use b::one::x;\nfn main() {\n    x();\n}\n",
            "fn main() {\n    b::two::x();\n}\n",
        ],
    );
}

#[test]
fn an_edge_that_found_no_library_is_relinked_when_a_manifest_appears() {
    let files = [
        ("app/src/main.rs", "fn main() {\n    b::helper();\n}\n"),
        (
            "app/src/other.rs",
            "pub mod b {\n    pub fn helper() {}\n}\n",
        ),
    ];
    let extractors = registry();
    let mut graph = ResolvedGraph::default();
    for (path, source) in files {
        let extraction = extract_file(&extractors, Path::new(path), source.as_bytes());
        let entry = FileEntry::from_extraction(source.as_bytes(), extraction);
        graph.files.insert(path.to_string(), entry);
    }
    let (_, consulted) = resolve_graph_recording(&mut graph);
    let call = consulted
        .iter()
        .find(|(edge, _)| graph.files[&edge.path].edges[edge.index].kind == SourceEdgeKind::Calls)
        .map(|(_, keys)| keys)
        .expect("the call is resolved");
    assert!(call.contains(&pathset_key("rust")), "{call:?}");
}

#[test]
fn an_absolute_dependency_path_names_nothing_in_the_repository() {
    let files = [
        (
            "a/Cargo.toml",
            "[package]\nname = \"a\"\n[dependencies]\nb = { path = \"/b\" }\n",
        ),
        ("a/src/main.rs", "fn main() {\n    b::load();\n}\n"),
        ("a/b/Cargo.toml", "[package]\nname = \"b\"\n"),
        ("a/b/src/lib.rs", "pub fn load() {}\n"),
    ];
    assert_eq!(calls_from(&files, "a/src/main.rs"), [UNRESOLVED_TARGET]);
}

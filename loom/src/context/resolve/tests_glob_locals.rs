//! A module that reaches the citing file through a glob import wins over a
//! dependency of the same name.

use std::path::Path;

use super::resolve_graph;
use crate::context::extract::{extract_file, registry};
use crate::context::graph_store::{FileEntry, ResolvedGraph};
use crate::context::source_graph::{SourceEdgeKind, UNRESOLVED_TARGET};

const APP: &str = "[package]\nname = \"a\"\n[dependencies]\nconfig = { path = \"../config\" }\n";
const CALL: &str = "use super::*;\nfn run() {\n    config::load();\n}\n";
const CRATE_LOAD: &str = "config/src/lib.rs#function:load";
const LOAD: &str = "pub fn load() {}\n";

/// The call targets of `caller` in package `a`, which depends on the `config`
/// crate whose library is `library`.
fn calls(sources: &[(&str, &str)], library: &str, caller: &str) -> Vec<String> {
    let mut files = vec![
        ("a/Cargo.toml", APP),
        ("a/src/main.rs", "mod common;\nmod server;\nfn main() {}\n"),
        ("config/Cargo.toml", "[package]\nname = \"config\"\n"),
        ("config/src/lib.rs", library),
    ];
    files.extend_from_slice(sources);
    calls_in(&files, caller)
}

/// The call targets of `caller` among `files`, a repository of paths and sources.
fn calls_in(files: &[(&str, &str)], caller: &str) -> Vec<String> {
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

/// [`calls`] from `server/tests.rs`, below a `server` module holding `server`.
fn from_tests(server: &str, others: &[(&str, &str)], library: &str) -> Vec<String> {
    let server = format!("{server}mod tests;\n");
    let mut sources = vec![
        ("a/src/server/mod.rs", server.as_str()),
        ("a/src/server/tests.rs", CALL),
    ];
    sources.extend_from_slice(others);
    calls(&sources, library, "a/src/server/tests.rs")
}

#[test]
fn a_module_of_the_parent_wins_over_the_dependency() {
    let local = [("a/src/server/config.rs", LOAD)];
    for library in [LOAD, ""] {
        let found = from_tests("mod config;\n", &local, library);
        assert_eq!(
            found,
            ["a/src/server/config.rs#function:load"],
            "{library:?}"
        );
    }
    let without = [("a/src/server/config.rs", "pub fn save() {}\n")];
    let found = from_tests("mod config;\n", &without, LOAD);
    assert_eq!(found, [UNRESOLVED_TARGET]);
}

#[test]
fn a_module_the_parent_imports_wins_over_the_dependency() {
    let common = [
        ("a/src/common/mod.rs", "pub mod config;\n"),
        ("a/src/common/config.rs", LOAD),
    ];
    let expected = ["a/src/common/config.rs#function:load"];
    for server in [
        "use crate::common::config;\n",
        "use crate::common::*;\n",
        "use super::common::config;\n",
    ] {
        for library in [LOAD, ""] {
            let found = from_tests(server, &common, library);
            assert_eq!(found, expected, "{server}{library:?}");
        }
    }
    let found = from_tests("use std::env as config;\n", &[], LOAD);
    assert_eq!(found, [UNRESOLVED_TARGET]);
}

#[test]
fn an_inline_test_module_sees_what_its_file_globs_in() {
    let server = "use crate::common::*;\n#[cfg(test)]\nmod tests {\n    use super::*;\n    \
                  fn run() {\n        config::load();\n    }\n}\n";
    let sources = [
        ("a/src/server/mod.rs", server),
        ("a/src/common/mod.rs", "pub mod config;\n"),
        ("a/src/common/config.rs", LOAD),
    ];
    let found = calls(&sources, LOAD, "a/src/server/mod.rs");
    assert_eq!(found, ["a/src/common/config.rs#function:load"]);
}

#[test]
fn a_glob_of_another_module_brings_in_only_what_it_exports() {
    let caller = "use crate::common::*;\nfn run() {\n    config::load();\n}\n";
    for (common, expected) in [
        ("pub mod config;\n", "a/src/common/config.rs#function:load"),
        (
            "pub(crate) mod config;\n",
            "a/src/common/config.rs#function:load",
        ),
        ("mod config;\n", CRATE_LOAD),
        ("pub(super) mod config;\n", UNRESOLVED_TARGET),
        ("use crate::server::other as config;\n", UNRESOLVED_TARGET),
    ] {
        let sources = [
            ("a/src/server/mod.rs", caller),
            ("a/src/common/mod.rs", common),
            ("a/src/common/config.rs", LOAD),
        ];
        let found = calls(&sources, LOAD, "a/src/server/mod.rs");
        assert_eq!(found, [expected], "{common}");
    }
}

#[test]
fn the_dependency_binds_when_no_glob_brings_the_name() {
    let found = from_tests("fn config() {}\n", &[], LOAD);
    assert_eq!(found, [CRATE_LOAD]);
    let server = "mod config;\nmod tests;\n";
    let sources = [
        ("a/src/server/mod.rs", server),
        ("a/src/server/config.rs", LOAD),
        (
            "a/src/server/tests.rs",
            "use super::*;\nfn run() {\n    ::config::load();\n}\n",
        ),
    ];
    let found = calls(&sources, LOAD, "a/src/server/tests.rs");
    assert_eq!(found, [CRATE_LOAD]);
}

#[test]
fn a_library_at_a_custom_path_is_a_crate_root() {
    let manifest = "[package]\nname = \"a\"\n[lib]\npath = \"src/app.rs\"\n[dependencies]\nconfig = { path = \"../config\" }\n";
    for glob in ["use super::*;\n", "use crate::*;\n"] {
        let server = format!("{glob}fn run() {{\n    config::load();\n}}\n");
        let files = [
            ("a/Cargo.toml", manifest),
            ("a/src/app.rs", "mod config;\nmod server;\n"),
            ("a/src/config.rs", LOAD),
            ("a/src/server.rs", server.as_str()),
            ("config/Cargo.toml", "[package]\nname = \"config\"\n"),
            ("config/src/lib.rs", LOAD),
        ];
        let found = calls_in(&files, "a/src/server.rs");
        assert_eq!(found, ["a/src/config.rs#function:load"], "{glob}");
    }
}

#[test]
fn a_glob_of_an_inline_module_stays_inside_it() {
    let server = "fn run() {\n    config::load();\n}\n#[cfg(test)]\nmod tests {\n    \
                  use crate::common::*;\n    fn check() {\n        config::load();\n    }\n}\n";
    let sources = [
        ("a/src/server/mod.rs", server),
        ("a/src/common/mod.rs", "pub mod config;\n"),
        ("a/src/common/config.rs", LOAD),
    ];
    let found = calls(&sources, LOAD, "a/src/server/mod.rs");
    assert_eq!(found, [CRATE_LOAD, "a/src/common/config.rs#function:load"]);
}

#[test]
fn a_glob_in_a_function_body_reaches_only_that_function() {
    let server = "fn first() {\n    use crate::common::*;\n    config::load();\n}\n\
                  fn second() {\n    config::load();\n}\n";
    let sources = [
        ("a/src/server/mod.rs", server),
        ("a/src/common/mod.rs", "pub mod config;\n"),
        ("a/src/common/config.rs", LOAD),
    ];
    let found = calls(&sources, LOAD, "a/src/server/mod.rs");
    assert_eq!(found, ["a/src/common/config.rs#function:load", CRATE_LOAD]);

    let sources = [
        ("a/src/server/mod.rs", "mod config;\nmod tests;\n"),
        ("a/src/server/config.rs", LOAD),
        (
            "a/src/server/tests.rs",
            "fn run() {\n    use super::*;\n    config::load();\n}\n",
        ),
    ];
    let found = calls(&sources, LOAD, "a/src/server/tests.rs");
    assert_eq!(found, ["a/src/server/config.rs#function:load"]);
}

/// The call targets of `caller`, a file of package `a` that globs in the
/// package's own library, which declares `config` as `declaration` says. An
/// inline declaration comes without a `config.rs`.
fn through_own_library(declaration: &str, caller: &str) -> Vec<String> {
    let source = "use a::*;\nfn run() {\n    config::load();\n}\n";
    let mut files = vec![
        ("a/Cargo.toml", APP),
        ("a/src/lib.rs", declaration),
        (caller, source),
        ("config/Cargo.toml", "[package]\nname = \"config\"\n"),
        ("config/src/lib.rs", LOAD),
    ];
    if !declaration.contains('{') {
        files.push(("a/src/config.rs", LOAD));
    }
    calls_in(&files, caller)
}

#[test]
fn a_public_module_of_the_own_library_wins_over_the_dependency() {
    for caller in ["a/src/main.rs", "a/tests/it.rs"] {
        let found = through_own_library("pub mod config;\n", caller);
        assert_eq!(found, ["a/src/config.rs#function:load"], "{caller}");
    }
}

#[test]
fn a_hidden_module_of_the_own_library_leaves_the_dependency() {
    for declaration in ["pub(crate) mod config;\n", "mod config;\n"] {
        let found = through_own_library(declaration, "a/tests/it.rs");
        assert_eq!(found, [CRATE_LOAD], "{declaration}");
    }
    // An inline module gives the binary no file of that name to anchor on, and
    // `cli.rs` shares its root directory with the library.
    let inline = "pub(crate) mod config {\n    pub fn load() {}\n}\n";
    for caller in ["a/src/main.rs", "a/src/cli.rs"] {
        let found = through_own_library(inline, caller);
        assert_eq!(found, [CRATE_LOAD], "{caller}");
    }
}

#[test]
fn a_dependency_glob_without_the_name_leaves_the_crate() {
    let caller = "use config::*;\nfn run() {\n    config::load();\n}\n";
    let sources = [("a/src/server/mod.rs", caller)];
    let found = calls(&sources, LOAD, "a/src/server/mod.rs");
    assert_eq!(found, [CRATE_LOAD]);
}

const WIDGET: &str =
    "pub struct Widget;\nimpl Widget {\n    pub fn new() {}\n}\npub fn make() {}\n";

/// [`calls`] from `server.rs`, where both `crate::types` and the `config`
/// dependency define `Widget` and `make`.
fn beside_types(server: &str) -> Vec<String> {
    let files = [
        ("a/Cargo.toml", APP),
        ("a/src/main.rs", "mod server;\nmod types;\nfn main() {}\n"),
        ("a/src/types.rs", WIDGET),
        ("a/src/server.rs", server),
        ("config/Cargo.toml", "[package]\nname = \"config\"\n"),
        ("config/src/lib.rs", WIDGET),
    ];
    calls_in(&files, "a/src/server.rs")
}

#[test]
fn a_glob_of_an_inline_module_supplies_nothing_outside_it() {
    for (call, expected) in [
        ("Widget::new()", "a/src/types.rs#function:Widget::new"),
        ("make()", "a/src/types.rs#function:make"),
    ] {
        let server = format!(
            "use crate::types::*;\nfn run() {{\n    {call};\n}}\n\
             #[cfg(test)]\nmod tests {{\n    use config::*;\n}}\n"
        );
        assert_eq!(beside_types(&server), [expected], "{call}");
    }
}

#[test]
fn a_nested_module_inherits_the_globs_its_super_globs_reach() {
    for (call, expected) in [
        ("Widget::new()", "config/src/lib.rs#function:Widget::new"),
        ("make()", "config/src/lib.rs#function:make"),
    ] {
        for nested in [
            format!(
                "mod tests {{\n    use super::*;\n    fn t() {{\n        {call};\n    }}\n}}\n"
            ),
            format!(
                "mod outer {{\n    mod tests {{\n        use super::super::*;\n        \
                 fn t() {{\n            {call};\n        }}\n    }}\n}}\n"
            ),
        ] {
            let server = format!("use config::*;\n{nested}");
            assert_eq!(beside_types(&server), [expected], "{server}");
        }
    }
}

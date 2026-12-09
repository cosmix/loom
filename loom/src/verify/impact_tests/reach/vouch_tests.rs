//! Vouch decisions over a hand-built graph and checkout contents.

use super::*;
use std::fs;

use crate::context::resolve::fixtures::{
    edge_at, func_id, graph_from, source_file, unresolved_edge,
};
use crate::context::resolve::ImpactOptions;
use crate::context::source_graph::{
    EdgeProvenance, NodeLanguage, SourceEdge, SourceEdgeKind, IMPORT_CONFIDENCE,
};
use tempfile::TempDir;

const SRC: &str = "src/value.rs";
const TEST: &str = "tests/check.rs";
const DECL: &str = "#[test]\nfn check() { value(); }\nfn helper() { value(); }\nfn spare() {}";

struct Fixture {
    root: TempDir,
    graph: WorktreeGraph,
}

fn edge(from: &str, to: &str, kind: SourceEdgeKind) -> SourceEdge {
    edge_at(from, to, kind, EdgeProvenance::Import, IMPORT_CONFIDENCE)
}

fn call(path: &str, name: &str) -> SourceEdge {
    edge(
        &func_id(path, name),
        &func_id(SRC, "value"),
        SourceEdgeKind::Calls,
    )
}

impl Fixture {
    fn new() -> Self {
        let graph = graph_from(vec![
            (SRC, &["value"], vec![]),
            (
                TEST,
                &["check", "helper", "spare"],
                vec![call(TEST, "check"), call(TEST, "helper")],
            ),
        ]);
        let f = Self {
            root: tempfile::tempdir().unwrap(),
            graph: WorktreeGraph {
                graph,
                degraded: None,
                changed: vec![],
            },
        };
        f.write(SRC, "fn value() {}");
        f.write(TEST, DECL);
        f
    }

    fn write(&self, path: &str, content: impl AsRef<[u8]>) {
        let path = self.root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn run(&self, changed: &[&str], contracts: &[&str]) -> Witnesses {
        let paths: Vec<_> = changed.iter().map(PathBuf::from).collect();
        let contracts = contracts.iter().map(|p| p.to_string()).collect();
        vouchable(&self.graph, self.root.path(), &paths, &contracts)
    }

    fn holder(&mut self, content: &str) {
        let path = "src/caller.rs";
        let entry = source_file(path, &["caller"], vec![call(path, "caller")]);
        self.graph.graph.files.insert(path.into(), entry);
        self.write(path, content);
    }
}

#[test]
fn changed_test_witnesses_are_all_own_functions() {
    let ids = ["check", "helper", "spare"].map(|name| func_id(TEST, name));
    assert_eq!(Fixture::new().run(&[TEST], &[])[TEST], BTreeSet::from(ids));
}

#[test]
fn source_witnesses_are_exactly_the_reaching_functions_including_helpers() {
    let ids = ["check", "helper"].map(|name| func_id(TEST, name));
    assert_eq!(Fixture::new().run(&[SRC], &[])[SRC], BTreeSet::from(ids));
}

#[test]
fn declaration_without_function_nodes_is_insufficient() {
    let mut f = Fixture::new();
    f.graph.graph.files.get_mut(TEST).unwrap().nodes.truncate(1);
    assert!(f.run(&[TEST], &[]).is_empty());
}

#[test]
fn test_support_file_needs_a_reaching_test() {
    let f = Fixture::new();
    f.write(TEST, "fn helper() { value(); }");
    assert!(f.run(&[TEST, SRC], &[]).is_empty());
}

#[test]
fn test_glob_with_only_an_assertion_is_excluded() {
    let f = Fixture::new();
    f.write(TEST, "fn helper() { assert!(true); }");
    assert!(f.run(&[TEST], &[]).is_empty());
}

#[test]
fn file_import_is_not_a_function_witness() {
    let mut f = Fixture::new();
    f.graph.graph.files.get_mut(TEST).unwrap().edges =
        vec![edge(TEST, SRC, SourceEdgeKind::Imports)];
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn ambiguous_call_is_not_a_witness() {
    let mut f = Fixture::new();
    let ambiguous = unresolved_edge(func_id(TEST, "check"), SourceEdgeKind::Calls, "value")
        .with_candidates(vec![func_id(SRC, "value"), func_id("other.rs", "value")]);
    f.graph.graph.files.get_mut(TEST).unwrap().edges = vec![ambiguous];
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn unreached_source_is_excluded() {
    let mut f = Fixture::new();
    f.graph.graph.files.get_mut(TEST).unwrap().edges.clear();
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn inline_test_in_changed_source_is_excluded() {
    let f = Fixture::new();
    f.write(SRC, "fn value() {}\n#[test]\nfn local() {}");
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn assertion_in_changed_source_is_excluded() {
    let f = Fixture::new();
    f.write(SRC, "fn value() { assert!(true); }");
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn unchanged_caller_with_inline_test_blocks_a_witness() {
    let mut f = Fixture::new();
    f.holder("#[test]\nfn caller() { value(); }");
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn unchanged_caller_with_assertion_blocks_a_witness() {
    let mut f = Fixture::new();
    f.holder("fn caller() { value(); assert!(true); }");
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn multiple_changed_sources_share_one_index() {
    let mut f = Fixture::new();
    f.holder("fn caller() { value(); }");
    let before = ImpactOptions::index_builds();
    let witnesses = f.run(&[SRC, "src/caller.rs"], &[]);
    assert_eq!(ImpactOptions::index_builds() - before, 1);
    assert_eq!(witnesses.len(), 1);
    assert!(witnesses.contains_key(SRC));
}

#[test]
fn missing_language_profile_blocks_a_witness() {
    let mut f = Fixture::new();
    for node in &mut f.graph.graph.files.get_mut(SRC).unwrap().nodes {
        node.language = NodeLanguage::C;
    }
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn lexical_only_coverage_is_excluded() {
    let mut f = Fixture::new();
    f.graph.graph.files.get_mut(SRC).unwrap().coverage = FileCoverage::LexicalOnly {
        detail: "lexical".into(),
    };
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn partial_coverage_is_excluded() {
    let mut f = Fixture::new();
    f.graph.graph.files.get_mut(TEST).unwrap().coverage = FileCoverage::Partial {
        detail: "partial".into(),
    };
    assert!(f.run(&[TEST, SRC], &[]).is_empty());
}

#[test]
fn changed_file_absent_from_graph_is_excluded() {
    let mut f = Fixture::new();
    f.graph.graph.files.remove(SRC);
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn deleted_file_is_excluded() {
    let f = Fixture::new();
    fs::remove_file(f.root.path().join(SRC)).unwrap();
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn invalid_utf8_in_a_caller_blocks_a_witness() {
    let mut f = Fixture::new();
    f.holder("fn caller() { value(); }");
    f.write("src/caller.rs", [0xff]);
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn markdown_is_excluded() {
    let f = Fixture::new();
    f.write("notes.md", "# Notes");
    assert!(f.run(&["notes.md"], &[]).is_empty());
}

#[test]
fn manifest_is_excluded() {
    let f = Fixture::new();
    f.write("Cargo.toml", "[workspace]");
    assert!(f.run(&["Cargo.toml"], &[]).is_empty());
}

#[test]
fn contract_is_excluded_as_change_and_as_only_witness() {
    let f = Fixture::new();
    assert!(f.run(&[TEST, SRC], &[TEST]).is_empty());
}

#[test]
fn contract_caller_is_neither_a_holder_nor_a_witness() {
    let mut f = Fixture::new();
    f.holder("#[test]\nfn caller() { value(); }");
    assert_eq!(f.run(&[SRC], &["src/caller.rs"])[SRC].len(), 2);
}

#[test]
fn oversized_read_in_a_caller_blocks_a_witness() {
    let mut f = Fixture::new();
    f.holder("fn caller() { value(); }");
    f.write("src/caller.rs", vec![b' '; MAX_EXTRACTED_FILE_BYTES + 1]);
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn caller_without_a_language_profile_blocks_a_witness() {
    let mut f = Fixture::new();
    f.holder("fn caller() { value(); }");
    for node in &mut f.graph.graph.files.get_mut("src/caller.rs").unwrap().nodes {
        node.language = NodeLanguage::Other("unknown".into());
    }
    assert!(f.run(&[SRC], &[]).is_empty());
}

#[test]
fn typescript_and_tsx_use_javascript_assertions() {
    for language in [NodeLanguage::TypeScript, NodeLanguage::Tsx] {
        let mut f = Fixture::new();
        for node in &mut f.graph.graph.files.get_mut(SRC).unwrap().nodes {
            node.language = language.clone();
        }
        f.write(SRC, "function value() {}");
        assert!(f.run(&[SRC], &[]).contains_key(SRC));
        f.write(SRC, "function value() { expect(true); }");
        assert!(f.run(&[SRC], &[]).is_empty());
    }
}

const GENERATED: &str = "#[test]\nfn check() { value(); }\ngen_case!(alpha_generated_case, 1);";

/// A macro can emit `#[test] fn` items the graph never sees and the gate never
/// selects, so a changed invocation proves nothing about the kept criterion.
#[test]
fn changed_test_file_with_an_unknown_macro_invocation_is_excluded() {
    for content in [
        GENERATED,
        "#[test]\nfn check() { value(); }\nfn helper() { gen_case!{ x } }",
        "#[test]\nfn check() { value(); }\ncrate::gen_case![x];",
        "#[test]\nfn check() { value(); }\nmacro_rules! gen_case { () => {}; }",
    ] {
        let f = Fixture::new();
        f.write(TEST, content);
        assert!(f.run(&[TEST], &[]).is_empty(), "{content}");
    }
}

#[test]
fn changed_test_file_with_only_evaluating_macros_is_witnessed() {
    let f = Fixture::new();
    f.write(
        TEST,
        "#[test]\nfn check() {\n    let v = vec![1];\n    assert_eq!(v.len(), 1);\n    \
         println!(\"{}\", 1);\n    std::dbg!(1);\n    value();\n}",
    );
    assert!(f.run(&[TEST], &[]).contains_key(TEST));
}

#[test]
fn unknown_macro_in_a_non_rust_test_file_is_not_a_rust_rule() {
    let mut f = Fixture::new();
    let python = "tests/test_value.py";
    let entry = source_file(python, &["test_value"], vec![]);
    f.graph.graph.files.insert(python.into(), entry);
    f.write(python, "def test_value():\n    gen_case!(x)\n");
    assert!(f.run(&[python], &[]).contains_key(python));
}

const INLINE_TESTS: [&str; 9] = [
    "#[tokio::test(flavor = \"multi_thread\")]\nasync fn caller() { value(); }",
    "#[rstest]\n#[case(1)]\nfn caller(#[case] n: u8) { value(); }",
    "#[test_case(1)]\nfn caller(n: u8) { value(); }",
    "#[async_std::test]\nasync fn caller() { value(); }",
    "proptest! {\n    #[allow(unused)]\n    fn caller() { value(); }\n}",
    "fn caller() { value(); debug_assert!(true); }",
    "fn caller() { value(); debug_assert_eq!(1, 1); }",
    "fn caller() { value(); assert_matches!(Some(1), Some(_)); }",
    "fn caller() { value(); }\n#[cfg(test)]\nmod tests {\n    fn t() {}\n}",
];

#[test]
fn unchanged_caller_with_any_inline_test_syntax_blocks_a_witness() {
    for content in INLINE_TESTS {
        let mut f = Fixture::new();
        f.holder(content);
        assert!(f.run(&[SRC], &[]).is_empty(), "{content}");
    }
}

#[test]
fn changed_source_with_any_inline_test_syntax_is_excluded() {
    for content in INLINE_TESTS {
        let f = Fixture::new();
        f.write(SRC, format!("fn value() {{}}\n{content}"));
        assert!(f.run(&[SRC], &[]).is_empty(), "{content}");
    }
}

/// The sibling-file spellings declare no test in the file itself.
#[test]
fn a_sibling_test_module_declaration_does_not_block_a_witness() {
    for declaration in [
        "#[cfg(test)]\n#[path = \"caller_tests.rs\"]\nmod tests;",
        "#[cfg(test)]\nmod tests;",
        "#[cfg(not(test))]\nmod real { }",
    ] {
        let mut f = Fixture::new();
        f.holder(&format!("fn caller() {{ value(); }}\n{declaration}"));
        assert_eq!(f.run(&[SRC], &[])[SRC].len(), 2, "{declaration}");
    }
}

/// An rstest or test_case function runs as `f::case_1`, which `--exact f`
/// never selects: the file's own tests prove nothing about it.
#[test]
fn changed_test_file_with_a_case_generating_attribute_gives_no_key() {
    for attribute in [
        "#[rstest]\n#[case(1)]",
        "#[rstest]",
        "#[test_case(1)]",
        "#[test_matrix([1, 2])]",
        "#[rstest::rstest]",
        "#[test]\n#[case(1)]",
        "#[test]\n#[values(1, 2)]",
    ] {
        let f = Fixture::new();
        f.write(
            TEST,
            format!("{attribute}\nfn check() {{ value(); }}\nfn helper() {{ value(); }}"),
        );
        assert!(f.run(&[TEST], &[]).is_empty(), "{attribute}");
    }
}

/// An item-level macro in a changed source file may emit tests the gate never
/// runs, as one in a test file may.
#[test]
fn changed_source_whose_macro_may_emit_tests_gives_no_key() {
    for content in [
        "fn value() {}\ngen_case! { x }",
        "fn value() {}\ncrate::gen_case![x];",
        "fn value() {}\nmacro_rules! gen_case { () => {}; }",
    ] {
        let f = Fixture::new();
        f.write(SRC, content);
        assert!(f.run(&[SRC], &[]).is_empty(), "{content}");
    }
    let f = Fixture::new();
    f.write(SRC, "fn value() { println!(\"{}\", vec![1].len()); }");
    assert!(f.run(&[SRC], &[]).contains_key(SRC));
}

/// A macro inside a function body cannot emit a test item, so the source file
/// stays vouchable.
#[test]
fn a_source_file_with_a_macro_inside_a_function_body_is_still_vouchable() {
    let f = Fixture::new();
    f.write(
        SRC,
        "pub fn f() -> u32 {\n    tracing::warn!(\"x\");\n    1\n}\n",
    );
    assert!(f.run(&[SRC], &[]).contains_key(SRC));
}

#[test]
fn unchanged_caller_whose_macro_may_emit_tests_blocks_a_witness() {
    let mut f = Fixture::new();
    f.holder("fn caller() { value(); }\ngen_case! { x }");
    assert!(f.run(&[SRC], &[]).is_empty());
}

/// No test can call a build script, so an edge into one is false.
#[test]
fn a_crate_root_build_script_gives_no_key() {
    const BUILD: &str = "build.rs";
    let mut f = Fixture::new();
    let entry = source_file(BUILD, &["emit_table"], vec![]);
    f.graph.graph.files.insert(BUILD.into(), entry);
    f.write(BUILD, "fn emit_table() {}\nfn main() { emit_table(); }");
    f.graph.graph.files.get_mut(TEST).unwrap().edges = vec![edge(
        &func_id(TEST, "check"),
        &func_id(BUILD, "emit_table"),
        SourceEdgeKind::Calls,
    )];
    f.write(
        "Cargo.toml",
        "[package]\nname = \"fx\"\nversion = \"0.1.0\"\n",
    );

    assert!(!f.run(&[BUILD], &[]).contains_key(BUILD));
}

#[test]
fn a_file_named_build_rs_without_a_manifest_beside_it_is_an_ordinary_source() {
    const BUILD: &str = "tools/build.rs";
    let mut f = Fixture::new();
    let entry = source_file(BUILD, &["emit_table"], vec![]);
    f.graph.graph.files.insert(BUILD.into(), entry);
    f.write(BUILD, "fn emit_table() {}");
    f.graph.graph.files.get_mut(TEST).unwrap().edges = vec![edge(
        &func_id(TEST, "check"),
        &func_id(BUILD, "emit_table"),
        SourceEdgeKind::Calls,
    )];

    assert!(f.run(&[BUILD], &[]).contains_key(BUILD));
}

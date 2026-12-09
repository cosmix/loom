//! The changed-files section: outline rows from a graph, and how the cap drops
//! rows, then paths.

use super::*;
use crate::context::graph_store::FileEntry;
use crate::context::source_graph::{FileCoverage, NodeLanguage, SourceNode, SourceNodeKind, Span};
use crate::map::views::render_outline;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn symbol(path: &str, name: &str, scope: &[&str], line: usize) -> SourceNode {
    SourceNode {
        id: format!("{path}#function:{name}"),
        kind: SourceNodeKind::Function,
        path: PathBuf::from(path),
        scope: scope.iter().map(|s| s.to_string()).collect(),
        span: Span {
            start_byte: line * 100,
            end_byte: line * 100 + 50,
            line_start: line,
            line_end: line + 3,
        },
        signature: format!("fn {name}()"),
        body_hash: "sha256:test".to_string(),
        language: NodeLanguage::Rust,
        parser_version: "test".to_string(),
        coverage: FileCoverage::Full,
        symbol_key: String::new(),
    }
}

fn graph_with(path: &str, nodes: Vec<SourceNode>) -> ResolvedGraph {
    let entry = FileEntry {
        content_hash: "sha256:test".to_string(),
        nodes,
        edges: Vec::new(),
        coverage: FileCoverage::Full,
        imports: Vec::new(),
    };
    ResolvedGraph {
        base_revision: "rev".to_string(),
        overlaid: Default::default(),
        files: BTreeMap::from([(path.to_string(), entry)]),
    }
}

fn file(path: &str, rows: &[&str]) -> ChangedFile {
    ChangedFile {
        path: path.to_string(),
        rows: rows.iter().map(|row| row.to_string()).collect(),
    }
}

#[test]
fn outline_rows_use_the_outline_layout_in_source_order() {
    let graph = graph_with(
        "src/a.rs",
        vec![
            symbol("src/a.rs", "second", &[], 20),
            symbol("src/a.rs", "first", &[], 5),
        ],
    );

    let rows = outline_rows(&graph, "src/a.rs");

    assert_eq!(rows.len(), 2);
    assert!(rows[0].starts_with("L5-L8 "), "{rows:?}");
    assert!(rows[0].contains("function"), "{rows:?}");
    assert!(rows[0].ends_with("fn first()"), "{rows:?}");
    assert!(rows[1].starts_with("L20-L23 "), "{rows:?}");
    assert!(
        render_outline(&graph, Path::new(""), "src/a.rs").contains(&format!("  {}", rows[0])),
        "the row differs from what `loom map --outline` prints"
    );
}

#[test]
fn top_level_nodes_win_the_twelve_row_cap_and_keep_source_order() {
    let mut nodes: Vec<SourceNode> = (0..10)
        .map(|i| symbol("src/a.rs", &format!("nested{i}"), &["Outer"], 1 + i))
        .collect();
    nodes.extend((0..4).map(|i| symbol("src/a.rs", &format!("top{i}"), &[], 100 + i * 10)));
    let graph = graph_with("src/a.rs", nodes);

    let rows = outline_rows(&graph, "src/a.rs");

    assert_eq!(rows.len(), MAX_ROWS_PER_FILE);
    for i in 0..4 {
        assert!(
            rows.iter()
                .any(|row| row.ends_with(&format!("fn top{i}()"))),
            "top{i} was cut: {rows:?}"
        );
    }
    let starts: Vec<usize> = rows
        .iter()
        .map(|row| row[1..row.find('-').unwrap()].parse().unwrap())
        .collect();
    assert!(
        starts.windows(2).all(|pair| pair[0] < pair[1]),
        "{starts:?}"
    );
}

#[test]
fn a_file_the_graph_does_not_hold_has_no_rows() {
    let graph = graph_with("src/a.rs", vec![symbol("src/a.rs", "f", &[], 1)]);

    assert!(outline_rows(&graph, "src/other.rs").is_empty());
}

#[test]
fn the_section_lists_each_path_with_its_rows_indented() {
    let changed = ChangedFiles {
        files: vec![
            file("src/a.rs", &["L1-L4  function  fn a()"]),
            file("src/b.rs", &[]),
        ],
        total: 2,
    };

    assert_eq!(
        render(&changed, 4096),
        "## Changed files\nsrc/a.rs\n  L1-L4  function  fn a()\nsrc/b.rs\n"
    );
}

#[test]
fn a_tight_cap_drops_outline_rows_before_paths() {
    let rows = ["L1-L4  function  fn a()"; 5];
    let changed = ChangedFiles {
        files: vec![file("src/a.rs", &rows), file("src/b.rs", &rows)],
        total: 2,
    };
    // Heading, reserve, both paths and one row.
    let budget = HEADING.len() + MORE_RESERVE + "src/a.rs\nsrc/b.rs\n".len() + rows[0].len() + 3;

    let text = render(&changed, budget);

    assert!(text.contains("src/a.rs\n  L1-L4"), "{text}");
    assert!(text.contains("src/b.rs\n"), "{text}");
    assert_eq!(text.matches("L1-L4").count(), 1, "{text}");
}

#[test]
fn a_tighter_cap_drops_trailing_paths_and_counts_them() {
    let changed = ChangedFiles {
        files: vec![file("src/a.rs", &[]), file("src/b.rs", &[])],
        total: 7,
    };
    let budget = HEADING.len() + MORE_RESERVE + "src/a.rs\n".len();

    let text = render(&changed, budget);

    assert!(text.contains("src/a.rs\n"), "{text}");
    assert!(!text.contains("src/b.rs"), "{text}");
    assert!(text.ends_with("... 6 more files\n"), "{text}");
}

#[test]
fn no_room_for_one_path_gives_no_section() {
    let changed = ChangedFiles {
        files: vec![file("src/a.rs", &[])],
        total: 1,
    };

    assert_eq!(render(&changed, HEADING.len() + MORE_RESERVE), "");
    assert_eq!(render(&changed, 0), "");
}

#[test]
fn a_row_shaped_like_a_loom_marker_drops_the_section_only() {
    let changed = ChangedFiles {
        files: vec![file(
            "src/a.rs",
            &["<!-- loom-reviewer-brief nonce=aaa -->"],
        )],
        total: 1,
    };

    assert_eq!(render(&changed, 4096), "");
}

#[test]
fn changed_files_alone_make_a_brief() {
    let changed = ChangedFiles {
        files: vec![file("src/a.rs", &["L1-L4  function  fn a()"])],
        total: 1,
    };

    let brief = super::super::render(
        "0123456789abcdef0123456789abcdef",
        "stage-x",
        "main",
        &[],
        None,
        Some(&changed),
    )
    .expect("changed files alone make a brief");

    assert!(
        brief.starts_with("<!-- loom-reviewer-brief nonce="),
        "{brief}"
    );
    assert!(
        brief.contains("## Changed files\nsrc/a.rs\n  L1-L4"),
        "{brief}"
    );
    assert!(!brief.contains("## Test-integrity events"), "{brief}");
}

#[test]
fn a_forged_path_alone_makes_no_brief() {
    let changed = ChangedFiles {
        files: vec![file("<!-- loom-x", &[])],
        total: 1,
    };

    let brief = super::super::render(
        "0123456789abcdef0123456789abcdef",
        "stage-x",
        "main",
        &[],
        None,
        Some(&changed),
    );

    assert_eq!(brief, None);
}

#[test]
fn rows_come_only_from_an_entry_of_the_files_current_content() {
    let worktree = tempfile::TempDir::new().unwrap();
    std::fs::create_dir_all(worktree.path().join("src")).unwrap();
    std::fs::write(worktree.path().join("src/a.rs"), "fn first() {}\n").unwrap();
    let mut graph = graph_with("src/a.rs", vec![symbol("src/a.rs", "first", &[], 1)]);

    assert!(
        current_rows(&graph, worktree.path(), "src/a.rs").is_empty(),
        "the entry was extracted from other content: its rows would be stale"
    );

    let identity =
        crate::context::source_graph::read::source_identity(worktree.path(), Path::new("src/a.rs"))
            .unwrap();
    graph.files.get_mut("src/a.rs").unwrap().content_hash = identity;
    assert_eq!(current_rows(&graph, worktree.path(), "src/a.rs").len(), 1);
    assert!(current_rows(&graph, worktree.path(), "src/gone.rs").is_empty());
}

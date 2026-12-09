//! Contract of the Rust extractor: a call inside the arguments of a macro that
//! evaluates them is a calls edge from the enclosing function, and a name a
//! macro never evaluates, or that only looks like a call, is not.

use std::path::Path;

use loom::context::extract::rust::RustExtractor;
use loom::context::extract::SourceGraphExtractor;
use loom::context::source_graph::{SourceEdgeKind, SourceNodeKind};

const SOURCE: &str = r#"#[cfg(not(test))]
pub fn compute(x: u32) -> u32 {
    x * 2
}

pub fn hidden() -> u32 {
    0
}

#[test]
fn checks_compute_inside_asserts() {
    let pair = (1, 2);
    assert_eq!(compute(2), 4);
    assert!(matches!(compute(3), 6));
    assert!(!stringify!(hidden()).is_empty());
    let items = vec![1, 2];
    assert_eq!(items.len(), 2);
    assert_eq!(pair, (1, 2));
}
"#;

#[test]
fn a_call_inside_an_assert_macro_is_a_calls_edge() {
    let extraction = RustExtractor::new()
        .extract(Path::new("src/lib.rs"), SOURCE.as_bytes())
        .expect("extract the source");
    let test_fn = extraction
        .nodes
        .iter()
        .find(|node| {
            node.kind == SourceNodeKind::Function
                && node.id.ends_with("checks_compute_inside_asserts")
        })
        .expect("the test function node")
        .id
        .clone();
    let calls: Vec<_> = extraction
        .edges
        .iter()
        .filter(|edge| edge.kind == SourceEdgeKind::Calls)
        .collect();

    assert!(
        calls
            .iter()
            .any(|edge| edge.from == test_fn && edge.symbol == "compute"),
        "no calls edge from {test_fn} to compute: {calls:#?}"
    );
    for name in ["hidden", "matches", "stringify", "pair", "vec", "not"] {
        assert!(
            calls.iter().all(|edge| edge.symbol != name),
            "a calls edge names {name}: {calls:#?}"
        );
    }
}

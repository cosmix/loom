//! A call inside the arguments of a macro that evaluates them is a calls edge
//! like any other; a name a macro never evaluates, or that only looks like a
//! call, is not.

use std::path::Path;

use super::macro_calls::EVALUATING_MACROS;
use super::*;
use crate::context::source_graph::{EdgeProvenance, SourceEdge, SourceEdgeKind};

fn extract(source: &str) -> FileExtraction {
    RustExtractor::new()
        .extract(Path::new("src/m.rs"), source.as_bytes())
        .unwrap()
}

fn calls(extraction: &FileExtraction) -> Vec<&SourceEdge> {
    extraction
        .edges
        .iter()
        .filter(|edge| edge.kind == SourceEdgeKind::Calls)
        .collect()
}

/// Every calls-edge symbol of `source`, sorted.
fn call_symbols(source: &str) -> Vec<String> {
    let extraction = extract(source);
    let mut symbols: Vec<String> = calls(&extraction)
        .iter()
        .map(|edge| edge.symbol.clone())
        .collect();
    symbols.sort();
    symbols
}

/// The one calls edge from the function `from` naming `symbol`.
fn call_from<'a>(extraction: &'a FileExtraction, from: &str, symbol: &str) -> &'a SourceEdge {
    let found: Vec<_> = calls(extraction)
        .into_iter()
        .filter(|edge| edge.from.ends_with(&format!(":{from}")) && edge.symbol == symbol)
        .collect();
    assert_eq!(
        found.len(),
        1,
        "{from} -> {symbol}: {:#?}",
        extraction.edges
    );
    found[0]
}

/// What an edge says about its target, apart from where it was written.
fn shape(edge: &SourceEdge) -> (&str, &str, Option<&str>, EdgeProvenance, f32) {
    (
        &edge.to,
        &edge.symbol,
        edge.receiver.as_deref(),
        edge.provenance,
        edge.confidence,
    )
}

#[test]
fn the_evaluating_macro_list_is_sorted_for_its_binary_search() {
    assert!(EVALUATING_MACROS.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn a_call_inside_an_evaluating_macro_is_a_calls_edge_from_the_enclosing_function() {
    let source = "fn compute(x: u32) -> u32 { x }\nfn run(x: u32) -> u32 { x }\n\
                  fn first() { assert_eq!(compute(1), 4); }\n\
                  fn second() { assert!(compute(2) > 0); }\n\
                  fn third() { let v = vec![compute(3)]; }\n\
                  fn fourth(x: u32) { assert!(matches!(run(x), Ok(_))); }\n";
    let extraction = extract(source);

    for from in ["first", "second", "third"] {
        let edge = call_from(&extraction, from, "compute");
        assert_eq!(edge.to, "src/m.rs#function:compute", "{edge:#?}");
    }
    let edge = call_from(&extraction, "fourth", "run");
    assert_eq!(edge.to, "src/m.rs#function:run", "{edge:#?}");
    assert!(
        calls(&extraction)
            .iter()
            .all(|edge| edge.symbol != "matches"),
        "{:#?}",
        extraction.edges
    );
}

#[test]
fn a_path_call_inside_a_macro_has_the_edge_of_the_same_call_outside_one() {
    let source = "mod shapes { pub fn area(x: u32) -> u32 { x } }\n\
                  fn outside() { let a = shapes::area(2); }\n\
                  fn inside() { assert_eq!(shapes::area(2), 4); }\n\
                  fn spaced() { assert_eq!(shapes :: area(2), 4); }\n";
    let extraction = extract(source);
    let outside = call_from(&extraction, "outside", "shapes::area");

    assert_eq!(
        shape(call_from(&extraction, "inside", "shapes::area")),
        shape(outside)
    );
    assert_eq!(
        shape(call_from(&extraction, "spaced", "shapes::area")),
        shape(outside)
    );
}

#[test]
fn a_method_call_inside_a_macro_has_the_edge_of_the_same_call_outside_one() {
    let source = "struct Widget;\n\
                  impl Widget {\n\
                      fn ready(&self) -> bool { true }\n\
                      fn helper(&self) {}\n\
                      fn outside(&self) { let _ = self.ready(); Self::helper(self); }\n\
                      fn inside(&self) { assert!(self.ready()); assert!(Self::helper(self) == ()); }\n\
                  }\n\
                  fn label(widget: Widget) -> &'static str { \"x\" }\n\
                  fn free_outside(widget: Widget) { let _ = widget.label(); }\n\
                  fn free_inside(widget: Widget) { assert_eq!(widget.label(), \"x\"); }\n";
    let extraction = extract(source);

    for (outside, inside, symbol) in [
        ("outside", "inside", "ready"),
        ("outside", "inside", "helper"),
        ("free_outside", "free_inside", "label"),
    ] {
        let want = shape(call_from(&extraction, outside, symbol));
        assert_eq!(
            shape(call_from(&extraction, inside, symbol)),
            want,
            "{symbol}"
        );
    }
}

#[test]
fn text_that_only_looks_like_a_call_is_no_edge() {
    let cases = [
        "fn f() { let v = vec![1, 2]; }",
        "fn f(x: u32) { println!(\"{}\", x); }",
        "fn f(pair: (u32, u32)) { assert_eq!(pair, (1, 2)); }",
        "fn f(a: bool, b: bool) { assert!(a && (b)); }",
        "#[cfg(not(test))]\nfn f() {}",
        "#[cfg_attr(test, derive(Debug))]\nstruct S;",
        "macro_rules! m { () => { compute(1) }; }",
        "make! { fn made(x: u32) {} }",
    ];
    for source in cases {
        assert_eq!(call_symbols(source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn a_turbofish_or_cast_chain_inside_a_macro_records_only_the_method_calls() {
    let source = "fn f(items: Vec<u32>) {\n    \
                  assert_eq!(items.iter().collect::<Vec<Thing>>().len(), 1);\n}";

    assert_eq!(call_symbols(source), ["iter", "len"]);
}

#[test]
fn a_macro_that_does_not_evaluate_its_arguments_yields_no_call_to_them() {
    let cases = [
        "fn f() { stringify!(compute()); }",
        "fn f() { my_macro!(compute()); }",
        "fn f() { assert_eq!(concat!(\"a\", compute()), \"a\"); }",
        "fn f() { quote!(compute()); }",
    ];
    for source in cases {
        assert!(
            !call_symbols(source).contains(&"compute".to_string()),
            "{source}"
        );
    }
}

#[test]
fn an_evaluating_macro_around_one_that_is_not_yields_no_call_to_its_arguments() {
    let source = "fn compute() -> u32 { 1 }\n\
                  fn f() { assert!(!stringify!(compute()).is_empty()); }";
    let extraction = extract(source);

    assert!(
        calls(&extraction)
            .iter()
            .all(|edge| edge.symbol != "compute"),
        "{:#?}",
        extraction.edges
    );
}

#[test]
fn a_scoped_macro_name_is_judged_by_its_last_segment() {
    let source = "fn compute() -> u32 { 1 }\nfn f() { std::assert_eq!(compute(), 1); }";

    assert_eq!(call_symbols(source), ["compute"]);
}

#[test]
fn a_qualified_path_that_is_not_plain_segments_is_no_call() {
    let source = "fn f() { assert_eq!(<T as Tr>::make(1), 1); assert_eq!(Vec::<u8>::new(), x); }";

    assert_eq!(call_symbols(source), Vec::<String>::new());
}

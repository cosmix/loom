//! The source channel scores a long prompt on its rarest terms only.

use super::source_fixtures::{full_node, graph};
use crate::context::config::RetrievalConfig;
use crate::context::graph_store::ResolvedGraph;
use crate::context::lexical::tokenize;
use crate::context::rank::RankQuery;
use crate::context::rank_source::rank_source;

const TARGET: &str = "src/target.rs#function:quartz_gasket_flange";

/// One node named by three rare words, and many nodes named by common ones.
fn fixture() -> ResolvedGraph {
    let target = full_node(
        TARGET,
        "src/target.rs",
        &["quartz_gasket_flange"],
        "fn quartz_gasket_flange()",
    );
    let common: Vec<_> = (0..40)
        .map(|index| {
            full_node(
                &format!("src/common.rs#function:handle_request_{index}"),
                "src/common.rs",
                &["handle_request", "request_handler"],
                &format!("fn handle_request_{index}(request: Request)"),
            )
        })
        .collect();
    graph(vec![
        ("src/target.rs", vec![target]),
        ("src/common.rs", common),
    ])
}

fn query(text: &str) -> RankQuery {
    RankQuery {
        text: text.to_string(),
        ..RankQuery::default()
    }
}

fn top(text: &str) -> String {
    let ranked = rank_source(&query(text), &fixture(), &RetrievalConfig::default());
    ranked
        .first()
        .map(|candidate| candidate.id.as_str().to_string())
        .unwrap_or_default()
}

#[test]
fn a_long_prompt_ranks_the_same_top_result_as_its_distinctive_core() {
    let core = "quartz gasket flange";
    let filler = "request handler request handle request handler request ".repeat(40);
    let long = format!("{filler} {core} {filler}");
    assert!(
        tokenize(&long).len() > 200,
        "the prompt must exceed the cap by a wide margin"
    );

    assert_eq!(top(core), TARGET);
    assert_eq!(top(&long), TARGET);
}

#[test]
fn a_prompt_under_the_cap_still_counts_a_repeated_term_twice() {
    let config = RetrievalConfig::default();
    let once = rank_source(&query("quartz gasket flange"), &fixture(), &config);
    let twice = rank_source(&query("quartz gasket flange quartz"), &fixture(), &config);

    assert_eq!(once[0].id.as_str(), TARGET);
    assert!(
        twice[0].score > once[0].score,
        "a short prompt lost a repeat: {once:?} vs {twice:?}"
    );
}

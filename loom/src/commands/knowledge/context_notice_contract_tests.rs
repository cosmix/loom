//! Contract for the human rendering of `loom knowledge context`: a pack whose
//! top item is only a word match (`Confidence::Low`) carries the "No strong
//! match:" notice; a pack led by an exact symbol or path match does not.
//!
//! The notice line is rendered by `context::format_low_confidence_notice`,
//! which `print_human` prints after the freshness lines.

use super::context::format_low_confidence_notice;
use crate::context::freshness::Freshness;
use crate::context::schema::{
    Channel, ChunkId, Confidence, ContextItem, ContextPack, ItemKind, LifecycleState,
    OmissionSummary, SelectionReason, SourcePointer,
};
use std::path::PathBuf;

const NOTICE: &str = "No strong match: these are word matches only. Name a symbol or path in \
                      the query, or use loom map --find-all <symbol>.";

fn item(confidence: Confidence, reason: SelectionReason) -> ContextItem {
    ContextItem {
        id: ChunkId::from("src/a.rs#function:widget"),
        kind: ItemKind::SourceNode,
        pointer: SourcePointer {
            path: PathBuf::from("src/a.rs"),
            anchor: String::new(),
            line_start: Some(10),
            line_end: Some(12),
        },
        summary: "function widget - src/a.rs:10-12".to_string(),
        source: Channel::Source,
        token_count: 0,
        score: 1.0,
        reasons: vec![reason],
        confidence,
        state: LifecycleState::Active,
        content_hash: "sha256:widget".to_string(),
        excerpt: Some("fn widget()".to_string()),
        truncated: false,
        matched_term_count: 1,
        explanation: None,
        caveat: None,
        window: None,
    }
}

fn pack_led_by(first: ContextItem) -> ContextPack {
    ContextPack {
        query: "widget".to_string(),
        scope: vec![Channel::Source],
        budget_tokens: 800,
        estimated_tokens: 100,
        structural_freshness: Freshness::default(),
        semantic_freshness: Freshness::default(),
        items: vec![first, item(Confidence::High, SelectionReason::ExactSymbol)],
        unmet_required: Vec::new(),
        omitted: OmissionSummary::default(),
        dropped_terms: Vec::new(),
        degraded: None,
        text_search: None,
    }
}

#[test]
fn word_match_only_result_prints_the_no_strong_match_notice() {
    let low = pack_led_by(item(Confidence::Low, SelectionReason::Lexical));
    let high = pack_led_by(item(Confidence::High, SelectionReason::ExactSymbol));

    let low_notice = format_low_confidence_notice(&low);
    let high_notice = format_low_confidence_notice(&high);

    let line = low_notice.expect("a pack led by a low-confidence item must carry the notice");
    assert!(
        line.lines().any(|l| l.starts_with("No strong match:")),
        "the notice must hold a line starting 'No strong match:', got {line:?}"
    );
    assert!(
        line.contains(NOTICE),
        "the notice text must be {NOTICE:?}, got {line:?}"
    );
    assert_eq!(
        high_notice, None,
        "a pack led by an exact symbol match must render like any answer"
    );
}

//! Contracts for the recorded causes a failed gate report appends.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::causes::{
    causes_from_pack, causes_from_query, recorded_causes, run_bounded, CAUSES_HEADING,
    CAUSES_MAX_BYTES, MAX_CAUSES,
};
use crate::context::schema::{
    Channel, ChunkId, Confidence, ContextItem, ContextPack, Coverage, Freshness, ItemKind,
    LifecycleState, OmissionSummary, SelectionReason, SourcePointer,
};
use crate::host_verify::CriterionOutcome;

/// A knowledge chunk of the knowledge channel, Active, at `path`.
fn item(
    path: &str,
    summary: &str,
    reasons: Vec<SelectionReason>,
    confidence: Confidence,
    excerpt: &str,
) -> ContextItem {
    ContextItem {
        id: ChunkId::new(format!("{path}#entry#0")),
        kind: ItemKind::KnowledgeChunk,
        pointer: SourcePointer {
            path: PathBuf::from(path),
            anchor: "entry".into(),
            line_start: None,
            line_end: None,
        },
        summary: summary.into(),
        source: Channel::Knowledge,
        token_count: 10,
        score: 1.0,
        reasons,
        confidence,
        state: LifecycleState::Active,
        content_hash: String::new(),
        excerpt: Some(excerpt.into()),
        truncated: false,
        matched_term_count: 1,
        explanation: None,
        caveat: None,
        window: None,
    }
}

fn pack(items: Vec<ContextItem>) -> ContextPack {
    ContextPack {
        query: "private_fs::trusted_directory".into(),
        scope: vec![Channel::Knowledge],
        budget_tokens: 3000,
        estimated_tokens: 100,
        structural_freshness: Freshness::default(),
        semantic_freshness: Freshness::default(),
        items,
        unmet_required: Vec::new(),
        omitted: OmissionSummary {
            omitted: 0,
            weakest_included_score: 1.0,
            coverage: Coverage::default(),
        },
        dropped_terms: Vec::new(),
        degraded: None,
        text_search: None,
    }
}

fn high(path: &str, summary: &str, reason: SelectionReason, excerpt: &str) -> ContextItem {
    item(path, summary, vec![reason], Confidence::High, excerpt)
}

/// Entry 4: a word match in a mistakes file.
fn weak_entry() -> ContextItem {
    let reasons = vec![SelectionReason::Lexical];
    item(
        "doc/loom/knowledge/mistakes/z.md",
        "Delta word match",
        reasons,
        Confidence::Low,
        "",
    )
}

/// Entries 1 to 9 of the scenario, in pack order.
fn scenario_items() -> Vec<ContextItem> {
    use SelectionReason::{ExactPath, ExactSymbol};
    let long = format!(
        "**Prevention:** {}\n**Fix:** {}\n",
        "p".repeat(1000),
        "f".repeat(1000)
    );
    vec![
        high(
            "doc/loom/knowledge/mistakes/x.md",
            "Alpha cause\nsplit `ticked` heading \u{1b}[31m",
            ExactSymbol,
            "**What happened:** it broke.\n**Prevention:** p1 \u{1b}[2J guard\n**Fix:** f1 applied\n",
        ),
        high("doc/loom/knowledge/mistakes.md", "Bravo cause", ExactPath, ""),
        high("doc/loom/knowledge/architecture/y.md", "Charlie note", ExactSymbol, ""),
        weak_entry(),
        item(
            "doc/loom/knowledge/mistakes/w.md",
            "Echo medium match",
            vec![ExactSymbol],
            Confidence::Medium,
            "",
        ),
        high("doc/loom/knowledge/mistakes/f.md", "Foxtrot cause", ExactSymbol, &long),
        high("doc/loom/knowledge/mistakes/g.md", "Golf cause", ExactSymbol, ""),
        high("doc/loom/knowledge/mistakes/h.md", "Hotel cause", ExactSymbol, ""),
        high("doc/loom/knowledge/mistakes/i.md", "India cause", ExactSymbol, ""),
    ]
}

/// The one line of `text` that contains `word`.
fn line_with<'a>(text: &'a str, word: &str) -> &'a str {
    let lines: Vec<&str> = text.lines().filter(|line| line.contains(word)).collect();
    assert_eq!(lines.len(), 1, "one line names {word}:\n{text}");
    lines[0]
}

#[test]
fn recorded_causes_need_a_strong_mistakes_match() {
    let text = causes_from_pack(&pack(scenario_items()));

    assert!(
        text.starts_with(CAUSES_HEADING),
        "fixed heading first:\n{text}"
    );
    assert!(
        text.len() <= CAUSES_MAX_BYTES,
        "{} bytes:\n{text}",
        text.len()
    );
    assert!(!text.contains('\u{1b}'), "no ESC byte:\n{text:?}");
    for named in ["Alpha", "Bravo", "Foxtrot"] {
        assert!(text.contains(named), "names {named}:\n{text}");
    }
    for absent in ["Charlie", "Delta", "Echo", "Golf", "Hotel", "India"] {
        assert!(!text.contains(absent), "does not name {absent}:\n{text}");
    }
    let entries = text.lines().filter(|line| line.starts_with("- ")).count();
    assert_eq!(entries, MAX_CAUSES, "three entry lines:\n{text}");

    let alpha = line_with(&text, "Alpha");
    assert!(
        alpha.contains("split"),
        "the heading is flattened onto one line:\n{text}"
    );
    assert!(!alpha.contains('`'), "no backtick in the heading:\n{text}");
    let p1 = line_with(&text, "p1");
    let f1 = line_with(&text, "f1");
    for value in [p1, f1] {
        assert!(value.starts_with(char::is_whitespace), "indented:\n{text}");
        assert!(!value.contains("Alpha"), "on its own line:\n{text}");
    }

    assert_eq!(
        causes_from_pack(&pack(vec![weak_entry()])),
        "",
        "a weak match adds nothing"
    );
}

#[test]
fn a_failed_or_slow_lookup_adds_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let query = "private_fs::trusted_directory";
    let text = causes_from_query(dir.path(), query, Duration::from_secs(60));
    assert_eq!(text, "", "a lookup without a knowledge base adds nothing");

    let start = Instant::now();
    let slow = run_bounded(Duration::from_millis(50), || {
        std::thread::sleep(Duration::from_secs(2));
        7
    });
    assert_eq!(slow, None, "a slow lookup is abandoned");
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "took {:?}",
        start.elapsed()
    );
    assert_eq!(run_bounded(Duration::from_secs(2), || 7), Some(7));
    let panicked: Option<i32> = run_bounded(Duration::from_secs(2), || panic!("lookup failed"));
    assert_eq!(panicked, None, "a panicking lookup is absorbed");

    let outcome = CriterionOutcome {
        label: "acceptance-0".into(),
        passed: false,
        summary: "the command exited with status 1\nsee the log for details".into(),
        log: None,
        duration_ms: None,
        origin: None,
    };
    assert_eq!(
        recorded_causes(dir.path(), &[outcome]),
        "",
        "no heading without an entry"
    );
}

//! Unit tests for `wait_report::causes`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{
    causes_from_pack, causes_from_query, causes_query_text, run_bounded, CAUSES_HEADING,
    CAUSES_MAX_BYTES, MAX_CAUSES,
};
use crate::context::schema::{
    Channel, ChunkId, Confidence, ContextItem, ContextPack, Coverage, Freshness, ItemKind,
    LifecycleState, OmissionSummary, SelectionReason, SourcePointer,
};
use crate::host_verify::tests_wait::{fixture, result, OLD_JOB};
use crate::host_verify::{CriterionOutcome, JobState};

fn outcome(label: &str, passed: bool, summary: &str) -> CriterionOutcome {
    CriterionOutcome {
        label: label.to_string(),
        passed,
        summary: summary.to_string(),
        log: None,
        duration_ms: None,
        origin: None,
    }
}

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
            line_start: Some(10),
            line_end: Some(20),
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

fn high_mistake(path: &str, summary: &str, excerpt: &str) -> ContextItem {
    item(
        path,
        summary,
        vec![SelectionReason::ExactSymbol],
        Confidence::High,
        excerpt,
    )
}

fn write_knowledge_tree(root: &Path) {
    let mistakes = root.join("doc/loom/knowledge/mistakes");
    let arch = root.join("doc/loom/knowledge/architecture");
    fs::create_dir_all(&mistakes).unwrap();
    fs::create_dir_all(&arch).unwrap();
    fs::write(
        mistakes.join("umask-fixtures.md"),
        "# Umask fixtures\n\n\
         ## Private-root tests fail under umask 002\n\n\
         Calling `private_fs::trusted_directory` fails when fixtures inherit group write.\n\n\
         **What happened:** test fixtures were created with mode 0o775.\n\
         **Prevention:** create fixture roots with mode 0o700.\n\
         **Fix:** tightened fixture creation to mode 0o700.\n",
    )
    .unwrap();
    fs::write(
        arch.join("fs.md"),
        "# Filesystem\n\n\
         ## Directory trust model\n\n\
         The helper `private_fs::trusted_directory` checks parent permissions.\n",
    )
    .unwrap();
}

#[test]
fn query_text_keeps_code_shaped_tokens_and_drops_prose() {
    let summary =
        "ordinary words failed in snake_case, mod::item, src/main.rs, foo.bar, camelCase, and abc.";
    let outcomes = [outcome("other", false, summary)];
    let query = causes_query_text(&outcomes).expect("query");
    assert_eq!(query, "snake_case mod::item src/main.rs foo.bar camelCase");
}

#[test]
fn query_text_strips_line_numbers_and_dedupes() {
    let summary = "..src/lib.rs:42:9.. --src/lib.rs:100:: foo_bar:12 foo_bar";
    let outcomes = [outcome("other", false, summary)];
    let query = causes_query_text(&outcomes).expect("query");
    assert_eq!(query, "src/lib.rs foo_bar");
}

#[test]
fn query_text_skips_the_command_echo_of_acceptance_and_contract_outcomes() {
    let outcomes = [
        outcome(
            "acceptance-0",
            false,
            "cmd_echo::ignored\n    exit code: 1\n    real_error::one",
        ),
        outcome(
            "contract:c1",
            false,
            "contract_echo::ignored\nexit code: 2\nreal_error::two",
        ),
        outcome("goal-backward", false, "kept_first::three"),
    ];
    let query = causes_query_text(&outcomes).expect("query");
    assert_eq!(query, "real_error::one real_error::two kept_first::three");
}

#[test]
fn query_text_is_capped_at_2048_bytes() {
    let tokens: Vec<String> = (0..300).map(|i| format!("symbol_name_{i:04}")).collect();
    let outcomes = [outcome("other", false, &tokens.join(" "))];
    let query = causes_query_text(&outcomes).expect("query");
    assert!(query.len() <= 2_048, "len was {}", query.len());
    assert!(query.len() > 2_000, "len was {}", query.len());
    assert!(query.is_ascii());
}

#[test]
fn query_text_is_none_without_a_failing_outcome_or_a_shaped_token() {
    let passed = [outcome("other", true, "private_fs::trusted_directory")];
    assert_eq!(causes_query_text(&passed), None);

    let prose = [outcome("other", false, "just plain words and a1b 12345")];
    assert_eq!(causes_query_text(&prose), None);
}

#[test]
fn a_lexical_hit_is_not_a_cause() {
    let entry = item(
        "doc/loom/knowledge/mistakes/a.md",
        "Lexical hit",
        vec![SelectionReason::Lexical],
        Confidence::Low,
        "**Prevention:** avoid it\n",
    );
    assert_eq!(causes_from_pack(&pack(vec![entry])), "");
}

#[test]
fn only_mistakes_entries_are_causes() {
    let arch = high_mistake("doc/loom/knowledge/architecture/a.md", "Arch note", "");
    let nested = high_mistake("doc/loom/knowledge/mistakes/nested/a.md", "Nested note", "");
    assert_eq!(causes_from_pack(&pack(vec![arch, nested])), "");

    let top = high_mistake("doc/loom/knowledge/mistakes.md", "Top mistake", "");
    let text = causes_from_pack(&pack(vec![top]));
    assert!(text.contains("Top mistake"), "{text}");
}

#[test]
fn a_non_active_mistakes_entry_is_not_a_cause() {
    for state in [
        LifecycleState::Draft,
        LifecycleState::Deprecated,
        LifecycleState::Superseded,
    ] {
        let mut entry = high_mistake("doc/loom/knowledge/mistakes/a.md", "Stale mistake", "");
        entry.state = state;
        assert_eq!(causes_from_pack(&pack(vec![entry])), "", "{state:?}");
    }
}

#[test]
fn a_medium_confidence_exact_symbol_is_not_a_cause() {
    let entry = item(
        "doc/loom/knowledge/mistakes/a.md",
        "Medium hit",
        vec![SelectionReason::ExactSymbol],
        Confidence::Medium,
        "",
    );
    assert_eq!(causes_from_pack(&pack(vec![entry])), "");
}

#[test]
fn at_most_three_causes_within_1500_bytes() {
    let long = format!(
        "**Prevention:** {}\n**Fix:** {}\n",
        "p".repeat(600),
        "f".repeat(600)
    );
    let items = vec![
        high_mistake("doc/loom/knowledge/mistakes/1.md", "First", &long),
        high_mistake("doc/loom/knowledge/mistakes/2.md", "Second", &long),
        high_mistake("doc/loom/knowledge/mistakes/3.md", "Third", &long),
        high_mistake("doc/loom/knowledge/mistakes/4.md", "Fourth", ""),
    ];
    let text = causes_from_pack(&pack(items));
    assert!(text.len() <= CAUSES_MAX_BYTES, "len {}: {text}", text.len());
    assert!(text.contains("First"), "{text}");
    assert!(!text.contains("Second"), "{text}");
    assert!(text.lines().filter(|l| l.starts_with("- ")).count() <= MAX_CAUSES);
}

#[test]
fn a_cause_keeps_its_prevention_and_fix_lines() {
    let excerpt = "**What happened:** broke.\n  **Prevention:** guard it.\n**Fix:** fixed it.\n";
    let entry = high_mistake("doc/loom/knowledge/mistakes/a.md", "Title", excerpt);
    let text = causes_from_pack(&pack(vec![entry]));
    assert!(text.starts_with(CAUSES_HEADING), "{text}");
    assert!(text.ends_with('\n'), "{text:?}");
    assert!(text.contains("\n  **Prevention:** guard it.\n"), "{text:?}");
    assert!(text.contains("\n  **Fix:** fixed it.\n"), "{text:?}");
    assert!(!text.contains("What happened"), "{text}");
}

#[test]
fn an_entry_without_those_lines_prints_heading_and_pointer() {
    let entry = high_mistake(
        "doc/loom/knowledge/mistakes/a.md",
        "Bare mistake",
        "**What happened:** something.\n",
    );
    let text = causes_from_pack(&pack(vec![entry]));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert_eq!(lines[0], CAUSES_HEADING);
    assert!(
        lines[1].starts_with("- Bare mistake (doc/loom/knowledge/mistakes/a.md:10-20#entry)"),
        "{}",
        lines[1]
    );
}

#[test]
fn a_cause_value_is_flattened_to_one_line() {
    let entry = high_mistake(
        "doc/loom/knowledge/mistakes/a.md",
        "Head\nline `code` \u{1b}[31m",
        "**Prevention:** one\u{2028}two `x` \u{1b}[2Jend\n",
    );
    let text = causes_from_pack(&pack(vec![entry]));
    assert!(!text.contains('\u{1b}'), "{text:?}");
    assert!(!text.contains('\u{2028}'), "{text:?}");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text:?}");
    assert!(!lines[1].contains('`'), "backtick in heading: {}", lines[1]);
    assert!(lines[1].contains("Head line"), "{}", lines[1]);
    assert!(
        lines[2].starts_with("  **Prevention:** one two `x`"),
        "{}",
        lines[2]
    );
    assert!(lines[2].ends_with("end"), "{}", lines[2]);
}

#[test]
fn real_retrieval_returns_a_mistakes_entry_for_an_exact_symbol() {
    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path().join(".loom/work");
    fs::create_dir_all(&work_dir).unwrap();
    write_knowledge_tree(temp.path());

    let text = causes_from_query(
        &work_dir,
        "private_fs::trusted_directory",
        Duration::from_secs(60),
    );
    assert!(text.starts_with(CAUSES_HEADING), "{text}");
    assert!(
        text.contains("Private-root tests fail under umask 002"),
        "{text}"
    );
    assert!(text.contains("**Prevention:**"), "{text}");
    assert!(text.contains("**Fix:**"), "{text}");
    assert!(!text.contains("Directory trust model"), "{text}");

    let plain = causes_from_query(
        &work_dir,
        "ordinary words nothing shaped",
        Duration::from_secs(60),
    );
    assert_eq!(plain, "");
}

#[test]
fn run_bounded_gives_none_after_the_deadline_and_some_before_it() {
    let start = Instant::now();
    let timed_out = run_bounded(Duration::from_millis(50), || {
        std::thread::sleep(Duration::from_secs(2));
        1
    });
    assert_eq!(timed_out, None);
    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(run_bounded(Duration::from_secs(2), || 42), Some(42));
}

#[test]
fn a_missing_work_dir_yields_no_section() {
    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("does-not-exist");
    assert_eq!(
        causes_from_query(
            &missing,
            "private_fs::trusted_directory",
            Duration::from_secs(60)
        ),
        ""
    );
}

#[test]
fn a_failed_report_ends_with_the_recorded_causes() {
    let fx = fixture();
    let temp_root = fx.work_dir.parent().unwrap().parent().unwrap();
    write_knowledge_tree(temp_root);

    let job = fx.job(OLD_JOB, JobState::Failed, &["r1"]);
    let failing = outcome(
        "acceptance-0",
        false,
        "  \u{2717} FAILED [criterion 0]: test\n    exit code: 1\n    private_fs::trusted_directory failed",
    );
    let res = result(&job, vec![failing]);

    let text = super::super::finished_text(
        &fx.site(Duration::ZERO, false),
        "abcdef123456",
        &job,
        Some(&res),
    )
    .unwrap();

    assert!(text.contains(CAUSES_HEADING), "{text}");
    assert!(text.ends_with('\n'), "{text:?}");
    let (_, tail) = text.split_once(CAUSES_HEADING).unwrap();
    assert!(
        tail.contains("Private-root tests fail under umask 002"),
        "{tail}"
    );
    assert!(tail.contains("**Prevention:**"), "{tail}");
}

#[test]
fn a_passed_report_has_no_causes_section() {
    let fx = fixture();
    let temp_root = fx.work_dir.parent().unwrap().parent().unwrap();
    write_knowledge_tree(temp_root);

    let job = fx.job(OLD_JOB, JobState::Passed, &["r1"]);
    let ok = outcome("acceptance-0", true, "private_fs::trusted_directory ok");
    let res = result(&job, vec![ok]);

    let text = super::super::finished_text(
        &fx.site(Duration::ZERO, false),
        "abcdef123456",
        &job,
        Some(&res),
    )
    .unwrap();

    assert!(!text.contains(CAUSES_HEADING), "{text}");
}

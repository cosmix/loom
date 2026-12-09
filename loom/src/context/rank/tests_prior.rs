//! Tests for the curated-knowledge-over-prose scoring prior.

use super::rank_fixtures::chunk;
use crate::context::config::RetrievalConfig;
use crate::context::rank::*;
use crate::context::schema::{Channel, KnowledgeChunk};
use crate::fs::knowledge::catalog::prose::PROSE_ID_PREFIX;

fn rank_text(
    text: &str,
    chunks: &[KnowledgeChunk],
    config: &RetrievalConfig,
) -> Vec<RankedCandidate> {
    rank(
        &RankQuery {
            text: text.to_string(),
            ..RankQuery::default()
        },
        chunks,
        Channel::Knowledge,
        config,
    )
}

/// One candidate's score by id, panicking rather than silently skipping when
/// the id is absent — a `find(...).map(...)` that quietly yields `None` would
/// turn "the chunk stopped being a candidate" into a vacuously passing test.
fn score_of(candidates: &[RankedCandidate], id: &str) -> f32 {
    candidates
        .iter()
        .find(|candidate| candidate.id.as_str() == id)
        .unwrap_or_else(|| panic!("no candidate with id {id}: {candidates:?}"))
        .score
}

/// One curated chunk and one prose chunk with identical bodies, so the only
/// thing that can separate them is the prior.
fn curated_and_prose() -> (KnowledgeChunk, KnowledgeChunk) {
    let prose_id = format!("{PROSE_ID_PREFIX}doc/design.md#topic#0");
    (
        chunk("zeta.md#topic#0", "alpha beta", 1),
        chunk(&prose_id, "alpha beta", 1),
    )
}

#[test]
fn curated_outranks_prose_at_equal_evidence() {
    // The curated id ("zeta.md#topic#0") sorts AFTER the prose id
    // ("prose:doc/design.md#topic#0") in plain ascending-string order ('p' <
    // 'z'). That is the point: if the prior were removed, the existing
    // ascending-id tie-break in `by_score_then_id` would put the prose chunk
    // first by accident and this test would still fail loudly, proving the
    // pass is driven by the prior and not by coincidental id ordering.
    let (curated, prose) = curated_and_prose();

    let config = RetrievalConfig::default();
    let got = rank_text("alpha", &[curated.clone(), prose.clone()], &config);

    assert_eq!(got.len(), 2, "both chunks should match 'alpha'");
    assert_eq!(
        got[0].id.as_str(),
        curated.id,
        "curated chunk must outrank the prose chunk at equal evidence"
    );
}

#[test]
fn the_demotion_is_exactly_the_configured_prior_and_leaves_curated_alone() {
    // Calibrated against a zero-prior run rather than against a hard-coded
    // BM25 value: what this test owns is the SIZE and DIRECTION of the
    // adjustment, and spelling out an expected score would silently re-pin the
    // ranking arithmetic that `context/tests/rank.rs` and
    // `context/tests/rank_ladder.rs` exist to pin.
    let (curated, prose) = curated_and_prose();
    let chunks = [curated.clone(), prose.clone()];

    let undemoted = RetrievalConfig {
        knowledge_curated_prior: 0.0,
        ..RetrievalConfig::default()
    };
    // Read per chunk rather than assuming the two score alike: `field_tokens`
    // happens to ignore `id` and `file` (`context/lexical.rs:82`), so these
    // fixtures do score identically today, but nothing here needs that to hold.
    let baseline = rank_text("alpha", &chunks, &undemoted);
    let curated_baseline = score_of(&baseline, &curated.id);
    let prose_baseline = score_of(&baseline, &prose.id);
    assert!(
        prose_baseline > 0.0,
        "the fixture must score something for the subtraction to be visible"
    );

    // Half the undemoted prose score, so the clamp cannot bite and the whole
    // subtraction is observable; the saturating case is the test below.
    let config = RetrievalConfig {
        knowledge_curated_prior: prose_baseline / 2.0,
        ..RetrievalConfig::default()
    };
    let got = rank_text("alpha", &chunks, &config);

    assert!(
        (score_of(&got, &curated.id) - curated_baseline).abs() < 1e-6,
        "a curated score must be untouched by the prior — that is the whole \
         reason this is a demotion and not a bonus"
    );
    assert!(
        (score_of(&got, &prose.id) - (prose_baseline - config.knowledge_curated_prior)).abs()
            < 1e-6,
        "the prose score must drop by exactly the configured prior"
    );
}

#[test]
fn a_saturating_prior_clamps_the_prose_score_at_zero() {
    // A prior far larger than any BM25 score drives the subtraction negative.
    // It must clamp: `fuse::normalized_score` divides by the channel maximum
    // and guards a zero or non-finite divisor but NOT a negative one, so a
    // negative prose score on a prose-only query would invert the entire list
    // (the demotion clamps before fusion).
    let (curated, prose) = curated_and_prose();

    let config = RetrievalConfig {
        knowledge_curated_prior: 500.0,
        ..RetrievalConfig::default()
    };
    let got = rank_text("alpha", &[curated.clone(), prose.clone()], &config);

    assert_eq!(
        got.len(),
        2,
        "the demotion orders candidates, it never un-admits one"
    );
    assert_eq!(
        got[0].id.as_str(),
        curated.id,
        "curated chunk must still rank first with a saturating prior"
    );

    let prose_score = score_of(&got, &prose.id);
    assert!(
        prose_score >= 0.0,
        "the clamp must never let a prose score go negative, got {prose_score}"
    );
    assert!(
        prose_score.abs() < 1e-6,
        "a prior larger than any score must clamp to zero, got {prose_score}"
    );
}

#[test]
fn the_prior_does_not_make_an_unmatched_chunk_a_candidate() {
    // Regression for the doc comment on `prose_demotion`: settling the prior
    // inside the exact-match ladder (rather than after `score_chunk` already
    // decided a chunk is a candidate) would turn every curated chunk into a
    // candidate on every query, even one that matches nothing in it.
    let (curated, prose) = curated_and_prose();

    let config = RetrievalConfig::default();
    let got = rank_text("nothing-in-either-chunk", &[curated, prose], &config);

    assert!(
        got.is_empty(),
        "a query matching neither chunk must yield no candidates, got {got:?}"
    );
}

/// `curated_and_prose` with the prose chunk moved to `file`.
fn prose_at(file: &str) -> KnowledgeChunk {
    let mut prose = curated_and_prose().1;
    prose.file = std::path::PathBuf::from(file);
    prose
}

#[test]
fn plan_prose_is_demoted_by_the_plan_prior_on_top_of_the_prose_prior() {
    let plan = prose_at("doc/plans/briefs/stage/a1.md");
    let design = prose_at("doc/design.md");
    let curated = chunk("zeta.md#topic#0", "alpha beta", 1);
    // The two prose fixtures share an id, so each is ranked in its own call,
    // and the baseline is measured over the same two-chunk corpus: BM25's IDF
    // depends on the corpus size, so a three-chunk baseline would not describe
    // the two-chunk calls.
    let baseline = rank_text(
        "alpha",
        &[curated.clone(), plan.clone()],
        &RetrievalConfig {
            knowledge_curated_prior: 0.0,
            plan_prose_prior: 0.0,
            ..RetrievalConfig::default()
        },
    );
    let undemoted = score_of(&baseline, &plan.id);
    assert!(undemoted > 0.0, "the fixture must score something");

    // Both priors are a quarter of the score, so neither saturates the clamp.
    let config = RetrievalConfig {
        knowledge_curated_prior: undemoted / 4.0,
        plan_prose_prior: undemoted / 4.0,
        ..RetrievalConfig::default()
    };
    let plan_only = rank_text("alpha", &[curated.clone(), plan.clone()], &config);
    let design_only = rank_text("alpha", &[curated.clone(), design], &config);

    assert!(
        (score_of(&plan_only, &plan.id) - undemoted / 2.0).abs() < 1e-6,
        "plan prose loses the curated prior and the plan prior"
    );
    assert!(
        (score_of(&design_only, &plan.id) - undemoted * 0.75).abs() < 1e-6,
        "prose outside the plans directory loses only the curated prior"
    );
    assert!(
        (score_of(&plan_only, &curated.id) - score_of(&baseline, &curated.id)).abs() < 1e-6,
        "a curated chunk keeps its rank"
    );
}

#[test]
fn a_zero_plan_prior_leaves_plan_prose_at_the_prose_demotion() {
    let plan = prose_at("doc/plans/PLAN-x.md");
    let design = prose_at("doc/design.md");
    let config = RetrievalConfig {
        plan_prose_prior: 0.0,
        ..RetrievalConfig::default()
    };

    let as_plan = rank_text("alpha", std::slice::from_ref(&plan), &config);
    let as_design = rank_text("alpha", std::slice::from_ref(&design), &config);

    assert!(
        (score_of(&as_plan, &plan.id) - score_of(&as_design, &design.id)).abs() < 1e-6,
        "with the plan prior at zero the setting must be read, not a built-in constant"
    );
}

#[test]
fn the_plans_directory_follows_the_configured_docs_root() {
    let plan = prose_at("handbook/plans/PLAN-x.md");
    let score_with = |plans_dir: &str, plan_prose_prior: f32| {
        let config = RetrievalConfig {
            plans_dir: std::path::PathBuf::from(plans_dir),
            plan_prose_prior,
            // Zero so the default curated prior (larger than this fixture's
            // whole BM25 score) cannot clamp every case to zero.
            knowledge_curated_prior: 0.0,
            ..RetrievalConfig::default()
        };
        score_of(
            &rank_text("alpha", std::slice::from_ref(&plan), &config),
            &plan.id,
        )
    };
    let undemoted = score_with("handbook/plans", 0.0);
    let half = undemoted / 2.0;
    let at_default = score_with("doc/plans", half);
    let relocated = score_with("handbook/plans", half);

    assert!(undemoted > 0.0, "the fixture must score something");
    assert!(
        (at_default - undemoted).abs() < 1e-6,
        "prose outside the configured plans directory skips the plan prior"
    );
    assert!(
        (relocated - half).abs() < 1e-6,
        "prose under the configured plans directory takes the plan prior"
    );
}

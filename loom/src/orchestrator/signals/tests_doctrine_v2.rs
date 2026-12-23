//! Plan-version-2 doctrine pins (DESIGN D16), split out of `tests_doctrine.rs`
//! to keep that file under the line-count ceiling.
//!
//! - BLOCK-E (the review order): the review section a v2 stage's signal renders
//!   (`v2_section_review.rs`) and `skills/loom-orchestration/SKILL.md`.
//! - Every test-runner adapter is named in the language skill its language
//!   routes to, so a contract author reading that skill finds the adapter.
//! - The plan-writer skill routes v2 authors to `loom project detect` and the
//!   contracts reference.
//!
//! - BLOCK-F (when the stage cannot finish): the standard, integration-verify
//!   and knowledge-distill stable prefixes.
//!
//! BLOCK-E is defined here rather than in `tests_doctrine_blocks.rs`, as BLOCK-C
//! is in `tests_doctrine_waiting.rs`: that file is a private child of
//! `tests_doctrine`, so a sibling module cannot reach its constants.

use std::fs;
use std::path::Path;

use super::test_prose::{ORCHESTRATION_SKILL, PLAN_WRITER_SKILL};
use super::v2_section::append_v2_section;
use crate::models::stage::{Stage, StageType};
use crate::testrun::{languages, registry};

const V2_CONTRACTS: &str =
    include_str!("../../../../skills/loom-plan-writer/references/v2-contracts.md");
const BOOKEND_STAGES: &str =
    include_str!("../../../../skills/loom-plan-writer/references/bookend-stages.md");

/// The language skills, read at run time: which skill an adapter needs is only
/// known once `registry::all()` has been walked.
const SKILLS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../skills");

/// BLOCK-E - the plan-v2 review order, verbatim (DESIGN D16). The v2 review
/// section of a stage signal and the orchestration skill carry it byte for byte.
const BLOCK_E: &str = "**Review order (plan v2):** review comes first and the gate after it. One fix worker handles all findings of a round, then one re-review on the follow-up model, until the review is clean. Then read `loom check <stage-id>` (the daemon also starts the gate itself when workers return), run `loom check <stage-id> --static`, commit and complete. A failed criterion goes to a fix worker and back through re-review before the gate is read again. `loom stage complete` verifies every criterion from the recorded results. After the final round, code edits including formatting need re-review. Two kinds of file need none: an intact frozen file while the latest unscoped round is on the current merge base, and prose markdown outside skills/, agents/, commands/, loom-hooks/, .claude/, .codex/, tests/, fixtures/ and guidance/ whose name does not start with CLAUDE or AGENTS. Every other edit, comments and blank lines included, needs re-review. Commits do not change it.";

/// BLOCK-F - when the stage cannot finish, verbatim. The standard,
/// integration-verify and knowledge-distill stable prefixes carry it byte for
/// byte; the orchestration skill, which those sessions load, does not repeat it.
const BLOCK_F: &str = "**When the stage cannot finish.** Fix what you can. Dispute wrong criteria, wiring, contracts, findings or test-integrity events: `loom stage dispute-criteria` (`--field` for wiring, wiring-tests, artifacts, impact-tests), `dispute-contract` (`--replacement <file>=<path>` for each frozen file you replace; loom names that file's contracts), `dispute-findings` or `dispute-integrity`. File each kind with its own command (a round's findings in one), one after another, then run `loom stage verdict <stage-id> --wait 540` once, in the foreground, shell timeout above 540 s. It waits for your filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict; run it again while it prints `pending`. If the verdict changes nothing, loom reruns completion on your last-completed tree and completes on a pass. Never undo, weaken or defer correct work to avoid filing. Dispute environment-only failures (network, git metadata, timeout, sandbox) in one `loom stage dispute-criteria` filing (repeat `--criterion-index <n>`). `loom stage block <stage-id> \"<what is needed and why>\"` is for needs only a person can meet. A disputable failure in the latest `loom stage complete` bars it. Before a dispute, commit and run `loom stage complete`. A commit the repository's hook refuses: fix what the hook names; it outranks a plan instruction, and a ratchet-file entry may always be lowered or removed. Record the deviation with `loom memory decision`. A refused commit never stops a filing. Never end a turn asking the operator to act mid-stage.";

/// The body of the `## <heading>` section of `markdown`: everything after the
/// heading line up to the next level-2 heading or the end. `None` when no line
/// is exactly that heading.
fn section<'a>(markdown: &'a str, heading: &str) -> Option<&'a str> {
    let marker = format!("## {heading}\n");
    let start = markdown
        .match_indices(&marker)
        .map(|(index, _)| index)
        .find(|&index| index == 0 || markdown[..index].ends_with('\n'))?;
    let body = &markdown[start + marker.len()..];
    let end = body.find("\n## ").map_or(body.len(), |index| index + 1);
    Some(&body[..end])
}

#[test]
fn block_e_agrees_across_every_surface() {
    let work_dir = tempfile::tempdir().expect("create a temporary work dir");
    let stage = Stage {
        id: "doctrine".to_string(),
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Stage::default()
    };
    let mut signal = String::new();
    append_v2_section(&mut signal, &stage, work_dir.path());
    let review = section(&signal, "Review Gate")
        .expect("a v2 standard stage's signal renders a `## Review Gate` section");
    for text in [review, ORCHESTRATION_SKILL] {
        assert!(text.contains("models.code_reviewer_followup_model"));
        assert!(text.contains("ONE fix worker before ONE re-review on the follow-up model"));
    }

    for (label, text) in [
        ("the v2 review section of a standard stage signal", review),
        ("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
    ] {
        assert!(
            text.contains(BLOCK_E),
            "{label} does not carry BLOCK-E verbatim. The plan-v2 review order must be \
             byte-identical wherever it appears; reword one copy and you must reword all \
             of them. Expected to find:\n{BLOCK_E}"
        );
    }
}

#[test]
fn block_f_agrees_across_every_surface() {
    for (label, text) in [
        (
            "the standard stable prefix",
            super::cache::generate_stable_prefix(),
        ),
        (
            "the integration-verify stable prefix",
            super::cache::generate_integration_verify_stable_prefix(),
        ),
        (
            "the knowledge-distill stable prefix",
            super::cache::generate_knowledge_distill_stable_prefix(),
        ),
    ] {
        assert!(
            text.contains(BLOCK_F),
            "{label} does not carry BLOCK-F verbatim. The stage exit doctrine must be \
             byte-identical wherever it appears; reword one copy and you must reword all \
             of them. Expected to find:\n{BLOCK_F}"
        );
    }
}

/// A verdict that changes nothing lets the daemon complete the stage while it keeps the
/// waiting session.
#[test]
fn verdict_completion_doctrine_agrees_across_every_surface() {
    let prefix = super::cache::generate_stable_prefix();
    for (label, text, needle) in [
        (
            "skills/loom-plan-writer/SKILL.md",
            PLAN_WRITER_SKILL,
            "while the session that waited keeps waiting",
        ),
        (
            "references/v2-contracts.md",
            V2_CONTRACTS,
            "while the session that waited keeps waiting",
        ),
        (
            "skills/loom-orchestration/SKILL.md",
            ORCHESTRATION_SKILL,
            "lets the daemon complete a passing tree",
        ),
        (
            "the standard stable prefix",
            prefix.as_str(),
            "loom reruns completion on your last-completed tree",
        ),
    ] {
        assert!(
            text.contains(needle),
            "{label} must say that a verdict changing nothing lets loom complete the stage; \
             expected: {needle}"
        );
        for stale in [
            "the daemon starts a fresh session with the verdict, so the agent never waits on it",
            "the daemon restarts with the verdict",
            "the daemon starts a fresh one with the verdict",
            concat!("a failing rerun starts ", "a fresh session"),
        ] {
            assert!(
                !text.contains(stale),
                "{label} still says every verdict starts a fresh session: {stale}"
            );
        }
    }
}

#[test]
fn every_adapter_is_named_in_its_language_skill() {
    let adapters = registry::all();
    assert!(
        !adapters.is_empty(),
        "no test-runner adapter is registered; this test would check nothing"
    );
    let mut missing = Vec::new();
    for adapter in adapters {
        let skill = languages::skill_for(adapter.language());
        let path = Path::new(SKILLS_DIR).join(&skill).join("SKILL.md");
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        let named = section(&text, "Loom Test Runner Adapter")
            .is_some_and(|body| body.contains(&format!("`{}`", adapter.name())));
        if !named {
            missing.push(format!(
                "`{}` ({}) in skills/{skill}/SKILL.md",
                adapter.name(),
                adapter.language()
            ));
        }
    }
    assert!(
        missing.is_empty(),
        "every adapter must be named, in backticks, inside the `## Loom Test Runner \
         Adapter` section of the skill its language routes to. Missing:\n  - {}",
        missing.join("\n  - ")
    );
}

#[test]
fn plan_writer_skill_names_project_detect() {
    for needle in ["loom project detect", "references/v2-contracts.md"] {
        assert!(
            PLAN_WRITER_SKILL.contains(needle),
            "skills/loom-plan-writer/SKILL.md must name `{needle}`: v2 plan authors \
             detect each package's adapter with it and write contracts from that reference"
        );
    }
}

#[test]
fn v2_contracts_reference_describes_the_statement_detector() {
    let enforced = section(V2_CONTRACTS, "5. What completion enforces in v2")
        .expect("v2-contracts.md keeps its `## 5. What completion enforces in v2` section");
    for needle in ["assertion statement", "loosens", "loom hook reviewer-brief"] {
        assert!(
            enforced.contains(needle),
            "v2-contracts.md Section 5 must describe the test-integrity detector: missing `{needle}`"
        );
    }
}

#[test]
fn bookend_stages_lists_the_signals_review_dimensions() {
    for needle in ["performance", "build/test/sandbox"] {
        assert!(
            BOOKEND_STAGES.contains(needle),
            "bookend-stages.md must list the review dimensions the signal injects: missing `{needle}`"
        );
    }
    assert!(
        !BOOKEND_STAGES.contains("test coverage"),
        "bookend-stages.md must not name a `test coverage` review dimension the signal does not inject"
    );
}

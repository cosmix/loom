//! Cross-surface consistency tests for the shared agent-doctrine blocks.
//!
//! Doctrines duplicated across surfaces owned by DIFFERENT stages, in
//! DIFFERENT languages, so no compiler or linter relates them. If the copies
//! drift, one surface teaches a rule the others contradict, and a subagent
//! obeying the wrong copy is blocked by a hook with no allowed alternative.
//!
//! - BLOCK-A (the no-verify rule): the signal prefixes from `cache.rs`, the
//!   subagent preamble `loom-hooks/_subagent-preamble.txt` that
//!   `subagent-start.sh` delivers to typed subagents, and the stderr of
//!   `loom hook run subagent-verify-guard`.
//! - BLOCK-B (the model playbook): `skills/loom-orchestration/SKILL.md`
//!   (Rule 7) and `skills/loom-plan-writer/SKILL.md`.
//! - BLOCK-C (subagent-waiting): pinned in the sibling
//!   `tests_doctrine_waiting.rs`; emitted-signal doctrine is pinned in
//!   `tests_doctrine_prefixes.rs` - both splits keep files under budget.
//! - BLOCK-D (the subagent context-ceiling rule): the preamble file and the
//!   emitted signal (`cache.rs`'s `append_subagent_ceiling_block`). Subagents
//!   without the hook's literal `SUBAGENT CEILING REACHED` line were observed
//!   confabulating a ceiling from prose alone.
//!
//! Singular surfaces are embedded with `include_str!`, so moving one is a COMPILE
//! error; the growing `agents/` roster is scanned. BLOCK-A's ABSENCE from the
//! knowledge prefixes is pinned by `cache.rs`'s own tests.

use std::fs;
use std::path::{Path, PathBuf};

use super::cache::{
    generate_integration_verify_stable_prefix, generate_knowledge_distill_stable_prefix,
    generate_knowledge_stable_prefix, generate_stable_prefix,
};
use super::format::format_codex_implementers_section;
use super::test_prose::{CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL};
use crate::codex::CodexLane;
use crate::fs::permissions::constants::HOOK_SUBAGENT_PREAMBLE;
use crate::hooks::guard::verify::subagent_verify::SUBAGENT_VERIFY_MESSAGE;
use crate::models::stage::{Implementer, Implementers};

const PREAMBLE_LABEL: &str = "loom-hooks/_subagent-preamble.txt";

/// Repo root, resolved from the crate directory at compile time.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("loom/ always has a parent - the repo root")
        .to_path_buf()
}

/// Every `agents/*.md` file, read at run time.
///
/// Deliberately a DIRECTORY SCAN rather than a hand-written `include_str!` list:
/// the agent roster grows (this plan alone added `loom-advisor.md`), and a list
/// maintained by hand would quietly stop covering the newest file - which is
/// exactly the surface most likely to be written from a stale template.
fn agent_definitions() -> Vec<(String, String)> {
    let dir = repo_root().join("agents");
    let mut found: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .map(|entry| entry.expect("readable dir entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .map(|path| {
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
            (
                format!("agents/{}", path.file_name().unwrap().to_string_lossy()),
                text,
            )
        })
        .collect();
    found.sort();

    assert!(
        !found.is_empty(),
        "no agent definitions found in {} - a directory scan that silently \
         matches nothing is a test that silently checks nothing",
        dir.display()
    );
    found
}

#[path = "tests_doctrine_blocks.rs"]
mod blocks;
use blocks::{BLOCK_A, BLOCK_B, BLOCK_D};

/// Every static guidance surface pasted into a subagent prompt, as (label, text).
fn guidance_surfaces() -> Vec<(String, String)> {
    let mut surfaces = vec![
        (
            "CLAUDE.md.template".to_string(),
            CLAUDE_MD_TEMPLATE.to_string(),
        ),
        (
            "skills/loom-plan-writer/SKILL.md".to_string(),
            PLAN_WRITER_SKILL.to_string(),
        ),
        (
            "skills/loom-orchestration/SKILL.md".to_string(),
            ORCHESTRATION_SKILL.to_string(),
        ),
        (
            PREAMBLE_LABEL.to_string(),
            HOOK_SUBAGENT_PREAMBLE.to_string(),
        ),
    ];
    surfaces.extend(agent_definitions());
    surfaces
}

#[test]
fn block_a_agrees_across_every_surface() {
    let signal_prefix = generate_stable_prefix();
    let iv_prefix = generate_integration_verify_stable_prefix();

    for (label, text) in [
        ("signal stable prefix", signal_prefix.as_str()),
        (PREAMBLE_LABEL, HOOK_SUBAGENT_PREAMBLE),
        (
            "loom hook run subagent-verify-guard",
            SUBAGENT_VERIFY_MESSAGE,
        ),
    ] {
        assert!(
            text.contains(BLOCK_A),
            "{label} does not carry BLOCK-A verbatim. The no-verify rule must be \
             byte-identical on every surface an agent reads it from; reword one \
             and you must reword all of them. Expected to find:\n{BLOCK_A}"
        );
    }

    // Integration-verify is exempt from the test rule: its full runs go through
    // `loom check integration-verify`, so its prefix carries the override and
    // never BLOCK-A.
    assert!(
        !iv_prefix.contains("VERIFICATION IS THE MAIN AGENT'S JOB")
            && !iv_prefix.contains("Run the tests for the code YOU wrote"),
        "the integration-verify prefix must not carry BLOCK-A"
    );
}

#[test]
fn block_b_agrees_across_every_surface() {
    assert!(
        ORCHESTRATION_SKILL.contains(BLOCK_B),
        "orchestration must own the model playbook"
    );
    assert!(
        PLAN_WRITER_SKILL.contains("../loom-orchestration/SKILL.md#rule-7--model-allocation"),
        "plan writer must reference the model policy owner"
    );
    assert!(
        !PLAN_WRITER_SKILL.contains(BLOCK_B),
        "plan writer must not duplicate the model playbook"
    );

    // BLOCK-B names the codex lane's model and effort as prose literals, so
    // equality with the surfaces above is not enough: editing the constants in
    // codex.rs would leave every surface agreeing on a RETIRED model and this
    // test still green. Pin the prose to the constants the signal interpolates.
    assert!(
        BLOCK_B.contains(crate::codex::CODEX_IMPLEMENTER_MODEL_TERRA),
        "BLOCK-B must name CODEX_IMPLEMENTER_MODEL_TERRA ({}); update every surface \
         when the constant changes",
        crate::codex::CODEX_IMPLEMENTER_MODEL_TERRA
    );
    assert!(
        BLOCK_B.contains(crate::codex::CODEX_IMPLEMENTER_MODEL_LUNA),
        "BLOCK-B must name CODEX_IMPLEMENTER_MODEL_LUNA ({}); update every surface \
         when the constant changes",
        crate::codex::CODEX_IMPLEMENTER_MODEL_LUNA
    );
    assert!(
        BLOCK_B.contains(&format!(
            "CODEX (effort {})",
            crate::codex::CODEX_IMPLEMENTER_EFFORT
        )),
        "BLOCK-B must name CODEX_IMPLEMENTER_EFFORT ({}); update every surface \
         when the constant changes",
        crate::codex::CODEX_IMPLEMENTER_EFFORT
    );
}

#[test]
fn block_b_names_codex_sol() {
    assert!(
        BLOCK_B.contains(crate::codex::CODEX_IMPLEMENTER_MODEL_SOL),
        "BLOCK-B must name CODEX_IMPLEMENTER_MODEL_SOL ({}); update every surface \
         when the constant changes",
        crate::codex::CODEX_IMPLEMENTER_MODEL_SOL
    );
}

#[test]
fn block_b_names_codex_astra() {
    assert!(
        BLOCK_B.contains(crate::codex::CODEX_IMPLEMENTER_MODEL_ASTRA),
        "BLOCK-B must name CODEX_IMPLEMENTER_MODEL_ASTRA ({}); update every surface \
         when the constant changes",
        crate::codex::CODEX_IMPLEMENTER_MODEL_ASTRA
    );
}

#[test]
fn block_d_agrees_across_every_surface() {
    let signal_prefix = generate_stable_prefix();
    let iv_prefix = generate_integration_verify_stable_prefix();

    for (label, text) in [
        ("signal stable prefix", signal_prefix.as_str()),
        ("signal integration-verify prefix", iv_prefix.as_str()),
        (PREAMBLE_LABEL, HOOK_SUBAGENT_PREAMBLE),
    ] {
        assert!(
            text.contains(BLOCK_D),
            "{label} does not carry BLOCK-D verbatim. The subagent \
             context-ceiling rule must be byte-identical on every surface a \
             subagent reads it from. Expected to find:\n{BLOCK_D}"
        );
    }

    // The literal hook string, spelled exactly as `loom-hooks/post-tool-use.sh`
    // emits it - a paraphrase here would leave a subagent unable to
    // recognize the ONE signal that means it has actually reached the
    // ceiling.
    assert!(
        BLOCK_D.contains("SUBAGENT CEILING REACHED:"),
        "BLOCK-D must quote the hook's literal `SUBAGENT CEILING REACHED:` \
         line verbatim, or a subagent has no falsifiable way to tell a real \
         ceiling report from its own inference"
    );

    // Documentation stages (knowledge, knowledge-distill) never spawn
    // subagents, so BLOCK-D must not leak into their prefixes.
    let knowledge_prefix = generate_knowledge_stable_prefix();
    let distill_prefix = generate_knowledge_distill_stable_prefix();
    for (label, text) in [
        ("signal knowledge prefix", knowledge_prefix.as_str()),
        ("signal knowledge-distill prefix", distill_prefix.as_str()),
    ] {
        assert!(
            !text.contains(BLOCK_D),
            "{label} must not carry BLOCK-D: this stage type runs single-agent \
             with no subagents spawned"
        );
    }
}

/// The signal names the navigation kit included in each native worker's prompt.
#[test]
fn codex_navigation_kit_signal_doctrine_names_the_kit() {
    let implementers = Implementers::new(vec![Implementer::Codex]);
    let content = format_codex_implementers_section(&implementers, &CodexLane::Native);

    for needle in [
        "loom map --find-all",
        "loom map --outline",
        "loom map --impact",
        "loom knowledge context --query",
        "AGENTS.md",
    ] {
        assert!(
            content.contains(needle),
            "the Codex Implementers section must name {needle:?}"
        );
    }
}

#[path = "tests_doctrine/verify_guidance.rs"]
mod verify_guidance;

// STABLE-PREFIX / emitted-signal doctrine tests (settled-completion, the subagent-budget
// cadence framing, KNOWLEDGE_CONSUMPTION_CONTRACT) live in tests_doctrine_prefixes.rs;
// brief-rendering in tests_brief.rs.

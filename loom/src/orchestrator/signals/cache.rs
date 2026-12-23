use crate::utils::sha256_hex;

use super::helpers::{
    append_commit_timing_rules, append_completion_rules, append_knowledge_commit_bullet,
    append_knowledge_commit_header, append_knowledge_mission, append_settled_completion_rules,
    CONTEXT_CEILING_HANDOFF,
};

mod blocks;
use blocks::{
    append_adversarial_review, append_execution_rules_header, append_gate_completion_header,
    append_isolation_boundaries_simple, append_no_verify_block, append_path_boundaries,
    append_review_dimension_details, append_subagent_ceiling_block, LOAD_ORCHESTRATION_SKILL,
};
mod distill_ordering;
use distill_ordering::append_memory_ordering_doctrine;
// Re-exported so `cache::KNOWLEDGE_CONSUMPTION_CONTRACT` keeps resolving for
// existing callers (e.g. `tests_doctrine_prefixes.rs`) after the move; a
// lib-only build never compiles that `#[cfg(test)]` caller, hence the allow
// (same pattern as `format/mod.rs`'s `extract_tasks_from_description`).
#[allow(unused_imports)]
pub(crate) use blocks::KNOWLEDGE_CONSUMPTION_CONTRACT;

/// Metrics about a generated signal for debugging and optimization
#[derive(Debug, Clone, Default)]
pub struct SignalMetrics {
    /// Total size of the signal in bytes
    pub signal_size_bytes: usize,
    /// Estimated token count (approximate: bytes / 4)
    pub estimated_tokens: usize,
    /// SHA-256 hash of the stable prefix for cache debugging
    pub stable_prefix_hash: String,
    /// Size of stable prefix in bytes
    pub stable_prefix_bytes: usize,
    /// Size of semi-stable section in bytes
    pub semi_stable_bytes: usize,
    /// Size of dynamic section in bytes
    pub dynamic_bytes: usize,
    /// Size of recitation section in bytes
    pub recitation_bytes: usize,
}

impl SignalMetrics {
    /// Compute metrics from signal sections
    pub fn from_sections(stable: &str, semi_stable: &str, dynamic: &str, recitation: &str) -> Self {
        let stable_bytes = stable.len();
        let semi_stable_bytes = semi_stable.len();
        let dynamic_bytes = dynamic.len();
        let recitation_bytes = recitation.len();
        let total_bytes = stable_bytes + semi_stable_bytes + dynamic_bytes + recitation_bytes;

        Self {
            signal_size_bytes: total_bytes,
            estimated_tokens: total_bytes / 4,
            stable_prefix_hash: compute_hash(stable),
            stable_prefix_bytes: stable_bytes,
            semi_stable_bytes,
            dynamic_bytes,
            recitation_bytes,
        }
    }
}

/// Compute SHA-256 hash of content, returning first 16 hex characters
pub fn compute_hash(content: &str) -> String {
    sha256_hex(content.as_bytes())[..16].to_owned()
}

// ── Shared content blocks ────────────────────────────────────────────
// The `append_*` helpers live in `cache/blocks.rs`; this keeps only what the generators need.

/// Gate/review pairs interpolated into `append_commit_timing_rules` — one per
/// stage family (code-producing vs. documentation) — so the argument strings
/// are defined once rather than repeated at each of the two call sites.
const CODE_STAGE_GATE: &str = "the stage's gate passed on the final tree";
const IV_STAGE_GATE: &str =
    "the stage's full `loom check integration-verify` passed on the final tree";
const CODE_STAGE_REVIEW: &str =
    "The mini adversarial code review has RETURNED clean, every finding FIXED.";
const DOC_STAGE_GATE: &str = "this stage's acceptance criteria";
const DOC_STAGE_REVIEW: &str = "You have re-read every knowledge file you wrote: nothing stale left standing, no duplicate headings.";
/// What the commit doctrine sentence stages: a code stage's own files, or the
/// knowledge directory (the knowledge signal never carries the generic placeholder).
const FILES: &str = "<specific-files>";
const KNOWLEDGE: &str = "doc/loom/knowledge/";

// ── Prefix generators ────────────────────────────────────────────────

/// Stable prefix content that rarely changes (Manus KV-cache pattern)
pub fn generate_stable_prefix() -> String {
    let mut content = String::new();

    content.push_str("## Worktree Context\n\n");
    content.push_str("**Isolation Boundaries (STRICT):** this signal is self-contained; you are **CONFINED** here — **STAY IN THIS WORKTREE**, no `git -C`, no `cd ../..`. Your branch merges after `loom stage complete`.\n\n");

    append_path_boundaries(&mut content);

    content.push_str(
        "**working_dir Reminder:** Criteria run from `WORKTREE + working_dir` (see Target for the exact path).\n\n",
    );

    append_execution_rules_header(&mut content);
    content.push_str(LOAD_ORCHESTRATION_SKILL);
    append_no_verify_block(&mut content);
    append_subagent_ceiling_block(&mut content);
    append_adversarial_review(&mut content);

    append_gate_completion_header(&mut content);
    append_commit_timing_rules(&mut content, CODE_STAGE_GATE, CODE_STAGE_REVIEW, FILES);
    append_completion_rules(&mut content);

    content
}

const INTEGRATION_VERIFY_OVERRIDE: &str = "⚠️ **INTEGRATION-VERIFY OVERRIDE — the standard-stage test rule does NOT apply here:**\n\n\
         Here every full run goes through \
         `loom check integration-verify [--criterion <n>]`, never a bare test runner. \
         `loom check integration-verify` carries the COMPLETE suite \
         (every acceptance criterion the plan gives this stage: the project's own build, test, lint and format commands, in whatever language it uses). \
         The daemon starts that gate with the session; read its result only once review is clean. After a fix only the checks that failed run again, and `loom stage complete` confirms once by running every check on the final tree unless a run that executed every check already passed on it. `loom check integration-verify` returns the gate's current result and runs nothing on an unchanged tree; an edit voids a running check. Read all \
         stderr per immutable tree, environment, and criterion contract. Give the build/test verifier the check summaries \
         and evidence pointers. Reviewers inspect independently and run no check. That build/test/sandbox verifier \
         runs `loom check integration-verify` itself, always with `--criterion <n>`: a full run from a subagent is refused. On one tree the first request runs; a covered \
         request joins it; an uncovered one from the same session waits and runs with the other waiting selections, so its verdict can list criteria it did not select; later requests return the recorded result. Add targeted checks; those are additional \
         evidence, never a substitute for the canonical gate. Record command, real exit, criterion verdict, \
         input/contract identity, elapsed time, and an evidence pointer when available. A missing receipt \
         means run the check. After fixes the orchestrator re-evaluates invalidated checks; only the failed \
         checks run again, and stale evidence never waives a failing gate.\n\n";

/// Stable prefix for integration-verify stages (final quality gate)
pub fn generate_integration_verify_stable_prefix() -> String {
    let mut content = String::new();

    // Integration-verify header
    content.push_str("## Integration Verification Context\n\n");
    content.push_str(
        "You are running an **integration-verify stage** - the **FINAL QUALITY GATE** before merge.\n\n",
    );

    content.push_str("**ZERO TOLERANCE FOR ISSUES:** **ALL** compiler warnings, linter errors, test failures, and IDE warnings must be FIXED, not suppressed. **NOTHING** is \"pre-existing\", \"out of scope\", or \"too trivial\" — every issue is YOUR issue.\n\n");

    content.push_str("**Your Mission:** **REVIEW** code for quality, security, and correctness; **FIX** every warning and error; **VERIFY** all acceptance criteria pass; **TEST** the feature end-to-end.\n\n");

    // Mini adversarial code review — the six required dimensions, stated up front
    append_adversarial_review(&mut content);
    append_review_dimension_details(&mut content);

    // Isolation + path boundaries (shared)
    append_isolation_boundaries_simple(&mut content);
    append_path_boundaries(&mut content);

    append_execution_rules_header(&mut content);
    content.push_str(LOAD_ORCHESTRATION_SKILL);
    content.push_str(INTEGRATION_VERIFY_OVERRIDE);
    append_subagent_ceiling_block(&mut content);

    content.push_str("**Completion:**\n");
    append_commit_timing_rules(&mut content, IV_STAGE_GATE, CODE_STAGE_REVIEW, FILES);
    content.push_str(
        "- **Fix ALL issues** - do not mark complete with any warnings or errors remaining\n",
    );
    append_completion_rules(&mut content);

    content.push_str("Knowledge distillation is handled by a separate knowledge-distill stage that runs after this stage.\n\n");

    content
}

/// Stable prefix for knowledge-distill stages (runs in worktree, after integration-verify)
pub fn generate_knowledge_distill_stable_prefix() -> String {
    let mut content = String::new();

    // Knowledge Distillation header
    content.push_str("## Knowledge Distillation Context\n\n");
    content.push_str(
        "You are running a **knowledge-distill stage** that runs AFTER integration-verify, in its own worktree.\n\n",
    );
    content.push_str("Your purpose is to **distill stage memories into permanent knowledge** and **generate the review document**.\n");
    content.push_str(
        "Memories that are not distilled into knowledge are LOST when the plan completes.\n\n",
    );

    append_distill_gather_steps(&mut content);
    append_distill_write_steps(&mut content);

    // Distillation is single-agent work: the curator holds the whole picture.
    content.push_str("**Work single-agent — do NOT spawn subagents:**\n\n");
    content.push_str("Distillation is a linear read-synthesize-write pass and coherence comes from ONE curator holding the whole picture. No gathering agents, no reviewers, no fan-out: you are the only writer, so synthesize, dedupe across categories, and run every `loom knowledge update` yourself. Manage context by leaning on the memories rather than the diff.\n\n");

    content.push_str("**Do NOT modify the project's CLAUDE.md** — it is the user's file. ALL system knowledge goes to `loom knowledge update`.\n\n");

    // Isolation + path boundaries (shared)
    append_isolation_boundaries_simple(&mut content);
    append_path_boundaries(&mut content);

    append_execution_rules_header(&mut content);

    content.push_str("**Completion:**\n");
    append_commit_timing_rules(&mut content, DOC_STAGE_GATE, DOC_STAGE_REVIEW, FILES);
    append_completion_rules(&mut content);

    content
}

fn append_distill_gather_steps(content: &mut String) {
    content.push_str("**Knowledge Distillation Workflow:**\n\n");
    append_memory_ordering_doctrine(content);
    content.push_str("1. Run `loom memory pending --group` and work the groups in order: corrections (apply\n   each with `replace-section` against the printed target), then mistakes, decisions,\n   other. When a mistake is a recurrence of one already in the tree, record a proposal\n   for a hook or a `loom plan verify` check in `concerns.md` instead of another\n   paragraph, and resolve the memory as `merged`.\n");
    content.push_str("2. **RECORD your findings** — As you review code and verify, record your own\n   discoveries to `loom memory` (bugs found, security issues, architectural\n   insights, test gaps). These are just as valuable as implementation memories.\n");
    content.push_str("3. Read ALL stage memories (including yours): `loom memory show --all`\n");
    content.push_str(
        "4. Memories are CANDIDATE evidence, not proof — every stage was instructed to record its\n",
    );
    content.push_str(
        "   insights, but a memory is a claim until it is checked. Before writing any code-grounded\n",
    );
    content.push_str(
        "   claim into knowledge, verify it against the FINAL tree: `loom map --find-all <symbol>`\n",
    );
    content.push_str(
        "   or `loom knowledge context --query \"<question>\"` to locate the named lines, then read\n",
    );
    content.push_str(
        "   just those lines — do NOT re-read the whole diff; that is what fills your context.\n",
    );
}

fn append_distill_write_steps(content: &mut String) {
    content
        .push_str("5. **DISTILL** all memories into `loom knowledge` — synthesize insights from\n");
    content.push_str("   ALL stages (implementation AND your own verification findings):\n");
    content.push_str("   - `architecture` — new components, data flows, integration points\n");
    content.push_str("   - `entry-points` — new files, commands, endpoints added\n");
    content.push_str("   - `patterns` — patterns introduced or discovered during implementation\n");
    content.push_str(
        "   - `conventions` — coding conventions learned from user feedback or code review\n",
    );
    content.push_str("   - `mistakes` — errors made, written as ACTIONABLE PREVENTION RULES: what was misleading, how to detect it, what to do instead. If 2+ stages hit the same mistake, it is a systemic issue — document the root cause\n");
    content.push_str("   - `stack` — new dependencies, tooling changes\n");
    content.push_str("   - `concerns` — tech debt introduced, known issues\n");
    content.push_str("   **Tier routing:** tier-1 files are summaries, not archives. A section under ~40 lines goes inline; a longer one goes to a topic file (`loom knowledge update <category>/<slug> \"...\"`) with a 2-4 line summary plus link left behind. `INDEX.md` is regenerated automatically on every `loom knowledge update` — there is NO index step to run. A new topic also gets `loom knowledge annotate <category>/<slug> --blurb \"<80 chars max>\"`; end with `loom knowledge check`.\n");
    content.push_str("6. DO NOT blindly copy memory entries — synthesize and curate\n   **No personal data:** memories often quote tool output. Before each write, replace usernames, email addresses, home directories and other machine-specific absolute paths (`/home/<user>/...`, `/tmp/claude-<uid>/...` scratch paths), private project names, hostnames and secrets with repository-relative paths or placeholders (`/home/user/...`). A section already in the tree that carries any of them is stale: correct it with `replace-section` in the corrections pass.\n");
    content.push_str("7. **CORRECTIONS PASS — run it BEFORE the step-5 writes.** Sweep `loom memory show --all` for entries starting `stale-knowledge:` and apply EVERY one, plus anything else you find stale. An unapplied `stale-knowledge:` memory is a correction LOST when this plan completes, and the falsehood is quoted into every later Knowledge Brief. Correct IN PLACE with `loom knowledge replace-section <file> \"<heading>\" \"<corrected body>\"` (body WITHOUT its `## ` heading line) — never `loom knowledge update`, which APPENDS. When no heading matches, `replace-section` appends and SAYS so: read that line, or the stale text is still standing. While in a section, also rewrite any history you find there — dated headings, \"was\"/\"used to\" language, a change log — into current-state text with `replace-section`; move the lesson to a `mistakes` topic when it carries one, and leave the current-state entry linking to it instead of retelling it.\n");
    content.push_str("8. **RECEIPT PROTOCOL — every memory event gets exactly one outcome:**\n");
    content.push_str("   a. `loom memory show --all --json` to get every entry's id.\n");
    content.push_str("   b. For EVERY Note/Decision/Question entry, record its outcome: `loom memory resolve <id> --outcome promoted --target <file#heading>` right after the `loom knowledge update`/`replace-section` call that used it; `merged` when it folded into an existing section instead of a new one; `discarded --reason \"...\"` when it is a duplicate, regenerable, or wrong; `deferred --reason \"...\"` when it needs evidence not available now.\n");
    content.push_str("   c. Run every `loom memory resolve` in the foreground with its stdout unfiltered: no `> file`, no `| tail`, no script file, no `run_in_background`. The relay hook records a resolve when it sees that command's `LOOM_RELAY_V1` line; one it missed is only picked up after the next foreground `loom memory` write command. A loop of resolves inside one Bash call is fine.\n   d. Finish with `loom memory pending --strict` and resolve whatever it lists — nothing may leave this stage unresolved.\n");
    content.push_str("   e. This protocol runs AFTER step 7: the corrections pass stays first.\n");
    content.push_str("9. Generate review document: `loom review`\n\n");
}

/// Stable prefix for knowledge stages (runs in main repo, no worktree)
pub fn generate_knowledge_stable_prefix() -> String {
    let mut content = String::new();

    // Knowledge header
    content.push_str("## Knowledge Stage Context\n\n");
    content.push_str(
        "You are running a **knowledge-gathering stage** in the **main repository**.\n\n",
    );
    content.push_str("**Key Differences from Regular Stages:**\n\n");
    content
        .push_str("- **NO WORKTREE** - You are in the main repository, not an isolated worktree\n");
    append_knowledge_commit_header(&mut content);
    content.push_str(
        "- **EXPLORATION FOCUS** - Your goal is to understand and document the codebase\n\n",
    );

    append_knowledge_mission(&mut content);

    append_execution_rules_header(&mut content);

    content.push_str("**Completion:**\n");
    append_commit_timing_rules(&mut content, DOC_STAGE_GATE, DOC_STAGE_REVIEW, KNOWLEDGE);
    append_settled_completion_rules(&mut content);
    append_knowledge_commit_bullet(&mut content);
    content.push_str(CONTEXT_CEILING_HANDOFF);
    content.push_str("- **Run `loom stage complete <stage-id>`** when done (from the repo root); on `requested`/`pending`/`stopped` (exit 4) run it again. Run it alone; at most `2>&1 | tail -N` may follow it.\n");
    content.push_str("- **If `Host job:` reads `failed`, `rejected` or `refused`**: fix, commit, run it again; dispute a wrong or environment-only criterion as Rule 4 of the `loom-orchestration` skill says\n\n");

    // Knowledge-specific commands
    content.push_str("**Knowledge Commands:**\n\n");
    content.push_str("```bash\n");
    content.push_str("# Update a knowledge file\n");
    content.push_str(
        "loom knowledge update entry-points \"## Section\\n\\n- path/file.rs - description\"\n",
    );
    content.push_str("loom knowledge update patterns \"## Pattern Name\\n\\n- How it works\"\n");
    content.push_str("loom knowledge update conventions \"## Convention\\n\\n- Details\"\n");
    content.push_str("loom knowledge update mistakes \"## What happened\\n\\n- Details\"\n");
    content.push_str("\n# For long content, use heredoc/stdin:\n");
    content.push_str("loom knowledge update patterns - <<'EOF'\n");
    content.push_str("## Section Title\n");
    content.push_str("Content here, can be as long as needed.\n");
    content.push_str("EOF\n");
    content.push_str("\n# Verify what you just wrote — Read the file itself, there is no CLI for this:\n#   tier 1: doc/loom/knowledge/<file>.md\n#   tier 2: doc/loom/knowledge/<category>/<slug>.md\n\n# Pull a scoped brief the way implementation stages will consume it\nloom knowledge context --stage <stage-id> --query \"<question>\" --budget-tokens <n>\n");
    content.push_str("```\n\n");

    content
}

/// Select the stable prefix for a stage type.
///
/// Single source of truth shared by the regular signal path (`format/mod.rs`)
/// and the recovery signal path (`recovery_format.rs`), so a stage resumed via
/// `loom stage retry` gets exactly the same execution
/// rules — including the mini adversarial code review — as a fresh spawn.
pub(crate) fn stable_prefix_for(stage_type: crate::models::stage::StageType) -> String {
    use crate::models::stage::StageType;
    match stage_type {
        StageType::IntegrationVerify => generate_integration_verify_stable_prefix(),
        StageType::KnowledgeDistill => generate_knowledge_distill_stable_prefix(),
        StageType::Knowledge => generate_knowledge_stable_prefix(),
        StageType::Standard => generate_stable_prefix(),
    }
}

#[cfg(test)]
mod tests;

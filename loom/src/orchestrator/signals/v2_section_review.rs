//! The review blocks of the plan-version-2 signal section (DESIGN D12, D16).
//!
//! Standard and integration-verify stages get the review gate. Integration-verify
//! also gets the plan's pending reviewer suggestions, and knowledge-distill the
//! rule for the suggestions nobody implemented.

use std::path::Path;

use anyhow::Result;

use crate::fs::memory::{
    list_journals, read_journal, read_staged_entries, settled_ids, MemoryEntry, MemoryEntryType,
};
use crate::models::stage::{Stage, StageType};
use crate::utils::text::single_line;
use crate::verify::review::store::load_carried;

/// DESIGN D16 BLOCK-E, byte for byte. doctrine-v2 pins it against the
/// orchestration skill's copy.
const REVIEW_ORDER: &str = "**Review order (plan v2):** review comes first and the gate after it. One fix worker handles all findings of a round, then one re-review on the follow-up model, until the review is clean. Then read `loom check <stage-id>` (the daemon also starts the gate itself when workers return), run `loom check <stage-id> --static`, commit and complete. A failed criterion goes to a fix worker and back through re-review before the gate is read again. `loom stage complete` verifies every criterion from the recorded results. After the final round, code edits including formatting need re-review. Two kinds of file need none: an intact frozen file while the latest unscoped round is on the current merge base, and prose markdown outside skills/, agents/, commands/, loom-hooks/, .claude/, .codex/, tests/, fixtures/ and guidance/ whose name does not start with CLAUDE or AGENTS. Every other edit, comments and blank lines included, needs re-review. Commits do not change it.";

/// What changes in the review order of an integration-verify stage: its full
/// check starts with the session.
const IV_REVIEW_ORDER_NOTE: &str = "Integration-verify differs in one step: the daemon starts its gate with the session; read its result only once review is clean. After a fix only the checks that failed run. On completion one confirming run executes every check on the final tree unless a run that executed every check already passed on it. Then `--static`, the commit and `loom stage complete`.";

/// The review gate's instruction to run the logic prober once, beside the
/// queued unscoped review (or the first review round in a stage without a queue).
const LOGIC_PROBE_BULLET: &str = "- Logic probe: when the change touches a logic-risk area \
    (parsing or formats, state machines, trust or permission decisions, check-then-use of one \
    resource, numeric width or boundary rules, concurrency or retries, a rule applied to a sibling \
    case) or the description carries an `INVARIANTS:` line, spawn ONE `loom-logic-prober` BY AGENT \
    TYPE, without `name`, when the last writing worker returns, in the same message as the queued unscoped review (or the first review round in a stage without a queue); never \
    on a re-review. The reviewers do not wait for the probe. Brief it with the changed files, the \
    `INVARIANTS:` line, the acceptance criteria and the build command. Snapshot the files in its \
    scope before it and restore any change it made to them per the orchestration skill's \
    `references/logic-probe.md`, then paste its `## Probe Report` into the fix worker's brief with \
    the round's findings and into the follow-up reviewer's brief. Integration-verify runs one over \
    the plan's changed files in those areas beside its reviewers.\n";

/// The heading of the gate section and what blocks completion.
const REVIEW_GATE_INTRO: &str = "\n## Review Gate\n\n`loom stage complete` fails until every \
    changed file is covered by a review round at its current content, one unscoped round is \
    recorded and no finding is open. A `minor` finding is recorded as a `[minor]` suggestion and \
    never blocks; every other finding blocks, one whose severity is missing or unknown \
    (`unspecified`) included. Suggestions never block.\n\n";

/// The review gate of a v2 standard or integration-verify stage: what
/// `loom stage complete` checks, how reviews are run and briefed, the review
/// order, and the findings an earlier stage deferred to this one.
pub(super) fn append_review_gate(content: &mut String, stage: &Stage, work_dir: &Path) {
    if !matches!(
        stage.stage_type,
        StageType::Standard | StageType::IntegrationVerify
    ) {
        return;
    }
    content.push_str(REVIEW_GATE_INTRO);
    content.push_str(&format!(
        "- Use `loom-code-reviewer` BY AGENT TYPE, without `name`. Use the model and effort \
         `loom stage review status` prints. The guard refuses a mismatch. \
         The guard uses `models.code_reviewer_model` (opus by default) for the first round and \
         `models.code_reviewer_followup_model` (sonnet by default) once an unscoped well-formed round is recorded. Only \
         that type is recorded: when it stops, a hook records the `loom-review` block from its \
         `SubagentHandback` report, or from its final message when it hands back nothing, as \
         the next review round. Neither carrying a valid block records a malformed round, \
         which counts for nothing. The reviewer never sees this signal: paste the stage's \
         acceptance criteria (with `exit_code` and `stdout_contains` where set), every other \
         expectation this signal lists for a criterion and the stage's description into the brief \
         of every review you start yourself. A queued review's brief carries the commands and the \
         description only: in its prompt, below the named first line, add every expectation this \
         signal lists for a criterion.\n\
         {probe}\
         - Paste the output of `loom stage review status {id}` into every re-review brief. It \
         lists the rounds, every open finding with its id, the files due for review and the files covered.\n\
         - Send all findings of a round to ONE fix worker before ONE re-review on the follow-up model. \
         A re-review covers the files due for review plus the open findings. Scope it to the files \
         due and the open findings' files; if the stage does not change one of them, run it \
         unscoped. The reviewer reads the callers of what changed. A finding closes when a later \
         round lists its id under `resolved`.\n\
         - A scoped reviewer echoes its files as `scope:` in the `loom-review` block. A scoped round \
         covers the files it lists. The gate needs every changed file covered at its current \
         content and one unscoped round.\n\
         - Loom's SubagentStart hook gives every reviewer a `loom-reviewer-brief` section: this stage's \
         current test-integrity events with their lost assertion statements and, in integration-verify, \
         the files the plan changed, the plan's briefs directory and every `consumer_deferred`. Do not \
         paste them. A reviewer reports a finding for each lost guard that no equal or stronger check \
         replaces; fix it, or dispute the event, before the final round.\n\n",
        probe = LOGIC_PROBE_BULLET,
        id = stage.id
    ));
    append_dispute_commands(content, stage);
    content.push_str(REVIEW_ORDER);
    if stage.stage_type == StageType::IntegrationVerify {
        content.push_str(&format!(" {IV_REVIEW_ORDER_NOTE}"));
    }
    content.push('\n');
    append_carried_findings(content, &stage.id, work_dir);
}

/// The disputes open to a stage the review gate covers: its findings, the
/// test-integrity events `loom stage complete` also checks, and on a standard
/// stage the impact-selected tests it runs.
fn append_dispute_commands(content: &mut String, stage: &Stage) {
    let stage_id = &stage.id;
    content.push_str(&format!(
        "- A finding you judge wrong can be disputed instead of fixed: \
         `loom stage dispute-findings {stage_id} --finding <id> ... --reason ...`, repeating \
         `--finding` for each finding. File every dispute from one review round in one \
         command and every other dispute you have with its own command, one after another. \
         Then run `loom stage verdict {stage_id} --wait 540` once, in the foreground, with a \
         shell-call timeout longer than the wait. It waits for your filings to reach loom, \
         reports a refused filing with the command to rerun, and prints the verdict; run it \
         again while it prints `pending`. A verdict that upholds no finding lets loom rerun the \
         completion of the tree your latest `loom stage complete` ran on and complete the \
         stage if it passes.\n\
         - `loom stage complete` also fails on a test-integrity event (tests or assertions \
         removed, an assertion changed, a ratchet file loosened; lowering or removing a ratchet \
         entry raises nothing in a `<key> <integer>` ledger, while any change to a ratchet file \
         in another format raises an event); `loom stage review integrity {stage_id}` lists them. Revert the \
         change behind each one, or dispute them with \
         `loom stage dispute-integrity {stage_id} --event <id> ... --reason ...`.\n"
    ));
    if stage.stage_type == StageType::Standard {
        content.push_str(&format!(
            "- `loom stage complete` also runs the tests that reach your changes. One whose tests \
             fail at the stage's base with at least as many failures counted is noted, not \
             failed; a build failure stays a failure. A failure your changes did not cause is \
             disputed, never blocked: `loom stage dispute-criteria {stage_id} --field \
             impact-tests --test <id> ... --reason ...`, with each id the last failing run of \
             the exact `loom stage complete {stage_id}` lists.\n"
        ));
    }
    content.push('\n');
}

/// The findings deferred to this stage from an earlier one, with their ids.
fn append_carried_findings(content: &mut String, stage_id: &str, work_dir: &Path) {
    let carried = match load_carried(work_dir, stage_id) {
        Ok(carried) => carried.carried,
        Err(error) => {
            content.push_str(&format!(
                "\nLoom could not read the findings carried into this stage ({}). \
                 `loom stage review status {stage_id}` lists every open finding.\n",
                single_line(&format!("{error:#}"))
            ));
            return;
        }
    };
    if carried.is_empty() {
        return;
    }
    content.push_str("\n### Carried Findings\n\n");
    content.push_str(
        "An earlier stage deferred these findings to this one. Each blocks completion like one \
         of your own until a review round lists its id under `resolved`.\n\n",
    );
    for item in &carried {
        let finding = &item.finding;
        content.push_str(&format!(
            "- `{}` ({}) `{}:{}`: {}\n",
            single_line(&item.id),
            single_line(&finding.severity),
            single_line(&finding.file),
            finding.line,
            single_line(&finding.claim),
        ));
    }
}

/// Integration-verify: every reviewer suggestion of the plan's stages that
/// has no receipt yet, with its id, and what to do with each one. Rendered
/// only when there is at least one, or when the journals cannot be read.
pub(super) fn append_reviewer_suggestions(content: &mut String, stage: &Stage, work_dir: &Path) {
    if stage.stage_type != StageType::IntegrationVerify {
        return;
    }
    let suggestions = pending_suggestions(work_dir);
    if matches!(&suggestions, Ok(found) if found.is_empty()) {
        return;
    }
    content.push_str("\n## Reviewer Suggestions\n\n");
    content.push_str(
        "Reviewers of this plan's stages left these suggestions; none of them blocked a stage. \
         Implement, defer or ignore each one. Resolve each one you implement with \
         `loom memory resolve <id> --outcome implemented --reason <what changed>`; leave the \
         rest pending.\n\n",
    );
    match suggestions {
        Ok(found) => {
            for (stage_id, entry) in &found {
                content.push_str(&format!(
                    "- `{}` ({stage_id}): {}\n",
                    entry.id,
                    single_line(&entry.content)
                ));
            }
        }
        Err(error) => content.push_str(&format!(
            "Loom could not read the plan's memory journals ({}). \
             `loom memory pending --group` lists the pending ones under `suggestions`.\n",
            single_line(&format!("{error:#}"))
        )),
    }
}

/// Knowledge-distill: the rule for the reviewer suggestions nobody implemented.
pub(super) fn append_unimplemented_suggestions(content: &mut String, stage: &Stage) {
    if stage.stage_type != StageType::KnowledgeDistill {
        return;
    }
    content.push_str(
        "\n## Unimplemented Suggestions\n\n\
         `loom memory pending --group` lists the reviewer suggestions nobody implemented under \
         `suggestions`. Record every one in knowledge, in `concerns` or the topic it belongs \
         to, then resolve it `promoted`, `merged` or `discarded`: \
         `loom memory resolve <id> --outcome promoted --target <file>#<heading>` (`merged` \
         takes `--target` too; `discarded` takes `--reason <why>`).\n",
    );
}

/// Every `suggestion` entry of the plan's memory journals without a receipt,
/// with the stage whose journal holds it. Reads every journal once and settles
/// entries by the receipts of all of them, as `loom memory pending` does.
fn pending_suggestions(work_dir: &Path) -> Result<Vec<(String, MemoryEntry)>> {
    let (mut entries, _) = read_staged_entries(work_dir, list_journals(work_dir)?, read_journal)?;
    let settled = settled_ids(entries.iter().map(|(_, entry)| entry));
    entries.retain(|(_, entry)| {
        entry.entry_type == MemoryEntryType::Suggestion && !settled.contains(&entry.id)
    });
    Ok(entries)
}

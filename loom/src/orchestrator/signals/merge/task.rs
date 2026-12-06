use crate::fs::docs_root::DocsRoot;
use crate::models::stage::Stage;

use super::helpers;

pub(super) fn format_merge_task(
    stage: &Stage,
    target_branch: &str,
    has_protected_paths: bool,
    docs_root: &DocsRoot,
) -> String {
    let criteria = if stage.acceptance.is_empty() {
        "the stage's acceptance criteria"
    } else {
        "the stage's acceptance criteria (listed below)"
    };
    let commit_rule = helpers::commit_command_rule("<specific-files>");
    let protected_note = if has_protected_paths {
        "; a path under Protected Paths keeps exactly one side instead, as that section says"
    } else {
        ""
    };
    format!(
        "## Your Task\n\n\
         1. If `git status` shows a merge already in progress, continue it only when \
         `git rev-parse MERGE_HEAD` equals `{target_branch}`. Otherwise preserve your staged \
         changes and seek manual recovery. If no merge is in progress, merge the authorized \
         target snapshot WITHOUT committing: \
         `git merge --no-commit --no-ff {target_branch}` (a bare `git merge {target_branch}` \
         commits by itself and cannot be signed in this sandbox) (stage the resolution; never \
         run `git merge --continue`, which commits)\n\
         2. Resolve the conflicts in the files listed above, preserving intent from both \
         sides{protected_note}\n\
         3. {knowledge_step}\n\
         4. Rerun {criteria} with `loom check {stage_id}` and fix what the merge broke. Loom runs \
         them outside your sandbox against this worktree as it stands, staged merge included. \
         `Host job: requested` and `pending` are not results: run the same command again until \
         it reports one. Run directly inside this sandbox, a criterion can fail for sandbox \
         reasons alone (no sockets, no nested bwrap, read-only /tmp), which says nothing about \
         the merge\n\
         5. Finish the merge: {commit_rule} The worktree must end clean with no merge in \
         progress\n\
         6. Run: `loom stage merge {stage_id} --resolved`. Loom cancels a `loom check` still \
         running, then reruns all completion gates against the resolved commit and current \
         policy before landing, whatever `loom check` reported. A failed gate stops this \
         session and hands the stage to a stage session, or holds it for the operator, so step \
         4 must pass before you commit; fix any other refusal and retry.\n\n",
        stage_id = stage.id,
        knowledge_step = knowledge_index_step(docs_root),
    )
}

/// Keeps the generated index in step with what the merge did to the knowledge
/// files: the landing gates refuse an `INDEX.md` that differs by a byte, and git
/// merges the index as text. `sync` writes this worktree's index first, then
/// publishes a catalog under the main checkout's `.loom/`, which every session
/// capsule denies, so its exit code says nothing here and `check` is the proof.
fn knowledge_index_step(docs_root: &DocsRoot) -> String {
    let knowledge = docs_root.knowledge();
    let knowledge = knowledge.display();
    let docs_prefix = docs_root.prefix();
    format!("If the merge touched anything under \
     `{knowledge}/` (`git diff --cached --name-only -- {knowledge}` lists it), \
     run `loom knowledge sync --structural-only` here, and again if a later fix changes a knowledge file. It \
     rewrites this worktree's `{knowledge}/INDEX.md`, then may exit non-zero with \
     `rebuilding the derived context catalog failed`, because this sandbox denies that cache: \
     that failure alone does not matter. Run `loom knowledge check` and read its output, \
     since it exits 0 without `--strict`: it must not report `INDEX.md is stale`. Then stage \
     the index: `git add {knowledge}/INDEX.md`. If the plan protects `{docs_prefix}**`, so the \
     index cannot be committed, keep that protection rule as it is and use `loom stage block`")
}

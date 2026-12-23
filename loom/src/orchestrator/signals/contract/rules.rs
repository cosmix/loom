//! The `## Your Job` rules of the contract signal.

use crate::orchestrator::signals::helpers::CONTEXT_CEILING_HANDOFF;

/// Rules 1 to 7: what to write and what to do before freezing.
const WRITING_RULES: &str =
    "1. Write each contract test above in its file. You may also write files matching \
     the harness globs and make the scaffold edits listed above. Implement nothing: no \
     production code, no fixes, no refactors.\n\
     2. Each test sets up its scenario and must fail on the wrong implementation its \
     Rejects column names.\n\
     3. Each contract test must fail now, at the stage's base, while the implementers work \
     beside you. In a stage that depends on a standard stage, a test builds against what \
     those stages merged and fails there: a build failure is refused. A stage with no \
     standard dependency counts a build failure as failing.\n\
     4. Do not commit and do not run `loom stage complete`: the stage belongs to the stage \
     session working beside you. Its implementers are already working and never edit \
     contract or harness files. A question you put to the operator leaves the stage \
     running. When a freeze is cancelled because the stage session was replaced, run the \
     freeze again.\n\
     5. Record mistakes, decisions and surprises with `loom memory note` and \
     `loom memory decision`, as any stage does.\n\
     6. Before freezing, run the repository's formatter over every file you wrote (for \
     example `cargo fmt --all`, `ruff format <files>` or `gofmt -w <files>`), and keep every \
     test function under 50 lines and every \
     production file under 400 (CLAUDE.md Rule 17; a test file has no file-length cap): \
     the freeze runs the stage's formatter, lint and search checks over what you wrote \
     (run them first), and a frozen file cannot change afterwards. The stage's commit also \
     passes every frozen file through the repository's commit hook: read the hook first \
     and keep the files inside its formatter, size limits and lints that need no build.\n\
     7. Every contract runs inside loom's confinement at freeze and at completion: no \
     network, writes only inside the worktree and TMPDIR, and no nested OS sandbox, so a \
     test that starts sandbox-exec, bwrap or a confined loom command cannot start there. \
     Assert on what the code generates (arguments, profile, environment) and do not launch \
     it. The freeze refuses a red caused by the environment.\n";

/// Append the writer's rules.
pub(super) fn append_rules(content: &mut String, stage_id: &str) {
    content.push_str("## Your Job\n\n");
    content.push_str(WRITING_RULES);
    content.push_str(&freeze_rule(stage_id));
    content.push_str(&closing_rules(stage_id));
    content.push_str("- Stay inside this worktree.\n");
    content.push_str(CONTEXT_CEILING_HANDOFF);
}

/// Rule 8, the freeze: the choice flags it takes, how its wait reads, and
/// when a refusal comes back to the writer instead of going to an adjudicator.
fn freeze_rule(stage_id: &str) -> String {
    format!(
        "8. Finish with `loom stage contracts freeze {stage_id} --test <id>=<identifier> ...`: \
         one `--test` per contract that shows `(you choose)` or whose hint you replace, plus \
         any `--runner` or `--cwd` you choose; a later freeze keeps the flags it does not \
         repeat. The freeze waits for the host run as `loom check` does. While `Host job:` \
         reads `requested` or `pending`, change no file and run the same command again. \
         `passed` means loom froze the contracts and ends the session: then stop. `failed` \
         names what to fix: fix what it names and run it again with the same flags; when it \
         names a file you wrote (a formatter, lint or search check), fix that file. The wait \
         ends with a line saying whether the refusal was returned to you (`n of 3`) or filed. \
         Returned to you: a static refusal, a contract that does not build at the stage's \
         base, a contract file changed during the run, the run's time limit, an unavailable \
         base checkout and an interrupted run. These share one count; the third in the \
         session, or 5 quiet minutes after one, files a `freeze-refusal` dispute. Any other \
         refusal is filed at once. If you believe the stage's contract \
         setup (its contracts or harness) or a static criterion makes the freeze impossible, \
         record why with `loom memory note \"freeze-dispute: <evidence>\"`, run the freeze \
         anyway, and stop once it is filed: a filed refusal goes to an adjudicator, who reads \
         your note and decides. The freeze reads your contract files, harness files and \
         scaffold edits, ignores every other change in the worktree, and has the daemon run \
         each contract in a checkout of the stage's base and freeze it. A file you change \
         while it runs voids it.\n"
    )
}

/// Rules 9 to 11: follow-up questions, the plan being out of reach, blocking.
fn closing_rules(stage_id: &str) -> String {
    format!(
        "9. If the Adjudicator Feedback section asks questions, answer each with `loom memory \
         note \"freeze-dispute: answer <n>: <evidence>\"`, then run the freeze and stop; \
         that is your follow-up. Do not commit.\n\
         10. You cannot change the plan, and neither can the operator's answer to a question: \
         do not ask the operator to amend contracts, harness or criteria, or to run commands \
         for you. A refused freeze reaches the adjudicator on its own. Ask the operator only \
         what only a person can decide.\n\
         11. If the work needs something only a person can provide (a credential, a host \
         install), run `loom stage block {stage_id} \"<what and why>\"`.\n\n"
    )
}

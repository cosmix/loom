//! `loom stage adjudicate` — hand an adjudication session's verdict to the
//! orchestrator.
//!
//! The adjudication session writes its JSON verdict to a draft file and hands
//! that file to this command, which validates it. What happens next depends on
//! how the session was started ([`crate::relay::emit::mode`]):
//!
//! * Relay — a session with a scratch directory cannot write the state
//!   directory. The draft must be `$LOOM_SCRATCH_DIR/verdict-<n>.json`; the
//!   command relays it as a `verdict` ticket, and the daemon records it through
//!   [`crate::orchestrator::adjudication::record`] once it has confirmed the
//!   ticket came from the live adjudication session for the stage.
//! * NoScratch and Operator — the command records `verdict.md` itself through
//!   that same guarded function.
//!
//! The four guards that keep a verdict narrow live with the recording logic
//! (`orchestrator/adjudication/record.rs`), so both routes enforce them.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

use crate::fs::safe_fs::MAX_LOG_BYTES;
use crate::fs::safe_read::read_to_string_no_follow;
use crate::orchestrator::adjudication::{record, scratch_verdict_draft, verdict};
use crate::relay::emit::{mode, EnvSnapshot, RelayContext, RelayMode, RelaySink, StdSink};
use crate::relay::{RequestKind, VerdictRequest};

pub use crate::orchestrator::adjudication::record::{record_verdict, AdjudicateOutcome};

/// `loom stage adjudicate --stage <id> --dispute <n> --verdict-file <path>`.
pub fn adjudicate(stage_id: String, dispute_id: u32, verdict_path: PathBuf) -> Result<()> {
    let env = EnvSnapshot::from_process_env();
    adjudicate_in(mode(&env), &env, &stage_id, dispute_id, &verdict_path)
}

/// The command body, with the relay mode decided by the caller.
fn adjudicate_in(
    relay_mode: RelayMode,
    env: &EnvSnapshot,
    stage_id: &str,
    dispute_id: u32,
    verdict_path: &Path,
) -> Result<()> {
    match relay_mode {
        RelayMode::Relay(context) => {
            let cwd = std::env::current_dir().context("Failed to resolve the current directory")?;
            // SAFETY: `getuid` has no preconditions and cannot fail.
            let uid = unsafe { libc::getuid() };
            let mut sink = StdSink::default();
            relay_verdict(
                &context,
                stage_id,
                dispute_id,
                verdict_path,
                &cwd,
                uid,
                &mut sink,
            )
        }
        RelayMode::NoScratch | RelayMode::Operator => {
            record_here(env, stage_id, dispute_id, verdict_path)
        }
    }
}

/// NoScratch and Operator mode: record `verdict.md` directly.
fn record_here(
    env: &EnvSnapshot,
    stage_id: &str,
    dispute_id: u32,
    verdict_path: &Path,
) -> Result<()> {
    let worktree = env
        .worktree_path
        .as_deref()
        .map(|path| path.to_string_lossy().into_owned());
    record::refuse_worktree_session(worktree.as_deref())?;

    let work_dir = crate::commands::common::work_dir_path()?;
    let session_id = env.session_id.clone().filter(|s| !s.is_empty());
    match record_verdict(&work_dir, stage_id, dispute_id, verdict_path, session_id)? {
        AdjudicateOutcome::Recorded => {
            println!(
                "Recorded the verdict for stage '{stage_id}' dispute {dispute_id}. The \
                 orchestrator applies it on its next poll and then closes this session; \
                 nothing further is needed here."
            );
        }
        AdjudicateOutcome::Escalated(reason) => {
            println!("Stage '{stage_id}' was escalated to NeedsHumanReview: {reason}");
        }
    }
    Ok(())
}

/// Relay mode: validate the judge's scratch draft here, then hand it to the
/// daemon as a `verdict` ticket. Nothing under the state directory is opened.
fn relay_verdict(
    context: &RelayContext,
    stage_id: &str,
    dispute_id: u32,
    verdict_path: &Path,
    cwd: &Path,
    uid: u32,
    sink: &mut dyn RelaySink,
) -> Result<()> {
    let draft = scratch_verdict_draft(&context.scratch_dir, dispute_id);
    require_scratch_draft(verdict_path, &draft)?;
    let raw = read_to_string_no_follow(&draft, MAX_LOG_BYTES as u64)
        .with_context(|| format!("Failed to read verdict file: {}", draft.display()))?;
    // The dispute's kind is in the state directory, which this session cannot
    // read, so the notice names what each kind does with the verdict. Only a
    // needs-more-evidence draft can escalate (`parse_and_validate`), so its
    // missing question is all this asks for; a reject, accept or
    // contract-rulings verdict without its grounding is coerced or refused
    // when recorded, with the defect named.
    if let verdict::ValidationOutcome::Escalate { reason } = verdict::parse_and_validate(&raw) {
        writeln!(
            sink.stderr(),
            "This needs-more-evidence verdict cannot be acted on as written ({reason}). Once \
             relayed, the orchestrator escalates stage '{stage_id}' to NeedsHumanReview instead \
             of recording it; a freeze-refusal dispute refuses it instead, so write at least \
             one question and run this command again."
        )
        .context("failed to write the verdict notice")?;
    }

    context.check(RequestKind::Verdict, Some(stage_id), cwd, uid)?;
    let payload = serde_json::to_value(VerdictRequest {
        dispute_id,
        verdict: raw,
    })
    .context("failed to encode the verdict request")?;
    // The daemon re-checks the verdict when it drains the ticket (a freeze
    // amendment must leave a plan `plan verify` accepts), so the judge waits
    // for that answer instead of ending its turn on the relay receipt.
    let line = context.emit(RequestKind::Verdict, payload, "verdict", false, sink)?;
    writeln!(
        sink.stderr(),
        "Wait for it in your NEXT Bash call: loom request status {} --wait 90. If it is \
         refused, correct the JSON as the reason says and run `loom stage adjudicate` again.",
        line.id
    )
    .context("failed to write the verdict wait notice")?;
    Ok(())
}

/// In relay mode the draft lives in the session's own scratch directory, the
/// one place its sandbox lets it write. A `--verdict-file` naming anywhere
/// else is refused rather than read, so the verdict relayed is always the one
/// the instructions told the judge to write.
fn require_scratch_draft(given: &Path, draft: &Path) -> Result<()> {
    let same = given == draft
        || matches!(
            (given.canonicalize(), draft.canonicalize()),
            (Ok(given), Ok(draft)) if given == draft
        );
    if !same {
        bail!(
            "This session's verdict draft is {draft}, but --verdict-file names {given}. Write \
             the JSON verdict to {draft} and run the command again with that path.",
            draft = draft.display(),
            given = given.display()
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "adjudicate_tests.rs"]
mod tests;

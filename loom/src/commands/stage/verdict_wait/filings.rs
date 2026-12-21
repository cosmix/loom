//! Recorded relay filings for a verdict wait.
use super::{round::Round, WaitRequest};
use crate::fs::inbox::{request_status, validate_request_id, RequestStatus};
use crate::models::dispute::{strip_control, truncate_to_byte_limit};
use crate::models::stage::Stage;
use anyhow::Result;
use std::path::Path;

pub(crate) fn record_filing(
    scratch_dir: &Path,
    stage_id: &str,
    session_id: &str,
    request_id: &str,
    command_line: &str,
) -> Result<()> {
    validate_request_id(request_id)?;
    let mut round = Round::load_or_new(scratch_dir, stage_id, session_id)?;
    let command = truncate_to_byte_limit(&strip_control(command_line, &[]), 2048);
    round.add_filing(request_id, &command)?;
    round.save()
}

pub(crate) fn has_filing_in_flight(
    work_dir: &Path,
    scratch_dir: &Path,
    stage_id: &str,
    session_id: &str,
) -> bool {
    let Ok(round) = Round::load_or_new(scratch_dir, stage_id, session_id) else {
        return false;
    };
    round.filings().keys().any(|id| {
        matches!(
            request_status(work_dir, session_id, id),
            Err(_) | Ok(RequestStatus::RelayedAwaitingDaemon | RequestStatus::Applying)
        )
    })
}

pub(super) struct RecordedRefusal {
    pub id: String,
    pub reason: String,
    pub command: String,
}
pub(super) struct FilingCheck {
    /// Filings not settled yet, including the `not_relayed` ones.
    pub in_flight: Vec<String>,
    /// Filings whose ticket sits in the scratch directory with no inbox entry
    /// and that no earlier call had found so. The relay hook runs after the
    /// Bash call that filed, so a chained `dispute-contract && verdict` finds
    /// its own filing here; the next call decides whether it was relayed.
    pub not_relayed: Vec<String>,
    pub refused: Vec<RecordedRefusal>,
}

pub(super) fn check_filings(
    request: &WaitRequest<'_>,
    round: &mut Round,
    stage: &Stage,
) -> Result<FilingCheck> {
    let mut result = FilingCheck {
        in_flight: Vec::new(),
        not_relayed: Vec::new(),
        refused: Vec::new(),
    };
    for (id, command) in round.filings().clone() {
        match filing_state(request, stage, &id) {
            Filing::InFlight => {
                result.in_flight.push(id);
                continue;
            }
            Filing::Unrelayed if round.note_unrelayed(&id) => {
                result.in_flight.push(id.clone());
                result.not_relayed.push(id);
                continue;
            }
            Filing::Filed(dispute) => {
                if let Some(dispute) = dispute {
                    round.add(vec![dispute]);
                }
                round.settle_filing(&id);
            }
            Filing::Unrelayed => {
                round.settle_filing(&id);
                round.mark_refusal_shown();
                result.refused.push(RecordedRefusal {
                    id,
                    reason: NEVER_FILED.into(),
                    command,
                });
            }
            Filing::Refused(reason) => {
                round.settle_filing(&id);
                round.mark_refusal_shown();
                result.refused.push(RecordedRefusal {
                    id,
                    reason,
                    command,
                });
            }
        }
    }
    Ok(result)
}

enum Filing {
    InFlight,
    /// Applied; the dispute the stage's receipts map it to, when they do.
    Filed(Option<u32>),
    /// A ticket in the scratch directory and no inbox entry.
    Unrelayed,
    Refused(String),
}

const NEVER_FILED: &str = "its relay line never reached the relay hook, so it was never filed; run the command alone, in the foreground, with stdout unfiltered";

fn filing_state(request: &WaitRequest<'_>, stage: &Stage, id: &str) -> Filing {
    match request_status(request.work_dir, request.session_id, id) {
        Err(_) | Ok(RequestStatus::RelayedAwaitingDaemon | RequestStatus::Applying) => {
            Filing::InFlight
        }
        Ok(RequestStatus::Applied) => Filing::Filed(stage.tally.request_receipts.get(id).copied()),
        Ok(RequestStatus::Refused { reason }) => Filing::Refused(reason),
        Ok(RequestStatus::UnknownAfterRestart) => Filing::Refused(
            "the daemon restarted while it applied this filing; if no dispute of it is open, file it again"
                .into(),
        ),
        Ok(RequestStatus::NotFound) if request.scratch_dir.join(format!("{id}.req")).is_file() => {
            Filing::Unrelayed
        }
        Ok(RequestStatus::NotFound) => Filing::Refused("loom has no record of this filing".into()),
    }
}

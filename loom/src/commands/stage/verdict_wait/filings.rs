//! Recorded relay filings for a verdict wait.
use super::{
    round::{Round, MAX_COMMAND_JSON_BYTES},
    WaitRequest,
};
use crate::fs::inbox::{request_status, validate_request_id, RequestStatus};
use crate::models::stage::Stage;
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::Path;

/// Polls in a row that may fail to read a filing's status before the wait
/// gives up on the request ledger.
const MAX_UNREADABLE_POLLS: u32 = 5;

/// Records filing `request_id` with the command line that made it. The wait
/// prints that line as the command to file again, so it is kept whole or not
/// at all: an empty one is recorded for a line above the cap or one holding a
/// control character.
pub(crate) fn record_filing(
    scratch_dir: &Path,
    stage_id: &str,
    session_id: &str,
    request_id: &str,
    command_line: &str,
) -> Result<()> {
    validate_request_id(request_id)?;
    let mut round = Round::load_or_new(scratch_dir, stage_id, session_id)?;
    let encoded = serde_json::to_string(command_line).context("encoding the filing command")?;
    let printable =
        encoded.len() <= MAX_COMMAND_JSON_BYTES && !command_line.contains(char::is_control);
    let command = if printable { command_line } else { "" };
    round.add_filing(request_id, command)?;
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
    /// Filings whose status could not be read, each with the error; they are
    /// in `in_flight` too.
    pub unreadable: Vec<(String, String)>,
}

/// The run of failed status reads of each filing, over the polls of one wait.
#[derive(Default)]
pub(super) struct LedgerFailures {
    polls: u32,
    /// Filing id to the failed polls in a row and the latest error.
    runs: BTreeMap<String, (u32, String)>,
}

impl LedgerFailures {
    /// Notes one poll: `unreadable` holds the filings whose read failed.
    pub(super) fn record(&mut self, unreadable: &[(String, String)]) {
        self.polls += 1;
        self.runs
            .retain(|id, _| unreadable.iter().any(|(failed, _)| failed == id));
        for (id, error) in unreadable {
            let run = self.runs.entry(id.clone()).or_default();
            run.0 += 1;
            run.1.clone_from(error);
        }
    }

    /// The filing and error the wait gives up on: one that failed
    /// [`MAX_UNREADABLE_POLLS`] polls in a row, or at the deadline one that
    /// failed every poll.
    pub(super) fn gave_up(&self, at_deadline: bool) -> Option<(&str, &str)> {
        self.runs
            .iter()
            .find(|(_, (run, _))| {
                *run >= MAX_UNREADABLE_POLLS || (at_deadline && *run == self.polls)
            })
            .map(|(id, (_, error))| (id.as_str(), error.as_str()))
    }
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
        unreadable: Vec::new(),
    };
    for (id, command) in round.filings().clone() {
        let reason = match filing_state(request, stage, &id) {
            Filing::InFlight => {
                result.in_flight.push(id);
                continue;
            }
            Filing::Unreadable(error) => {
                result.unreadable.push((id.clone(), error));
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
                continue;
            }
            Filing::Unrelayed => NEVER_FILED.into(),
            Filing::Refused(reason) => reason,
        };
        round.settle_filing(&id);
        round.mark_refusal_shown();
        result.refused.push(RecordedRefusal {
            id,
            reason,
            command,
        });
    }
    Ok(result)
}

enum Filing {
    InFlight,
    /// Its status could not be read.
    Unreadable(String),
    /// Applied; the dispute the stage's receipts map it to, when they do.
    Filed(Option<u32>),
    /// A ticket in the scratch directory and no inbox entry.
    Unrelayed,
    Refused(String),
}

const NEVER_FILED: &str = "its relay line never reached the relay hook, so it was never filed; run the command alone, in the foreground, with stdout unfiltered";

fn filing_state(request: &WaitRequest<'_>, stage: &Stage, id: &str) -> Filing {
    match request_status(request.work_dir, request.session_id, id) {
        Err(error) => Filing::Unreadable(format!("{error:#}")),
        Ok(RequestStatus::RelayedAwaitingDaemon | RequestStatus::Applying) => Filing::InFlight,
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

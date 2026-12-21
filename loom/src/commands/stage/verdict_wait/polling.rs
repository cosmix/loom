//! The poll loop of a verdict wait and the way it ends.

use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};

use anyhow::Result;

use super::disputes::{dispute_lock, is_held_completion, open_dispute_ids};
use super::filings::{check_filings, LedgerFailures, RecordedRefusal};
use super::round::Round;
use super::{held, load, refusals, report, WaitOutcome, WaitRequest, POLL_INTERVAL};
use crate::fs::verdict_wait_lease::VerdictWaitLease;
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::adjudication::unapplied_dispute_count;

/// What the stage file and dispute directory say right now.
enum Observation {
    Resumed(Box<Stage>),
    Retired(String),
    Waiting,
}

/// One wait and what its polls have gathered.
pub(super) struct Wait<'a> {
    pub request: &'a WaitRequest<'a>,
    /// The longest one try for the stage dispute lock takes.
    pub handshake: Duration,
    pub round: Round,
    /// Disputes a crashed filing left, which the wait does not count.
    pub crashed: Vec<u32>,
    pub refused: Vec<RecordedRefusal>,
    pub ledger: LedgerFailures,
}

impl Wait<'_> {
    pub(super) fn run(
        &mut self,
        lease: VerdictWaitLease,
        now: &mut dyn FnMut() -> Instant,
        sleep: &mut dyn FnMut(Duration),
    ) -> Result<WaitOutcome> {
        let deadline = now() + self.request.timeout;
        loop {
            if let Some(outcome) = self.settled(false)? {
                return Ok(outcome);
            }
            if let Some(outcome) = self.ledger_failure(false)? {
                return Ok(outcome);
            }
            let current = now();
            if current >= deadline {
                break;
            }
            sleep(POLL_INTERVAL.min(deadline - current));
        }
        self.at_deadline(lease)
    }

    /// The final outcome when the wait is over, with the round ended;
    /// `None` while a verdict is still outstanding. `at_deadline` says the
    /// caller already tried for the stage dispute lock, so it is not taken
    /// again: two `flock` descriptors in one process conflict.
    fn settled(&mut self, at_deadline: bool) -> Result<Option<WaitOutcome>> {
        let request = self.request;
        let stage = load(request)?;
        let before_filings = self.round.filings().len();
        let before_disputes = self.round.ids().len();
        let check = check_filings(request, &mut self.round, &stage)?;
        let changed = self.round.filings().len() != before_filings
            || self.round.ids().len() != before_disputes;
        self.ledger.record(&check.unreadable);
        self.refused.extend(check.refused);
        let (seen, _claim) = self.observe_complete(!check.in_flight.is_empty(), at_deadline)?;
        let outcome = match seen {
            Observation::Resumed(stage) => {
                WaitOutcome::Resumed(report::resumed(request.work_dir, &stage, &self.round.ids()))
            }
            Observation::Retired(reason) => WaitOutcome::Retired(report::retired(
                request.work_dir,
                request.stage_id,
                &self.round.ids(),
                &reason,
            )),
            Observation::Waiting => {
                if self.round.add(open_dispute_ids(request, &self.crashed)) || changed {
                    self.round.save()?;
                }
                return Ok(None);
            }
        };
        self.round.finish()?;
        Ok(Some(outcome))
    }

    /// [`observe`], with a resume observed again under the stage dispute lock:
    /// a hand-back appends its failures to the feedback after it makes the
    /// stage `Executing`, and holds that lock across both.
    fn observe_complete(
        &self,
        in_flight: bool,
        at_deadline: bool,
    ) -> Result<(Observation, Option<OwnedFd>)> {
        let seen = observe(self.request, &self.crashed, in_flight)?;
        if at_deadline || !matches!(seen, Observation::Resumed(_)) {
            return Ok((seen, None));
        }
        match dispute_lock(self.request, self.handshake) {
            Ok(claim) => Ok((observe(self.request, &self.crashed, in_flight)?, claim)),
            Err(error) => {
                tracing::debug!("verdict wait polls again for the dispute lock: {error:#}");
                Ok((Observation::Waiting, None))
            }
        }
    }

    /// The end of a wait whose request ledger stays unreadable, with the
    /// filing kept on record.
    fn ledger_failure(&mut self, at_deadline: bool) -> Result<Option<WaitOutcome>> {
        let Some((id, error)) = self.ledger.gave_up(at_deadline) else {
            return Ok(None);
        };
        let secs = self.request.timeout.as_secs();
        let text = refusals::ledger_unreadable(self.request.stage_id, id, error, secs);
        self.round.save()?;
        Ok(Some(WaitOutcome::Refused(text)))
    }

    /// Gives the lease up. Under the stage dispute lock the daemon either saw
    /// the lease and resumes (reported here) or sees none and retires, and an
    /// undecided stage reports pending. When the lock stays held past the
    /// handshake, the daemon may be applying a verdict after it saw the lease:
    /// the stage is read once more after the timeout, and an undecided one
    /// reports busy, which tells the session to run the command again at once.
    fn at_deadline(&mut self, lease: VerdictWaitLease) -> Result<WaitOutcome> {
        let request = self.request;
        let lock = dispute_lock(request, self.handshake).inspect_err(|error| {
            tracing::warn!("verdict wait ends without the dispute lock: {error:#}")
        });
        if let Some(outcome) = self.settled(true)? {
            return Ok(outcome);
        }
        if let Some(outcome) = self.ledger_failure(true)? {
            return Ok(outcome);
        }
        drop(lease);
        let (stage_id, secs) = (request.stage_id, request.timeout.as_secs());
        if lock.is_err() {
            return Ok(WaitOutcome::Busy(report::busy(stage_id, secs)));
        }
        let text = if is_held_completion(request)? {
            held::completion_pending(request.work_dir, stage_id, secs)
        } else {
            report::pending(request.work_dir, stage_id, &self.round.ids(), secs)
        };
        Ok(WaitOutcome::Pending(text))
    }
}

fn observe(request: &WaitRequest<'_>, crashed: &[u32], in_flight: bool) -> Result<Observation> {
    let unapplied = unapplied_dispute_count(request.work_dir, &load(request)?);
    // Read again after counting: the status judged must be no older than the
    // count, or an apply between the two would read as a held completion.
    let stage = load(request)?;
    if stage.session.as_deref() != Some(request.session_id) {
        return Ok(Observation::Retired(
            "the daemon released this session".to_string(),
        ));
    }
    Ok(match stage.status {
        // A filing in flight has written its request and not yet published it,
        // so the count skips it as orphaned. Listed after the stage load; a
        // request a crashed filing left is in `crashed` and does not count.
        StageStatus::Executing
            if !in_flight && unapplied == 0 && open_dispute_ids(request, crashed).is_empty() =>
        {
            Observation::Resumed(Box::new(stage))
        }
        StageStatus::Completed => Observation::Retired(
            "the daemon's completion run passed and completed the stage; end your turn, and the \
             daemon ends this session"
                .to_string(),
        ),
        StageStatus::Executing | StageStatus::NeedsAdjudication => Observation::Waiting,
        status => Observation::Retired(format!("the stage is {status}")),
    })
}

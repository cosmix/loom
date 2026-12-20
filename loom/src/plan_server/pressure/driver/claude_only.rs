//! The Claude steps with no reviewer beside them: `/address`, the `/pressure` of a Claude-only
//! run, and the `/address` that does not run because no reviewer wrote a review.

use super::step::{state_of, Waited};
use super::RunEnv;
use crate::planning::guidance::PressureCommand;
use crate::pressure::{PressureResult, StepVerdict};

impl RunEnv {
    /// Claude `/pressure` alone, as a pressure session.
    pub(super) fn claude_only_step(&self, round: u32) -> PressureResult {
        PressureResult {
            verdict: self.session_step(round, PressureCommand::Pressure),
            codex_model_used: None,
            agy_model_used: None,
        }
    }

    /// Claude `/address` as a pressure session.
    pub(super) fn address_step(&self, round: u32) -> StepVerdict {
        self.session_step(round, PressureCommand::Address)
    }

    /// Show round `round`'s `/address` as skipped; no session starts. A Stop accepted before the
    /// record still ends the run with none.
    pub(super) fn skip_address_step(&self, round: u32) -> StepVerdict {
        #[cfg(test)]
        {
            let hook = self
                .runs
                .before_skip
                .lock()
                .ok()
                .and_then(|mut slot| slot.take());
            if let Some(hook) = hook {
                hook();
            }
        }
        let (model, effort) = (&self.slots.address_model, &self.slots.address_effort);
        self.publish(|view| view.skip_address(round, model, effort));
        self.continue_unless_stopped(&format!("round {round} /address"))
    }

    /// One Claude step as a session of its own, waited to its end.
    fn session_step(&self, round: u32, command: PressureCommand) -> StepVerdict {
        let step = self.claude_step(round, command);
        let (id, dir) = match self.start_claude(&step) {
            Ok(started) => started,
            Err(verdict) => return verdict,
        };
        let waited = self.wait_claude(&id, &dir, None);
        self.end_claude(&step, &id, state_of(&waited));
        match waited {
            Waited::Marker => {
                self.release_marker_session();
                self.continue_unless_stopped(&step.label)
            }
            other => self.failed_verdict(&step.label, other),
        }
    }

    /// A Stop pressed after a marker still writes no record: the pipeline's next act after the
    /// last step is the record.
    fn continue_unless_stopped(&self, label: &str) -> StepVerdict {
        if self.stopping() {
            self.stop_verdict(label)
        } else {
            StepVerdict::Continue
        }
    }
}

//! The agy half of a `/pressure` step: a read-only agy review beside the Claude session. The
//! run's owner thread (`crate::agy::print`) alone signals and reaps the confined process; this
//! half registers the run's stop handle where Stop and shutdown reach it, waits for the end and
//! settles it into the `agy-<plan>` report as the terminal driver does.

use std::path::Path;
use std::thread;
use std::time::Duration;

use super::driver::RunEnv;
use super::recover::{warn_unfinished_agy, AGY_STOP_WAIT};
use crate::agy::print::PrintStop;
use crate::plan_server::wire::pressure::{AgyState, AgyStatus, StepState};
use crate::pressure::agy_review::{
    agy_model_label, agy_review_request, settle_agy_review, AgyProcess, AgyReview,
};
use crate::pressure::paths::agy_report_path;
use crate::pressure::StepVerdict;

/// How often a finishing agy review is looked at.
const POLL: Duration = Duration::from_millis(500);

/// A running agy review and what the run knows about it.
pub(super) struct AgyHalf {
    process: Box<dyn AgyProcess>,
    stop: PrintStop,
    round: u32,
    /// The agy id `<model>-<effort>` the review runs on.
    label: String,
}

/// How an agy review ended for the pipeline: the verdict and, for a review that ran to an end
/// other than a stop, the id.
pub(super) struct AgyEnd {
    pub(super) verdict: StepVerdict,
    pub(super) model_used: Option<String>,
}

impl AgyHalf {
    /// Register the run's stop handle, then start the review. A run already stopping spawns
    /// nothing and ends the step stopped; a refusal (not signed in, no boundary, prompt too
    /// large) stops it with the reason. Either leaves nothing registered.
    pub(super) fn start(
        env: &RunEnv,
        round: u32,
        invocation: &str,
    ) -> Result<AgyHalf, StepVerdict> {
        let step = format!("round {round} Agy");
        let refused = |reason: String| StepVerdict::Stop {
            step: step.clone(),
            reason,
        };
        let slots = &env.slots;
        let label = agy_model_label(&slots.agy_model, &slots.agy_effort)
            .map_err(|error| refused(format!("{error:#}")))?;
        // The boundary refuses a working directory that is not canonical.
        let root = env.ctx.root().canonicalize().map_err(|error| {
            refused(format!(
                "agy did not start: the repository cannot be resolved: {error}"
            ))
        })?;
        let (model, effort) = (&slots.agy_model, &slots.agy_effort);
        let request = agy_review_request(&root, invocation, model, effort, env.step_idle);
        let stop = PrintStop::new();
        env.run.live().set_agy(stop.clone());
        // Checked after registering: a stop that came earlier is seen here, a later one
        // reaches the registered handle.
        if env.stopping() {
            env.run.live().clear_agy();
            return Err(env.stop_verdict(&step));
        }
        let process = (env.runs.agy_spawn)(&request, &stop).map_err(|error| {
            env.run.live().clear_agy();
            refused(format!("agy did not start: {error:#}"))
        })?;
        env.publish(|view| view.begin_agy(round, model, effort));
        Ok(AgyHalf {
            process,
            stop,
            round,
            label,
        })
    }

    /// The Claude half ended with its marker: wait for the review and settle its end. A failed
    /// review never stops the run; a stopped one does.
    pub(super) fn finish(self, env: &RunEnv) -> AgyEnd {
        let label = format!("round {} Agy", self.round);
        if !self.process.is_finished() {
            env.publish(|view| view.agy_alone());
        }
        while !self.process.is_finished() {
            if env.stopping() {
                self.retire(env);
                return stopped(env, &label);
            }
            thread::sleep(POLL);
        }
        let end = self.process.wait();
        env.run.live().clear_agy();
        let report = Report::of(env);
        let Ok(settled) = settle_agy_review(&end, &report.path);
        let model = env.slots.agy_model.clone();
        // The review's model is reported whatever it produced, as Codex's is.
        let (state, status) = match settled {
            AgyReview::Written => (
                StepState::Done,
                agy_status(model, AgyState::ReviewWritten, Some(report.shown), None),
            ),
            AgyReview::Empty => (
                StepState::Done,
                agy_status(model, AgyState::NoReview, None, None),
            ),
            AgyReview::Failed(error) => (
                StepState::Failed,
                agy_status(model, AgyState::Failed, None, Some(error)),
            ),
            AgyReview::Stopped => {
                let status = agy_status(model, AgyState::NoReview, None, None);
                env.publish(|view| view.finish_agy(self.round, StepState::Stopped, status));
                return stopped(env, &label);
            }
        };
        env.publish(|view| view.finish_agy(self.round, state, status));
        AgyEnd {
            verdict: StepVerdict::Continue,
            model_used: Some(self.label),
        }
    }

    /// The Claude half did not finish, or Codex stopped the run: stop the review.
    pub(super) fn abandon(self, env: &RunEnv) {
        self.retire(env);
    }

    /// Stop the review through its handle and show the step stopped. The end is read only once
    /// the owner finished its teardown; otherwise the run is left to its owner thread, which
    /// still ends it at its deadline.
    fn retire(self, env: &RunEnv) {
        let AgyHalf {
            process,
            stop,
            round,
            ..
        } = self;
        let finished = stop.stop_and_wait(AGY_STOP_WAIT);
        warn_unfinished_agy(finished);
        if finished || process.is_finished() {
            let _ = process.wait();
        }
        env.run.live().clear_agy();
        let model = env.slots.agy_model.clone();
        let status = agy_status(model, AgyState::NoReview, None, None);
        env.publish(|view| view.finish_agy(round, StepState::Stopped, status));
    }
}

fn stopped(env: &RunEnv, label: &str) -> AgyEnd {
    AgyEnd {
        verdict: env.stop_verdict(label),
        model_used: None,
    }
}

fn agy_status(
    model: String,
    state: AgyState,
    report_path: Option<String>,
    error: Option<String>,
) -> AgyStatus {
    AgyStatus {
        model,
        state,
        report_path,
        error,
    }
}

/// The run's agy report: where loom writes it and the repo-relative path the panel links.
struct Report {
    path: std::path::PathBuf,
    shown: String,
}

impl Report {
    fn of(env: &RunEnv) -> Report {
        Report {
            path: agy_report_path(&env.plan.fs_path),
            shown: agy_report_path(Path::new(&env.plan.invocation))
                .display()
                .to_string(),
        }
    }
}

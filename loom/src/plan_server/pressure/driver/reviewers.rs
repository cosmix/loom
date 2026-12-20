//! The reviewers beside a `/pressure` step's Claude session: Codex, agy, or both. They start
//! together, are polled while Claude runs, and finish Codex first, then agy.

use std::path::Path;

use super::super::agy::AgyHalf;
use super::super::codex::CodexHalf;
use super::step::{state_of, Waited};
use super::RunEnv;
use crate::plan_server::wire::pressure::StepState;
use crate::plan_session::kind::SessionDir;
use crate::planning::guidance::PressureCommand;
use crate::pressure::{PressureResult, StepVerdict};

/// What reviews the plan beside one `/pressure` session.
pub(super) struct Reviewers {
    codex: Option<CodexHalf>,
    agy: Option<AgyHalf>,
}

/// The Codex `$pressure` skill and program, when Codex reviews.
pub(super) type CodexArgs<'a> = Option<(&'a str, &'a Path)>;

impl RunEnv {
    /// Claude `/pressure` as a pressure session with Codex `$pressure`, agy, or both beside it.
    pub(super) fn pressure_step(
        &self,
        round: u32,
        codex: CodexArgs<'_>,
        agy: Option<&str>,
    ) -> PressureResult {
        let step = self.claude_step(round, PressureCommand::Pressure);
        let (id, dir) = match self.start_claude(&step) {
            Ok(started) => started,
            Err(verdict) => return no_review(verdict),
        };
        let mut reviewers = match Reviewers::start(self, round, &id, &dir, codex, agy) {
            Ok(reviewers) => reviewers,
            Err(verdict) => {
                self.end_claude(&step, &id, StepState::Stopped);
                return no_review(verdict);
            }
        };
        let waited = self.wait_claude(&id, &dir, Some(&mut reviewers));
        self.end_claude(&step, &id, state_of(&waited));
        match waited {
            Waited::Marker => reviewers.finish(self),
            other => {
                reviewers.abandon(self);
                no_review(self.failed_verdict(&step.label, other))
            }
        }
    }
}

impl Reviewers {
    /// Start Codex, then agy (`agy` is the plan invocation). A start error of either, or a stop
    /// before agy spawned, ends the step with a Stop for that reviewer, after abandoning a
    /// reviewer already started.
    pub(super) fn start(
        env: &RunEnv,
        round: u32,
        session: &str,
        dir: &SessionDir,
        codex: CodexArgs<'_>,
        agy: Option<&str>,
    ) -> Result<Reviewers, StepVerdict> {
        let codex = match codex {
            Some((skill, path)) => match CodexHalf::start(env, round, session, dir, skill, path) {
                Ok(half) => Some(half),
                Err(reason) => return Err(stop(format!("round {round} Codex"), reason)),
            },
            None => None,
        };
        let agy = match agy.map(|invocation| AgyHalf::start(env, round, invocation)) {
            Some(Ok(half)) => Some(half),
            Some(Err(verdict)) => {
                if let Some(codex) = codex {
                    codex.abandon(env);
                }
                return Err(verdict);
            }
            None => None,
        };
        Ok(Reviewers { codex, agy })
    }

    /// Follow what needs following while Claude runs: Codex's pid. agy needs nothing: its
    /// owner thread enforces the deadline and acts on a stop by itself.
    pub(super) fn poll(&mut self, env: &RunEnv) {
        if let Some(codex) = self.codex.as_mut() {
            codex.poll(env);
        }
    }

    /// The Claude half ended with its marker: finish Codex, release the session, then finish
    /// agy. The first Stop wins; a Stop from Codex abandons agy.
    pub(super) fn finish(self, env: &RunEnv) -> PressureResult {
        let Reviewers { codex, agy } = self;
        let mut result = PressureResult {
            verdict: StepVerdict::Continue,
            codex_model_used: None,
            agy_model_used: None,
        };
        if let Some(codex) = codex {
            let finished = codex.finish(env);
            result.verdict = finished.verdict;
            result.codex_model_used = finished.codex_model_used;
        }
        // Codex released it already when it ran; agy alone needs no session.
        env.release_marker_session();
        let Some(agy) = agy else {
            return result;
        };
        if result.verdict != StepVerdict::Continue {
            agy.abandon(env);
            return result;
        }
        let finished = agy.finish(env);
        result.verdict = finished.verdict;
        result.agy_model_used = finished.model_used;
        result
    }

    /// The Claude half did not finish: stop both.
    pub(super) fn abandon(self, env: &RunEnv) {
        if let Some(codex) = self.codex {
            codex.abandon(env);
        }
        if let Some(agy) = self.agy {
            agy.abandon(env);
        }
    }
}

fn no_review(verdict: StepVerdict) -> PressureResult {
    PressureResult {
        verdict,
        codex_model_used: None,
        agy_model_used: None,
    }
}

fn stop(step: String, reason: String) -> StepVerdict {
    StepVerdict::Stop { step, reason }
}

//! Shared pressure pipeline for terminal and planning-session drivers.
//!
//! Drivers run Claude `/pressure`, Codex `$pressure`, the agy review, and Claude
//! `/address`; this module orders rounds, records their results, and coordinates
//! cleanup.

use std::io::Read;
use std::path::Path;

use anyhow::Result;

#[cfg(test)]
mod agy_contract_tests;
pub(crate) mod agy_env;
pub(crate) mod agy_review;
pub mod availability;
#[cfg(test)]
mod codex_log_contract_tests;
pub mod codex_run;
#[cfg(test)]
mod fallback_contract_tests;
pub mod instruction;
pub mod models;
pub mod paths;
pub mod record;
pub mod steps;

pub use availability::{CodexAvailability, MissingCodex};
pub use instruction::{completion_instruction, MarkerHome};
pub use steps::{plan_steps, Step, RECORD_STEP_LABEL};

/// Whether the next pipeline step may run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepVerdict {
    Continue,
    Stop { step: String, reason: String },
}

/// The outcome of concurrent pressure runs, including the actual reviewer models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PressureResult {
    pub verdict: StepVerdict,
    pub codex_model_used: Option<String>,
    /// The agy id `<model>-<effort>` of the review; `None` when agy did not review.
    pub agy_model_used: Option<String>,
}

/// The execution and cleanup operations supplied by each user interface.
pub trait PressureDriver {
    /// Delete `report` if present (each driver may log it).
    fn delete_report(&mut self, report: &Path) -> Result<()>;
    /// Run Claude `/pressure` beside Codex `$pressure` and the agy review; return when all
    /// ended. `codex` is None when Codex does not review; `agy` is the plan invocation when
    /// agy reviews, else None.
    fn run_pressure(
        &mut self,
        round: u32,
        claude: &str,
        codex: Option<&str>,
        agy: Option<&str>,
    ) -> Result<PressureResult>;
    /// Run Claude `/address`.
    fn run_address(&mut self, round: u32, slash: &str) -> Result<StepVerdict>;
    /// No reviewer wrote a review this round, so `/address` does not run. Returns the
    /// verdict the pipeline acts on, so a Stop already accepted can still end the run.
    fn address_skipped(&mut self, round: u32) -> Result<StepVerdict>;
}

/// The plan, models, and date fixed at the start of a pipeline run.
pub struct PipelineInput<'a> {
    pub rounds: u32,
    pub invocation: &'a str,
    pub report: &'a Path,
    /// Absolute filesystem path at which the run started.
    pub plan_path: &'a Path,
    /// The model assigned to the `/pressure` slot.
    pub claude_model: &'a str,
    pub today: chrono::NaiveDate,
    /// Whether the Codex review runs.
    pub codex: bool,
    /// The agy review written by loom beside the plan.
    pub agy_report: &'a Path,
    /// Whether the agy review runs. With `codex` also false every round is Claude alone.
    pub agy: bool,
}

/// The completed record or the first step that stopped the pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipelineOutcome {
    Recorded { line: String },
    RecordSkipped { line: String, why: String },
    Stopped { step: String, reason: String },
}

#[derive(Default)]
struct RoundResults {
    round: u32,
    codex_models: Vec<String>,
    missing_rounds: Vec<u32>,
    agy_models: Vec<String>,
    agy_missing_rounds: Vec<u32>,
}

/// Run the shared step sequence, writing its record before final cleanup.
pub fn run_pipeline(
    driver: &mut dyn PressureDriver,
    input: &PipelineInput<'_>,
) -> Result<PipelineOutcome> {
    anyhow::ensure!(
        input.rounds >= 1,
        "pressure pipeline needs at least one round"
    );
    let steps = plan_steps(
        input.rounds,
        input.invocation,
        input.report,
        input.agy_report,
        input.codex,
        input.agy,
    );
    let mut results = RoundResults::default();
    let mut record_result = None;
    let mut cleanup: Option<anyhow::Error> = None;
    for step in steps {
        let verdict = match step {
            Step::Record => {
                record_result = Some(write_record(input, std::mem::take(&mut results)));
                continue;
            }
            Step::DeleteReport(report) if record_result.is_some() => {
                // Every final delete is attempted; the first failure is kept.
                if let Err(error) = driver.delete_report(&report) {
                    cleanup.get_or_insert(error);
                }
                continue;
            }
            step => match run_step(driver, input, &mut results, step) {
                Ok(verdict) => verdict,
                Err(error) => {
                    // The reports must not outlive a failed step either; the step's error wins.
                    if let Err(cleanup) = delete_reports(driver, input) {
                        tracing::warn!(error = %cleanup, "cannot delete a pressure report");
                    }
                    return Err(error);
                }
            },
        };
        if let StepVerdict::Stop { step, reason } = verdict {
            delete_reports(driver, input)?;
            return Ok(PipelineOutcome::Stopped { step, reason });
        }
    }
    finish(record_result, cleanup)
}

/// The run's result once the final cleanup ran: the record error stays primary, then the
/// first cleanup error, then the outcome.
fn finish(
    record_result: Option<Result<PipelineOutcome>>,
    cleanup: Option<anyhow::Error>,
) -> Result<PipelineOutcome> {
    match record_result {
        Some(Ok(outcome)) => match cleanup {
            Some(error) => Err(error),
            None => Ok(outcome),
        },
        Some(Err(error)) => {
            if let Some(cleanup) = cleanup {
                tracing::warn!(error = %cleanup, "cannot delete a pressure report");
            }
            Err(error)
        }
        None => anyhow::bail!("pressure pipeline did not contain final report cleanup"),
    }
}

/// Delete the Codex report, then the agy report; both are always attempted and the first
/// error is returned.
fn delete_reports(driver: &mut dyn PressureDriver, input: &PipelineInput<'_>) -> Result<()> {
    let first = driver.delete_report(input.report);
    let second = driver.delete_report(input.agy_report);
    first.and(second)
}

fn run_step(
    driver: &mut dyn PressureDriver,
    input: &PipelineInput<'_>,
    results: &mut RoundResults,
    step: Step,
) -> Result<StepVerdict> {
    match step {
        Step::DeleteReport(path) => {
            driver.delete_report(&path)?;
            Ok(StepVerdict::Continue)
        }
        Step::Pressure { claude, codex, agy } => {
            results.round += 1;
            let result =
                driver.run_pressure(results.round, &claude, codex.as_deref(), agy.as_deref())?;
            results
                .codex_models
                .push(result.codex_model_used.unwrap_or_default());
            if input.agy {
                results
                    .agy_models
                    .push(result.agy_model_used.unwrap_or_default());
            }
            Ok(result.verdict)
        }
        Step::Address(slash) => {
            let codex_present = input.codex && review_present(input.report);
            let agy_present = input.agy && review_present(input.agy_report);
            if input.codex && !codex_present {
                results.missing_rounds.push(results.round);
            }
            if input.agy && !agy_present {
                results.agy_missing_rounds.push(results.round);
            }
            if codex_present || agy_present {
                driver.run_address(results.round, &slash)
            } else {
                driver.address_skipped(results.round)
            }
        }
        Step::Record => unreachable!("record is handled by run_pipeline"),
    }
}

/// True only for a regular file holding at least one byte that is not ASCII whitespace or VT (0x0B). Reads in 8 KiB chunks and
/// stops at the first such byte or at EOF; no size limit decides the answer. A missing path, a
/// directory and an unreadable file are absent.
pub(crate) fn review_present(report: &Path) -> bool {
    // Checked before opening: a FIFO at this path would block the open.
    if !report.is_file() {
        return false;
    }
    let Ok(mut file) = std::fs::File::open(report) else {
        return false;
    };
    let mut chunk = [0u8; 8 * 1024];
    loop {
        match file.read(&mut chunk) {
            Ok(0) => return false,
            Ok(read)
                if chunk[..read]
                    .iter()
                    .any(|byte| !byte.is_ascii_whitespace() && *byte != 0x0b) =>
            {
                return true
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return false,
        }
    }
}

fn write_record(input: &PipelineInput<'_>, results: RoundResults) -> Result<PipelineOutcome> {
    let line = record::RecordLine {
        date: input.today,
        claude_model: input.claude_model.to_string(),
        codex_models: results.codex_models,
        rounds: input.rounds,
        missing_rounds: results.missing_rounds,
        codex: input.codex,
        agy_models: results.agy_models,
        agy_missing_rounds: results.agy_missing_rounds,
        agy: input.agy,
    };
    let rendered = line.render();
    let outcome = match record::append_record(input.plan_path, &line)? {
        record::RecordWrite::Written => PipelineOutcome::Recorded { line: rendered },
        record::RecordWrite::PlanMoved => PipelineOutcome::RecordSkipped {
            line: rendered,
            why: "plan moved or changed while saving; the record may be present, inspect the plan before retrying".to_string(),
        },
    };
    Ok(outcome)
}

#[cfg(test)]
mod tests;

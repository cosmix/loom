//! Native worker jobs (Codex and agy) in the tokens pane: which job an agent row belongs to,
//! how a job's outcome and duration read, and the jobs that never got an agent row.

use chrono::{DateTime, Utc};
use ratatui::style::{Color, Style};

use crate::commands::status::ui::theme::StatusColors;
use crate::native_worker::model::{Outcome, Phase, Provider};
use crate::status::data::{CodexJob, StageSummary};
use crate::tokens::{AgentFlow, AgentKind, StageFlow, AGY_PREFIX, CODEX_PREFIX};
use crate::utils::model_display::model_with_effort;

/// The id prefix and job provider of an agent kind that runs native workers: a Codex agent
/// is `codex-<thread id>`, an agy agent is `agy-<session id>`, both cut to the first
/// characters of the thread or session unless two agents of the stage would share the short
/// form. Other kinds run no native worker.
fn native_of(kind: AgentKind) -> Option<(&'static str, Provider)> {
    match kind {
        AgentKind::Codex => Some((CODEX_PREFIX, Provider::Codex)),
        AgentKind::Agy => Some((AGY_PREFIX, Provider::Agy)),
        AgentKind::Main | AgentKind::Subagent => None,
    }
}

/// The stage's native worker jobs (Codex and agy), oldest first.
pub(super) fn jobs_of<'a>(stages: &'a [StageSummary], stage_id: &str) -> &'a [CodexJob] {
    stages
        .iter()
        .find(|stage| stage.id == stage_id)
        .map_or(&[], |stage| stage.codex_jobs.as_slice())
}

/// The job `agent` reads: the first job of the agent's own provider whose thread gives the
/// agent's id. Joined on the provider and the thread alone, as the web dashboard does
/// (`web/src/lib/codex-jobs.ts`), so an agent not yet attributed a `unit_id` still shows its
/// job's outcome in both views. A Codex agent never reads an agy job, nor the reverse.
pub(super) fn job_of<'a>(agent: &AgentFlow, jobs: &'a [CodexJob]) -> Option<&'a CodexJob> {
    let (prefix, provider) = native_of(agent.kind)?;
    if agent.id.len() <= prefix.len() {
        return None;
    }
    jobs.iter().find(|job| {
        job.provider == provider
            && job
                .thread_id
                .as_deref()
                .is_some_and(|thread| format!("{prefix}{thread}").starts_with(&agent.id))
    })
}

/// The jobs no agent row of `stage` reads: a unit that failed before its thread started,
/// or whose rollout has not been found yet.
pub(super) fn unmatched<'a>(stage: &StageFlow, jobs: &'a [CodexJob]) -> Vec<&'a CodexJob> {
    jobs.iter()
        .filter(|job| {
            !stage
                .agents
                .iter()
                .any(|agent| job_of(agent, std::slice::from_ref(*job)).is_some())
        })
        .collect()
}

/// Whether `stage` has a job that is not finished and that no agent row reads: it keeps the
/// stage on the live pane. A finished one is listed under a shown stage but never pins it.
pub(super) fn has_open_job(stage: &StageFlow, jobs: &[CodexJob]) -> bool {
    unmatched(stage, jobs)
        .iter()
        .any(|job| job.phase != Phase::Terminal)
}

/// `23s`, `4m10s`, `1h02m`.
pub(super) fn duration_text(secs: i64) -> String {
    let secs = secs.max(0);
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m{:02}s", secs / 60, secs % 60),
        _ => format!("{}h{:02}m", secs / 3600, secs % 3600 / 60),
    }
}

/// A job's deadline: `25m` for whole minutes, else as [`duration_text`] (`1m30s`).
pub(super) fn deadline_text(secs: u64) -> String {
    let secs = i64::try_from(secs).unwrap_or(i64::MAX);
    if (60..3_600).contains(&secs) && secs % 60 == 0 {
        format!("{}m", secs / 60)
    } else {
        duration_text(secs)
    }
}

/// The outcome (`queued` while the unit waits behind its predecessors, then `running` until
/// it is terminal, `overdue` once it runs past its deadline), how long the job ran (from its
/// start to its end, or to `now` while it runs; time spent queued for a queued one) and its
/// deadline: `running 4m28s / 25m`.
pub(super) fn state_text(job: &CodexJob, now: DateTime<Utc>) -> (String, Style) {
    let end = job.ended_at.unwrap_or(now);
    let secs = (end - job.started_at).num_seconds();
    let overdue = u64::try_from(secs).is_ok_and(|secs| secs > job.deadline_secs);
    let (word, color) = match job.outcome {
        // A terminal job never reads as running, even when its outcome went unrecorded.
        None if job.phase == Phase::Terminal => ("unknown", Color::Yellow),
        // The deadline has not started for a queued job, so it is never overdue.
        None if job.phase == Phase::Queued => ("queued", StatusColors::DIMMED),
        None if overdue => ("overdue", Color::Yellow),
        None => ("running", Color::Blue),
        Some(Outcome::Succeeded) => ("succeeded", Color::Green),
        Some(Outcome::Failed) => ("failed", Color::Red),
        Some(Outcome::Cancelled) => ("cancelled", Color::Yellow),
        Some(Outcome::TimedOut) => ("timed out", Color::Red),
        Some(Outcome::Unknown) => ("unknown", Color::Yellow),
    };
    (
        format!(
            "{word} {} / {}",
            duration_text(secs),
            deadline_text(job.deadline_secs)
        ),
        Style::default().fg(color),
    )
}

/// The model with its reasoning effort after it, e.g. `gpt-6.1-terra/xhigh`.
pub(super) fn model_text(model: Option<&str>, effort: Option<&str>) -> String {
    model_with_effort(model.unwrap_or("—"), effort)
}

#[cfg(test)]
#[path = "tokens_jobs_tests.rs"]
mod tests;

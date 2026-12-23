use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use chrono::Utc;

use crate::commands::hook::reviewer_model;
use crate::units::watch::{self, QueueAnswer};
use crate::units::{attempt, queue, token};
use crate::utils::text::single_line;

use super::engine::{Sleeper, ThreadSleeper, POLL_INTERVAL};
use super::identity;
use super::lease::{
    acquire, deadline_state, finish, prune_results, Acquired, BootClock, DeadlineState, LeaseDir,
    SystemBootClock, SystemOwnerProbe,
};
use super::model::{
    exit_code, BootDeadline, EventOutcome, TerminalOutcome, WaitIdentity, WaitLease, EXIT_UNKNOWN,
};
use super::output;

#[cfg(test)]
#[path = "queue_tests.rs"]
mod tests;

pub(super) fn run_queue(timeout_secs: u64, json: bool) -> Result<()> {
    let scope = match identity::scope_from_environment() {
        Ok(scope) => scope,
        Err(error) => {
            output::emit_unknown(&error.to_string(), json)?;
            std::process::exit(EXIT_UNKNOWN);
        }
    };
    let identity = WaitIdentity {
        canonical_repo: scope.canonical_repo,
        canonical_worktree: scope.canonical_worktree,
        stage_id: scope.stage_id,
        loom_session_id: scope.loom_session_id.clone(),
        parent_session_id: scope.loom_session_id,
        workers: Vec::new(),
    };
    let clock = SystemBootClock;
    let probe = SystemOwnerProbe;
    let dir = LeaseDir::open(&std::env::temp_dir(), &identity)?;
    prune_results(&dir, &clock)?;
    let acquired = acquire(
        &dir,
        &identity,
        Duration::from_secs(timeout_secs),
        env!("LOOM_COMMIT"),
        &clock,
        &probe,
    )?;
    match acquired {
        Acquired::AlreadyWaiting(lease) => {
            super::existing_wait(lease, EventOutcome::AlreadyWaiting, json)
        }
        Acquired::Busy(lease) => super::existing_wait(lease, EventOutcome::Busy, json),
        Acquired::Owner(lease) => own_queue_wait(dir, lease, scope.work_dir, json, &clock),
    }
}

fn own_queue_wait(
    dir: LeaseDir,
    lease: WaitLease,
    work_dir: PathBuf,
    json: bool,
    clock: &SystemBootClock,
) -> Result<()> {
    let initial = output::event(
        &lease,
        EventOutcome::Waiting,
        Some("bounded queue wait started".into()),
    );
    output::emit(&initial, json)?;

    let stage_id = lease.identity.stage_id.as_str();
    let read = || read_queue(&work_dir, stage_id);
    let (outcome, units, detail) = wait_for_queue(&read, &lease.deadline, clock, &ThreadSleeper);
    let units = with_stray(units, attempt::load_stray(&work_dir, stage_id));
    let terminal_outcome = queue_terminal_outcome(&outcome);
    let code = exit_code(&outcome);
    finish(&dir, &lease, terminal_outcome, clock)?;
    let mut terminal = output::event(&lease, outcome, detail);
    terminal.units = units;
    output::emit(&terminal, json)?;
    match code {
        0 => Ok(()),
        code => std::process::exit(code),
    }
}

fn read_queue(work_dir: &Path, stage_id: &str) -> Result<Option<QueueAnswer>, String> {
    let queue = match queue::load(work_dir, stage_id) {
        Ok(Some(queue)) => queue,
        Ok(None) => return Err("this stage has no unit queue".to_owned()),
        Err(error) => return Err(format!("{error:#}")),
    };
    let reviewer = reviewer_model::resolve_for(Some(work_dir), Some(stage_id)).ok();
    let admitted = token::admitted_lines(work_dir, stage_id, reviewer.as_ref())
        .map_err(|error| format!("{error:#}"))?;
    Ok(watch::answer(&queue, admitted, Utc::now()))
}

fn queue_terminal_outcome(outcome: &EventOutcome) -> TerminalOutcome {
    match outcome {
        EventOutcome::Admitted | EventOutcome::Drained | EventOutcome::Decide => {
            TerminalOutcome::Succeeded
        }
        EventOutcome::TimedOut => TerminalOutcome::TimedOut,
        EventOutcome::Interrupted => TerminalOutcome::Interrupted,
        _ => TerminalOutcome::Unknown,
    }
}

fn from_answer(answer: QueueAnswer) -> (EventOutcome, Vec<String>, Option<String>) {
    match answer {
        QueueAnswer::Admitted(lines) => (EventOutcome::Admitted, lines, None),
        QueueAnswer::Drained => (EventOutcome::Drained, Vec::new(), None),
        QueueAnswer::Decide(lines) => (EventOutcome::Decide, lines, None),
    }
}

pub(super) fn wait_for_queue(
    read: &dyn Fn() -> Result<Option<QueueAnswer>, String>,
    deadline: &BootDeadline,
    clock: &dyn BootClock,
    sleeper: &dyn Sleeper,
) -> (EventOutcome, Vec<String>, Option<String>) {
    loop {
        match read() {
            Ok(Some(answer)) => return from_answer(answer),
            Ok(None) => {}
            Err(detail) => return (EventOutcome::Unknown, Vec::new(), Some(detail)),
        }
        match deadline_state(deadline, clock) {
            Ok(DeadlineState::Remaining(remaining)) => {
                sleeper.sleep(POLL_INTERVAL.min(remaining));
            }
            Ok(DeadlineState::Expired) => {
                return (
                    EventOutcome::TimedOut,
                    Vec::new(),
                    Some("deadline expired while the unit queue still moves".into()),
                );
            }
            Ok(DeadlineState::BootChanged) => {
                return (
                    EventOutcome::Interrupted,
                    Vec::new(),
                    Some("system boot changed while waiting".into()),
                );
            }
            Err(error) => {
                return (
                    EventOutcome::Interrupted,
                    Vec::new(),
                    Some(format!("deadline check failed: {error}")),
                );
            }
        }
    }
}

/// `units` with a line per stray path. A path is a file name a worker chose, so each
/// line is flattened: no name can forge another line or steer the terminal.
pub(super) fn with_stray(mut units: Vec<String>, stray: Result<Vec<String>>) -> Vec<String> {
    match stray {
        Ok(paths) => {
            for path in paths {
                units.push(single_line(&format!("stray: {path}")));
            }
        }
        Err(error) => {
            let line = format!("stray: the list cannot be read ({error:#})");
            units.push(single_line(&line));
        }
    }
    units
}

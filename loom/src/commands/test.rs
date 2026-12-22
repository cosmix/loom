//! `loom test`: run one command as a confined test job in a stage worktree.

use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};

use crate::host_verify::test_jobs::wire::{self, RequestFile};
use crate::host_verify::test_jobs::{dir, TestState};

pub(crate) mod report;
pub(crate) mod request;
pub(crate) mod wait;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod tests;

/// Run `loom test [--timeout-secs <n>] -- <command>...` from the current
/// working directory, printing the rendered answer and exiting with its code.
pub fn run(timeout_secs: Option<u64>, command: &[String]) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot determine current working directory")?;
    let (text, code) = execute_in(&cwd, timeout_secs, command, |root, id| {
        wait::await_answer(root, id, wait::WAIT_BUDGET)
    });
    println!("{text}");
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}

struct Prepared {
    root: std::path::PathBuf,
    digest: String,
    id: String,
    requested_at: Option<DateTime<Utc>>,
    marker_time: DateTime<Utc>,
}

fn prepare(cwd: &Path, timeout_secs: Option<u64>, command: &[String]) -> Result<Prepared> {
    let root = request::worktree_root(cwd)?;
    let dir = request::relative_dir(&root, cwd)?;
    let file = RequestFile {
        argv: command.to_vec(),
        dir,
        timeout_secs,
    };
    wire::check_request(&file).map_err(|reason| anyhow::anyhow!("{reason}"))?;
    let digest = wire::command_digest(&file);
    let (id, requested_at, marker_time) = match request::take_pending_marker(&root, &digest)? {
        Some(marker) => (marker.id, Some(marker.requested_at), marker.requested_at),
        None => {
            let now = Utc::now();
            (request::write_request(&root, &file)?, None, now)
        }
    };
    Ok(Prepared {
        root,
        digest,
        id,
        requested_at,
        marker_time,
    })
}

pub(crate) fn execute_in(
    cwd: &Path,
    timeout_secs: Option<u64>,
    command: &[String],
    wait_for: impl FnOnce(&Path, &str) -> wait::Answer,
) -> (String, i32) {
    let prep = match prepare(cwd, timeout_secs, command) {
        Ok(prep) => prep,
        Err(err) => return local_refusal(&format!("{err:#}")),
    };
    let mut answer = wait_for(&prep.root, &prep.id);
    if let wait::Answer::Ended {
        requested_at: ref mut slot,
        ..
    } = answer
    {
        *slot = prep.requested_at;
    }
    if let wait::Answer::Pending { id, note } = &answer {
        let marker = request::PendingMarker {
            id: prep.id.clone(),
            requested_at: prep.marker_time,
        };
        if let Err(error) = request::write_pending_marker(&prep.root, &prep.digest, &marker) {
            return report::render_unsaved(id, note.as_deref(), &error);
        }
    }
    let rendered = report::render(&answer);
    if matches!(answer, wait::Answer::Ended { .. }) {
        request::cleanup_answered(&prep.root, &prep.id);
    }
    rendered
}

fn local_refusal(reason: &str) -> (String, i32) {
    report::render(&wait::Answer::Ended {
        id: String::new(),
        result: dir::refused(TestState::Refused, reason),
        requested_at: None,
        log: None,
    })
}

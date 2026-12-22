//! The plan's commands of one attempt, run through the [`RegenerationRunner`],
//! and the reason a failed one gives.

use std::path::{Component, Path};

use anyhow::{anyhow, ensure, Context, Result};

use super::{cut, shown, RegenerationRunner, REASON_CHARS, SHOWN_CHARS};
use crate::models::dispute::strip_control;
use crate::plan::schema::{ProvisionEntry, RegeneratedPath};
use crate::utils::truncate_start_for_display;

pub(super) fn refuse_leaving_dir(working_dir: &str) -> Result<()> {
    let inside = Path::new(working_dir)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    ensure!(
        inside,
        "working_dir {} leaves the repository",
        shown(working_dir)
    );
    Ok(())
}

pub(super) fn require_dir(root: &Path, working_dir: &str) -> Result<()> {
    let root = root.canonicalize().context("the checkout vanished")?;
    let found = root.join(working_dir).canonicalize();
    ensure!(
        found.is_ok_and(|dir| dir.is_dir() && dir.starts_with(&root)),
        "working_dir {} is absent from the merged tree",
        shown(working_dir)
    );
    Ok(())
}

pub(super) fn provision(
    entries: &[ProvisionEntry],
    runner: &dyn RegenerationRunner,
    root: &Path,
) -> Result<()> {
    for entry in entries {
        runner
            .provision(entry, root)
            .map_err(|reason| command_failure(runner, &entry.command, &reason))?;
    }
    Ok(())
}

pub(super) fn run_commands(
    entries: &[RegeneratedPath],
    runner: &dyn RegenerationRunner,
    root: &Path,
) -> Result<()> {
    for entry in entries {
        runner
            .run(&entry.command, root, &root.join(&entry.working_dir))
            .map_err(|reason| command_failure(runner, &entry.command, &reason))?;
    }
    Ok(())
}

/// A command's error is at the end of its output, so the end of `reason` is
/// kept. A reason that names the command keeps its start as well.
fn command_failure(runner: &dyn RegenerationRunner, command: &str, reason: &str) -> anyhow::Error {
    let end = strip_control(&truncate_start_for_display(reason, SHOWN_CHARS), &[]);
    if !runner.names_command() {
        return anyhow!("{}: {end}", shown(command));
    }
    let line = cut(reason, usize::MAX);
    if line.chars().count() <= REASON_CHARS {
        return anyhow!(line);
    }
    let start = cut(&line, REASON_CHARS - SHOWN_CHARS);
    anyhow!("{}{end}", start.trim_end_matches('…'))
}

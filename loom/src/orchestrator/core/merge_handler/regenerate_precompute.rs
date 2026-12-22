//! The daemon side of a regenerated merge: run the plan's commands for a
//! conflict confined to regenerated paths before the merge is decided.
//!
//! The commands run under the stage's resolver admission lock, so no resolver
//! starts beside them, and never under the merge lock, which relayed commits
//! wait on for seconds only.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};

use crate::git::merge::{
    regenerate_conflict, rev_parse, Regeneration, RegenerationInputs, RegenerationRunner,
    EARLIER_ATTEMPT_FAILED, REFUSED_UNCONFINED,
};
use crate::models::dispute::strip_control;
use crate::models::stage::CommandConfinement;
use crate::orchestrator::busy::{self, BusyOp};
use crate::orchestrator::core::Orchestrator;
use crate::orchestrator::provision::{read_provision_snapshot, run_provision_in_stage};
use crate::orchestrator::signals::with_merge_resolver_lock;
use crate::orchestrator::tick::Phase;
use crate::plan::regenerated::read_snapshot;
use crate::plan::schema::{ProvisionEntry, RegeneratedPath};
use crate::stage_cache::StageCache;
use crate::utils::{truncate_for_display, truncate_start_for_display};
use crate::verify::criteria::{
    plan_confinement, resolve_confinement, run_spec_in_stage_network, CommandSpec, CriterionResult,
    NetworkAccess, DEFAULT_COMMAND_TIMEOUT,
};

/// Directory of the work directory the temporary checkouts are made in.
const SCRATCH_DIR: &str = "regeneration-scratch";

/// Most stderr lines a failure reason keeps, and the most characters of each
/// of its parts.
const DETAIL_LINES: usize = 5;
const DETAIL_CHARS: usize = 300;

/// Runs a regeneration's commands confined, each with its own busy line: a
/// single line around a whole attempt would pass the global busy ceiling with
/// several healthy slow commands and read as a stalled loop.
pub(super) struct ConfinedRunner<'a> {
    pub(super) scratch: &'a Path,
    pub(super) confinement: CommandConfinement,
    pub(super) timeout: Duration,
    /// Where the busy line of each command goes, and the stage it names.
    pub(super) work_dir: &'a Path,
    pub(super) stage_id: &'a str,
}

impl ConfinedRunner<'_> {
    fn busy<T>(&self, f: impl FnOnce() -> T) -> T {
        busy::while_busy(
            self.work_dir,
            Phase::Spawning,
            BusyOp::Regeneration,
            self.stage_id,
            f,
        )
    }

    /// The build cache of the checkout at `root`: beside it, so it is removed
    /// with it. The stage's own cache is writable by the stage's code and is
    /// never read here.
    fn cache(&self, root: &Path) -> Result<StageCache, String> {
        let base = root.parent().unwrap_or(self.scratch).join("cache");
        StageCache::resolve(root, "regeneration", self.scratch, Some(&base))
            .map_err(|error| format!("no build cache for the regeneration: {error:#}"))
    }
}

impl RegenerationRunner for ConfinedRunner<'_> {
    fn names_command(&self) -> bool {
        true
    }

    fn provision(&self, entry: &ProvisionEntry, root: &Path) -> Result<(), String> {
        let named = |error: String| format!("{}: {error}", shown(&entry.command));
        let cache = self.cache(root).map_err(named)?;
        self.busy(|| run_provision_in_stage(std::slice::from_ref(entry), root, Some(&cache)))
    }

    fn run(&self, command: &str, tree: &Path, working_dir: &Path) -> Result<(), String> {
        if self.confinement == CommandConfinement::Inherit {
            return Err(REFUSED_UNCONFINED.to_string());
        }
        let named = |error: String| format!("{}: {error}", shown(command));
        let cache = self.cache(tree).map_err(named)?;
        let result = self
            .busy(|| {
                run_spec_in_stage_network(
                    &CommandSpec::shell(command),
                    Some(tree),
                    Some(working_dir),
                    self.timeout,
                    self.confinement,
                    NetworkAccess::Denied,
                    Some(&cache),
                )
            })
            .map_err(|error| named(shown(&format!("{error:#}"))))?;
        command_outcome(command, &result, self.timeout)
    }
}

/// `Ok` for a command that exited 0, else why it did not.
fn command_outcome(
    command: &str,
    result: &CriterionResult,
    timeout: Duration,
) -> Result<(), String> {
    let command = shown(command);
    if result.timed_out {
        let secs = timeout.as_secs();
        return Err(format!("command timed out after {secs} s: {command}"));
    }
    if result.success {
        return Ok(());
    }
    let exit = match result.exit_code {
        Some(code) => format!("command exited with {code}: {command}"),
        None => format!("command was killed by a signal: {command}"),
    };
    let lines: Vec<&str> = result.stderr.lines().collect();
    let tail: Vec<String> = lines[lines.len().saturating_sub(DETAIL_LINES)..]
        .iter()
        .map(|line| shown_end(line))
        .filter(|line| !line.is_empty())
        .collect();
    if tail.is_empty() {
        return Err(exit);
    }
    // The end of the output says what failed.
    let tail = truncate_start_for_display(&tail.join(" | "), DETAIL_CHARS);
    Err(format!("{exit}: {tail}"))
}

/// Plan or command text as one line safe to print. Line breaks and tabs reach
/// `truncate_for_display`, which makes each a space.
fn shown(text: &str) -> String {
    truncate_for_display(&strip_control(text, &['\n', '\t']), DETAIL_CHARS)
}

/// [`shown`] for command output: the end is kept.
fn shown_end(text: &str) -> String {
    truncate_start_for_display(&strip_control(text, &['\n', '\t']), DETAIL_CHARS)
}

/// What one precompute pass did for a stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Precompute {
    /// Nothing to regenerate, or nothing could be attempted this tick.
    Skipped,
    /// A regenerated tree is stored for the merge into `target_tip`.
    Stored { target_tip: String },
    /// The attempt failed; the merge goes to a resolver.
    Failed,
}

/// What an attempt reads besides the stage's branch and confinement.
struct Attempt {
    entries: Vec<RegeneratedPath>,
    provision: Vec<ProvisionEntry>,
    target_tip: String,
    scratch: PathBuf,
}

impl Attempt {
    /// `None` for a plan with no regenerated paths, before anything is
    /// written.
    fn prepare(repo_root: &Path, work_dir: &Path, target: &str) -> Result<Option<Self>> {
        let entries = read_snapshot(work_dir)?;
        if entries.is_empty() {
            return Ok(None);
        }
        let provision = read_provision_snapshot(work_dir)?;
        let target_tip = rev_parse(repo_root, &format!("refs/heads/{target}"))?;
        let scratch = scratch_dir(work_dir)?;
        Ok(Some(Self {
            entries,
            provision,
            target_tip,
            scratch,
        }))
    }
}

/// The canonical scratch directory of `work_dir`, made when missing: a build
/// cache below it needs an absolute path.
fn scratch_dir(work_dir: &Path) -> Result<PathBuf> {
    let scratch = work_dir.join(SCRATCH_DIR);
    std::fs::create_dir_all(&scratch)
        .and_then(|()| scratch.canonicalize())
        .with_context(|| format!("preparing {}", scratch.display()))
}

impl Orchestrator {
    /// Run the plan's regeneration commands for the merge of `branch` into
    /// `target` when its whole conflict lies in regenerated paths, and store
    /// the resulting tree for the merge that follows. The commands run at the
    /// stage's confinement level; an unconfined stage gets none.
    pub(super) fn precompute_regeneration(
        &mut self,
        stage_id: &str,
        branch: &str,
        target: &str,
    ) -> Precompute {
        let work_dir = self.config.work_dir.clone();
        let stage = match self.load_stage(stage_id) {
            Ok(stage) => stage,
            Err(error) => return skipped(stage_id, &error),
        };
        let confinement = resolve_confinement(
            stage.sandbox.command_confinement,
            plan_confinement(&work_dir),
        );
        let runner = ConfinedRunner {
            scratch: &work_dir.join(SCRATCH_DIR),
            confinement,
            timeout: DEFAULT_COMMAND_TIMEOUT,
            work_dir: &work_dir,
            stage_id,
        };
        self.precompute_with(stage_id, branch, target, &runner, confinement)
    }

    /// [`Self::precompute_regeneration`] with the runner injected.
    fn precompute_with(
        &mut self,
        stage_id: &str,
        branch: &str,
        target: &str,
        runner: &dyn RegenerationRunner,
        confinement: CommandConfinement,
    ) -> Precompute {
        let work_dir = self.config.work_dir.clone();
        let repo_root = self.config.repo_root.clone();
        let attempt = match Attempt::prepare(&repo_root, &work_dir, target) {
            Ok(Some(attempt)) => attempt,
            Ok(None) => return Precompute::Skipped,
            Err(error) => return skipped(stage_id, &error),
        };
        // The target goes in as the commit read above, so a stored tree
        // belongs to the tip this returns even when the target moves meanwhile.
        let inputs = RegenerationInputs {
            repo: &repo_root,
            work_dir: &work_dir,
            scratch_parent: &attempt.scratch,
            target: &attempt.target_tip,
            branch: &format!("refs/heads/{branch}"),
            entries: &attempt.entries,
            provision: &attempt.provision,
            confinement,
        };
        let outcome = with_merge_resolver_lock(&work_dir, stage_id, || {
            Ok(regenerate_conflict(&inputs, runner))
        });
        match outcome {
            Ok(Regeneration::NotApplicable) => Precompute::Skipped,
            Ok(Regeneration::Stored { .. }) => Precompute::Stored {
                target_tip: attempt.target_tip,
            },
            Ok(Regeneration::Failed { reason }) => failed(stage_id, &reason),
            Err(error) => skipped(stage_id, &error),
        }
    }
}

/// Report that no attempt could be made for `stage_id`.
fn skipped(stage_id: &str, error: &anyhow::Error) -> Precompute {
    tracing::warn!(stage_id = %stage_id, error = %format!("{error:#}"), "Could not attempt to regenerate the merge's conflicted outputs");
    Precompute::Skipped
}

/// Report a failed attempt: once when it is fresh, quietly on each later tick
/// that finds it recorded.
fn failed(stage_id: &str, reason: &str) -> Precompute {
    if reason == EARLIER_ATTEMPT_FAILED {
        tracing::debug!(stage_id = %stage_id, reason = %reason, "Not regenerating the merge's conflicted outputs again");
    } else {
        tracing::info!(stage_id = %stage_id, reason = %reason, "Regenerating the merge's conflicted outputs failed");
    }
    Precompute::Failed
}

/// Whether the target, now at `current_tip`, moved since `precomputed` stored
/// its tree: the tree no longer resolves the merge, and the next tick
/// regenerates it.
pub(super) fn target_moved(precomputed: &Precompute, current_tip: &str) -> bool {
    matches!(precomputed, Precompute::Stored { target_tip } if target_tip != current_tip)
}

#[cfg(test)]
#[path = "regenerate_precompute/tests.rs"]
mod tests;

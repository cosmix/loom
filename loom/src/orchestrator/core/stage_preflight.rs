//! Worktree spawn preflight and hook gates.
use super::stage_block::StageBlock;
use super::stage_executor::install_required_hooks;
use super::stage_spawn::AgentKind;
use super::Orchestrator;
use crate::git;
use crate::hooks::find_hooks_dir;
use crate::models::failure::FailureType;
use crate::models::session::Session;
use crate::models::stage::Stage;
use crate::orchestrator::busy::{self, BusyOp};
use crate::orchestrator::terminal::launch::run_host_facts;
use crate::orchestrator::tick::Phase;
use crate::sandbox::preflight::require_confined_host;
use crate::sandbox::{
    absent_grant_dirs, create_grant_dirs, warn_missing_grants, GrantSite, MergedSandboxConfig,
};
use crate::verify::goal_backward::VerificationGap;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
/// Helpers shared by the worktree spawn path. Write-ahead session handling,
/// live-session adoption, and Blocked-transition cleanup live in
/// `session_lifecycle.rs`, and the spawn tail that calls these in
/// `stage_spawn.rs`; this impl keeps what is specific to the spawn sequence.
impl Orchestrator {
    /// Merge, validate and expand this stage's sandbox config at spawn time.
    /// Then creates the directories it grants ([`Self::settle_missing_grants`]).
    /// Writes no settings:
    /// the capsule (`launch/session_settings.rs`) carries the resolved
    /// settings into the session, not `T/.claude/settings.local.json`.
    ///
    /// Returns `false` if the stage was blocked instead (invalid config).
    pub(super) fn validate_stage_sandbox(
        &mut self,
        stage: &Stage,
        stage_id: &str,
        session_id: &str,
    ) -> bool {
        // Defense-in-depth: re-validate at spawn time in case the on-disk
        // config became invalid after `loom init` last accepted it.
        let merged_sandbox = match crate::sandbox::preflight::resolve_spawn_policy(
            &self.config.sandbox_config,
            stage,
        ) {
            Ok(merged) => merged,
            Err(e) => {
                self.block_and_undo_session(
                    stage_id,
                    session_id,
                    FailureType::SandboxSetupFailure,
                    format!("invalid sandbox config at spawn: {e:#}"),
                );
                return false;
            }
        };
        self.settle_missing_grants(&merged_sandbox, stage_id, &self.stage_worktree(stage_id));
        true
    }

    fn stage_worktree(&self, stage_id: &str) -> PathBuf {
        self.config.repo_root.join(".worktrees").join(stage_id)
    }

    /// Create the absent directories `sandbox` grants a session in `cwd`, then
    /// warn about every grant still missing. Runs before the signal is written,
    /// which lists what is missing.
    ///
    /// Creates nothing in manual mode, which starts no session, or on a host the
    /// launch is about to refuse.
    pub(super) fn settle_missing_grants(
        &self,
        sandbox: &MergedSandboxConfig,
        stage_id: &str,
        cwd: &Path,
    ) {
        let home = dirs::home_dir();
        let site = GrantSite {
            cwd,
            work_dir: &self.config.work_dir,
            home: home.as_deref(),
        };
        let absent = absent_grant_dirs(sandbox, &site);
        if !absent.is_empty() && !self.config.manual_mode {
            match self.require_launchable_host() {
                Ok(()) => create_grant_dirs(&absent, &site, stage_id),
                Err(error) => tracing::warn!(
                    %stage_id,
                    %error,
                    "no granted directory was created: the launch checks refuse this host"
                ),
            }
        }
        warn_missing_grants(sandbox, stage_id);
    }

    /// The host checks a launch repeats before it writes anything.
    fn require_launchable_host(&self) -> Result<()> {
        let facts = run_host_facts(&self.config.work_dir)?;
        Ok(require_confined_host(&facts)?)
    }

    /// Require the Claude Code hooks directory to exist for a stage spawn.
    /// Writes nothing: the
    /// capsule already embeds the hooks configuration itself.
    ///
    /// Returns `false` if the stage was blocked instead (hook install failure).
    pub(super) fn require_stage_hooks(&mut self, stage_id: &str, session_id: &str) -> bool {
        if let Err(e) = install_required_hooks(find_hooks_dir(), stage_id) {
            self.block_and_undo_session(
                stage_id,
                session_id,
                FailureType::SandboxSetupFailure,
                format!("{e:#}"),
            );
            return false;
        }
        true
    }

    /// The sandbox and hook checks of a spawn. `false` once a failure is
    /// settled: the stage is Blocked, or the writer's launch is charged.
    pub(super) fn spawn_checks_passed(
        &mut self,
        stage: &Stage,
        session_id: &str,
        kind: AgentKind,
    ) -> bool {
        match kind {
            AgentKind::Implementation => {
                self.validate_stage_sandbox(stage, &stage.id, session_id)
                    && self.require_stage_hooks(&stage.id, session_id)
            }
            AgentKind::Contract => match self.check_writer_spawn(stage) {
                Ok(()) => true,
                Err(e) => {
                    self.writer_launch_failed(&stage.id, session_id, &format!("{e:#}"));
                    false
                }
            },
        }
    }

    /// The sandbox and hook checks for a `Contract` spawn. They block nothing:
    /// the stage session is at work in the stage, so the caller settles the
    /// error with `writer_launch_failed`.
    fn check_writer_spawn(&self, stage: &Stage) -> Result<()> {
        let merged =
            crate::sandbox::preflight::resolve_spawn_policy(&self.config.sandbox_config, stage)
                .context("invalid sandbox config at spawn")?;
        self.settle_missing_grants(&merged, &stage.id, &self.stage_worktree(&stage.id));
        install_required_hooks(find_hooks_dir(), &stage.id)
    }

    /// Write ahead the record of a v2 stage's `Contract` session, mirroring
    /// `write_ahead_session` for the `Stage` session (see its invariant doc).
    /// A failure blocks nothing, as in [`Self::check_writer_spawn`].
    pub(super) fn write_ahead_contract_session(&self, session: &Session) -> Result<()> {
        self.save_session(session)
            .context("Failed to write contract session record ahead of spawn")
    }

    /// Run the stage's `before_stage` pre-condition gate before spawning.
    ///
    /// The gate is a delta-proof: it asserts the feature does NOT exist yet, so
    /// it only holds on the stage's first attempt. Every later spawn — orphan
    /// recovery, `loom stage retry`, crash retry — reuses the same worktree and
    /// branch, where the previous attempt's work is still sitting. Re-running
    /// the gate there fails on that work and marks the stage `Blocked` *before*
    /// a session is spawned, so nothing can finish the work and the next retry
    /// repeats the failure forever. Skip the gate once the workspace holds work.
    ///
    /// # Returns
    /// `Ok(true)` if the spawn may proceed, `Ok(false)` if the stage was marked
    /// `Blocked` because a pre-condition did not hold.
    pub(super) fn before_stage_gate_passed(
        &mut self,
        stage: &Stage,
        worktree_path: &std::path::Path,
        base_branch: &str,
    ) -> Result<bool> {
        if stage.before_stage.is_empty() {
            return Ok(true);
        }

        if self.has_prior_stage_work(stage, worktree_path, base_branch) {
            return Ok(true);
        }
        let stage_id = stage.id.clone();

        println!("  Running before-stage checks for '{stage_id}'...");
        match self.run_before_stage_checks(stage, worktree_path) {
            Ok(gaps) if !gaps.is_empty() => {
                self.block_on_before_stage_gaps(&stage_id, &gaps);
                Ok(false)
            }
            Ok(_) => {
                println!("  ✓ Before-stage checks passed for '{stage_id}'");
                Ok(true)
            }
            Err(e) => {
                eprintln!("Warning: Before-stage checks errored for '{stage_id}': {e}");
                // Continue anyway - before-stage is advisory, don't block on errors
                Ok(true)
            }
        }
    }

    /// Before-stage checks always run confined, so they share the stage's cache.
    ///
    /// Each check runs in its own [`busy::while_busy`] wrap: its timeout bounds that
    /// one check, so several slow healthy checks never add up to a stall. No wrap
    /// encloses this call, since wraps must not nest.
    fn run_before_stage_checks(
        &self,
        stage: &Stage,
        worktree_path: &std::path::Path,
    ) -> Result<Vec<VerificationGap>> {
        let cache = crate::verify::criteria::stage_cache_for(&self.config.work_dir, &stage.id)?;
        let check_dir = before_stage_check_dir(stage, worktree_path);
        let mut gaps = Vec::new();
        for check in &stage.before_stage {
            let found = busy::while_busy(
                &self.config.work_dir,
                Phase::Spawning,
                BusyOp::BeforeStageCheck,
                &stage.id,
                || {
                    crate::verify::before_after::run_before_stage_checks(
                        std::slice::from_ref(check),
                        &check_dir,
                        Some(worktree_path),
                        Some(&cache),
                    )
                },
            )?;
            gaps.extend(found);
        }
        Ok(gaps)
    }

    fn block_on_before_stage_gaps(&mut self, stage_id: &str, gaps: &[VerificationGap]) {
        for gap in gaps {
            eprintln!("  ✗ Before-stage: {}", gap.description);
            eprintln!("    → {}", gap.suggestion);
        }
        eprintln!("Before-stage verification failed for '{stage_id}' - pre-conditions not met");

        let evidence = gaps.iter().map(|gap| gap.description.clone()).collect();
        self.block_stage(
            stage_id,
            StageBlock::new(FailureType::TestFailure, evidence),
        );
    }

    fn has_prior_stage_work(
        &self,
        stage: &Stage,
        worktree_path: &std::path::Path,
        base_branch: &str,
    ) -> bool {
        let stage_id = stage.id.clone();
        let stage_branch = git::branch_name_for_stage(&stage_id);
        if let Some(evidence) = crate::verify::before_after::find_prior_stage_work(
            &stage_branch,
            base_branch,
            &self.config.repo_root,
            worktree_path,
        ) {
            println!("  Skipping before-stage checks for '{stage_id}': {evidence}");
            tracing::info!(
                stage_id = %stage_id,
                evidence = %evidence,
                "Skipping before-stage pre-conditions: workspace already holds work from a previous attempt"
            );
            return true;
        }

        false
    }
}

/// Directory the stage's `before_stage` checks start in.
fn before_stage_check_dir(stage: &Stage, worktree_path: &std::path::Path) -> std::path::PathBuf {
    match &stage.working_dir {
        Some(wd) if wd != "." && !wd.is_empty() => worktree_path.join(wd),
        _ => worktree_path.to_path_buf(),
    }
}

//! Execution loop; final results are a snapshot, never a history of transient failures.
use super::state_identity::{abort_foreign_state, check_lock_identity, LockCheck};
use super::{Orchestrator, OrchestratorResult};
use crate::fs::work_integrity::validate_work_dir_state;
use crate::orchestrator::tick;
use crate::utils::{cleanup_terminal, install_terminal_panic_hook};
use anyhow::{Context, Result};
use chrono::Utc;
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

impl Orchestrator {
    /// Execute until completion, shutdown, or the selected mode's exit condition.
    pub fn run(&mut self) -> Result<OrchestratorResult> {
        install_terminal_panic_hook();
        let started_at = Utc::now();
        let looped = self.run_until_stopped();
        // Every way out of the loop, an error included, stops the host jobs:
        // no waiter may wait on a child this daemon no longer runs.
        self.stop_host_jobs();
        self.stop_native_workers();
        let spawned = looped?;
        // Clear liveness even when the final snapshot cannot be read.
        tick::clear(&self.config.work_dir);
        crate::orchestrator::scheduling_report::clear(&self.config.work_dir);
        cleanup_terminal();
        super::run_result::collect_result(&self.config.work_dir, &self.graph, spawned, started_at)
    }

    /// Initialize, then tick until shutdown or the mode's exit condition;
    /// returns the sessions spawned.
    fn run_until_stopped(&mut self) -> Result<usize> {
        let mut spawned = self.initialize_run()?;
        let mut printed = false;
        let mut status_update = Instant::now();
        loop {
            self.assert_state_identity();
            if self.shutdown_requested() {
                break;
            }
            spawned += self.run_tick(&mut printed)?;
            if !self.config.manual_mode {
                self.poll_run_events(&mut status_update)?;
            }
            if self.run_finished() {
                break;
            }
            self.wait_for_next_tick();
        }
        Ok(spawned)
    }

    // Reconcile before syncing and before orphan recovery: recovery removes merge attribution.
    fn initialize_run(&mut self) -> Result<usize> {
        self.assert_state_identity();
        self.begin_tick_target();
        validate_work_dir_state(&self.config.repo_root)
            .context("Work directory integrity check failed")?;
        // No daemon holds a child of a job left running: settle those first.
        let recovered = crate::host_verify::runner::recover_after_restart(&self.config.work_dir);
        self.report_host_job_recovery(recovered);
        self.recover_native_workers();
        // Ahead of reconcile, the sync and the spawn pass, which can all merge.
        self.start_target_guard();
        self.reconcile_and_update_graph()
            .context("Failed to reconcile active main-repo merge")?;
        self.sync_graph_with_stage_files()
            .context("Failed to sync graph with existing stage files")?;
        let recovered = self
            .recover_current_sessions()
            .context("Failed to recover orphaned sessions")?;
        if recovered > 0 {
            println!("Recovered {recovered} orphaned session(s) - stages reset to Ready");
        }
        self.graph.refresh_ready_status();
        self.sync_queued_status_to_files()
            .context("Failed to sync queued status to files")?;
        self.check_pending_disputes()
            .context("Failed to check pending disputes")?;
        self.apply_pending_verdicts()
            .context("Failed to apply pending verdicts")?;
        let spawned = self
            .spawn_merge_resolution_sessions()
            .context("Failed to spawn merge resolution sessions")?;
        self.sweep_merged_leftovers();
        Ok(spawned)
    }

    // Reconcile before sync on every tick; spools and inboxes drain even in manual mode,
    // which also files refused contract freezes and retires frozen writers here
    // because it polls no monitor.
    fn run_tick(&mut self, printed_view_instructions: &mut bool) -> Result<usize> {
        tick::record(&self.config.work_dir, tick::Phase::Sync);
        self.begin_tick_target();
        self.check_target_guard();
        self.reconcile_and_update_graph()
            .context("Failed to reconcile active main-repo merge")?;
        let synced = self
            .sync_graph_with_stage_files()
            .context("Failed to sync graph with stage files")?;
        self.sync_queued_status_to_files()
            .context("Failed to sync queued status to files")?;
        self.check_pending_disputes()
            .context("Failed to check pending disputes")?;
        self.apply_pending_verdicts()
            .context("Failed to apply pending verdicts")?;
        let merge_sessions_spawned = self
            .spawn_merge_resolution_sessions()
            .context("Failed to spawn merge resolution sessions")?;
        self.drain_stage_spools(&synced);
        self.drain_session_inboxes();
        // Ahead of the runner, so a claimed test job starts in this tick; its answer is
        // published after it, so a job the runner ended is answered in this tick.
        self.drain_test_requests(&synced);
        self.tick_host_jobs();
        self.publish_test_results(&synced);
        self.tick_native_workers();
        self.tick_units();
        self.sweep_merged_leftovers();
        tick::record(&self.config.work_dir, tick::Phase::Spawning);
        self.dispute_refused_freezes();
        self.retire_frozen_writers();
        self.respawn_missing_writers();
        let started = self
            .start_ready_stages()
            .context("Failed to start ready stages")?;
        if started > 0 && !*printed_view_instructions && !self.config.manual_mode {
            *printed_view_instructions = true;
            println!();
            println!("Sessions are now running. To view progress:");
            println!("  loom status               View overall progress");
            println!();
        }
        Ok(merge_sessions_spawned + started)
    }

    fn poll_run_events(&mut self, last_status_update: &mut Instant) -> Result<()> {
        tick::record(&self.config.work_dir, tick::Phase::Events);
        let events = self
            .monitor
            .poll()
            .context("Failed to poll monitor for events")?;
        self.handle_events(events)
            .context("Failed to handle monitor events")?;
        if last_status_update.elapsed() >= self.config.status_update_interval {
            self.print_status_update();
            *last_status_update = Instant::now();
        }
        Ok(())
    }

    fn run_finished(&self) -> bool {
        if self.config.manual_mode {
            return true;
        }
        if self.config.watch_mode {
            return self.all_stages_terminal();
        }
        // Failures keep normal mode alive for operator recovery.
        self.graph.is_complete()
    }

    fn shutdown_requested(&self) -> bool {
        self.config
            .shutdown_flag
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
    }

    fn wait_for_next_tick(&self) {
        tick::record(&self.config.work_dir, tick::Phase::Idle);
        let started = Instant::now();
        while started.elapsed() < self.config.poll_interval && !self.shutdown_requested() {
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// A daemon's singleton lock stays flocked on its original inode even if
    /// the state directory is deleted and recreated under it (e.g. `loom
    /// clean --all` followed by `loom init` for a different plan). Detect
    /// that swap and abort rather than keep writing this process's stale
    /// in-memory graph into the new plan's stage files. No-op when
    /// `lock_identity` is unset (foreground run, tests).
    ///
    /// This check runs once per tick here, and a second time in the
    /// daemon's accept loop (`daemon::server::lifecycle::watch_lock_identity`);
    /// a swap landing in the middle of a tick's writes is a known sub-tick
    /// window neither check closes.
    fn assert_state_identity(&self) {
        let Some(held) = self.config.lock_identity else {
            return;
        };
        match check_lock_identity(&self.config.work_dir, held) {
            LockCheck::Intact => {}
            LockCheck::Missing => abort_foreign_state(&format!(
                "state directory {} no longer holds this daemon's orchestrator.lock; \
                 it was removed under the running daemon",
                self.config.work_dir.display()
            )),
            LockCheck::Replaced { found } => abort_foreign_state(&format!(
                "orchestrator.lock at {} is now inode {} on device {}, not the one this \
                 daemon holds; the state directory was recreated under the running daemon",
                self.config.work_dir.display(),
                found.ino,
                found.dev
            )),
        }
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;

//! Session lifecycle helpers for stage spawn.
//!
//! Write session records before linking stages and clean up failed pre-spawn
//! attempts. Live-session adoption is handled by `session_adoption.rs`.

use anyhow::Result;
use chrono::Utc;

use crate::models::failure::FailureType;
use crate::models::session::{Session, SessionType};
use crate::models::stage::Stage;
use crate::orchestrator::scheduling_report::BlockReason;

use super::companion::track_contract_session;
use super::stage_block::StageBlock;
use super::Orchestrator;

/// A launch refused because the stage was put on hold after the executor read
/// it. `update_stage` writes on `Ok`, so the refusal has to be an `Err`.
#[derive(Debug)]
pub(super) struct HeldAtLaunch;

impl std::fmt::Display for HeldAtLaunch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the stage was put on hold before its launch")
    }
}

impl std::error::Error for HeldAtLaunch {}

impl Orchestrator {
    /// Resolve the session for this spawn attempt (reusing a pending
    /// recovery signal's session ID if one exists) and write its record to
    /// disk BEFORE the stage is marked Executing.
    ///
    /// Session discovery (`loom attach`, orphan recovery, `loom status`) all
    /// read `.loom/work/sessions/*.md`; writing the record only after the agent is
    /// spawned left a window where a daemon crash produced a live,
    /// unreachable agent with no record on disk at all. Invariant enforced
    /// from here on: a stage is Executing only if `stage.session` names a
    /// session record that exists on disk.
    ///
    /// Returns `None` if the write-ahead failed; the stage has already been
    /// marked Blocked and the caller should return without spawning.
    pub(super) fn write_ahead_session(
        &mut self,
        stage: &Stage,
        stage_id: &str,
    ) -> Option<(Session, Option<(String, std::path::PathBuf)>)> {
        let recovery_signal = self.pending_recovery_signal(stage);
        let mut session = Session::new();
        if let Some((recovery_session_id, _)) = &recovery_signal {
            session.id = recovery_session_id.clone();
        }
        // Populate the identity fields the spawn machinery would otherwise
        // only set inside `prepare_session_launch` at spawn time: the
        // tracking key (derived from stage id + session type) and the lane
        // the spawn is actually going to use. Both need to be right in the
        // record written below, before any spawn has happened.
        session.assign_to_stage(stage_id.to_string());

        if let Err(e) = self.save_session(&session) {
            let err_msg =
                format!("Failed to write session record ahead of spawn for {stage_id}: {e:#}");
            self.block_stage(
                stage_id,
                StageBlock::new(FailureType::InfrastructureError, vec![err_msg]),
            );
            return None;
        }
        // The id is about to name a new process: a latch set for the attempt
        // that crashed under it would swallow this attempt's crash and strand
        // the stage `Executing` on a dead session.
        if recovery_signal.is_some() {
            self.reported_crashes.remove(&session.id);
        }
        Some((session, recovery_signal))
    }

    /// Resolve the session for a knowledge-stage spawn and write its record
    /// ahead of the stage being marked Executing, mirroring
    /// `write_ahead_session` for worktree stages: a daemon crash between
    /// "Executing" and a live agent must never leave the stage pointing at a
    /// session record that does not exist on disk.
    ///
    /// Returns `Ok(None)` if the stage was marked Blocked instead; the
    /// caller should return without spawning.
    pub(super) fn write_ahead_knowledge_session(
        &mut self,
        stage_id: &str,
    ) -> Result<Option<Session>> {
        let session = Session::new_knowledge(stage_id);
        let prior = self.load_stage(stage_id)?;
        crate::verify::completion::knowledge_baseline::capture(
            &self.config.work_dir,
            &self.config.repo_root,
            &session.id,
            prior.session.as_deref(),
        )?;
        if let Err(e) = self.save_session(&session) {
            let err_msg = format!(
                "Failed to write session record ahead of spawn for knowledge stage {stage_id}: {e:#}"
            );
            self.block_stage(
                stage_id,
                StageBlock::new(FailureType::InfrastructureError, vec![err_msg]),
            );
            return Ok(None);
        }

        if !self.mark_knowledge_executing(stage_id, &session.id) {
            return Ok(None);
        }
        self.mark_graph_executing(stage_id)?;

        Ok(Some(session))
    }

    /// Mark a knowledge stage Executing, linked to `session_id`, in ONE locked
    /// update so "Executing" and "session assigned" can never disagree. Returns
    /// `false` when the launch was deferred (held) or the stage blocked, and the
    /// caller must not spawn.
    fn mark_knowledge_executing(&mut self, stage_id: &str, session_id: &str) -> bool {
        let Err(e) = self.update_stage(stage_id, |current| {
            // A knowledge launch is always a fresh attempt.
            if current.held {
                return Err(HeldAtLaunch.into());
            }
            current.try_mark_executing()?;
            current.begin_attempt(Utc::now());
            current.assign_session(session_id.to_string());
            Ok(())
        }) else {
            return true;
        };
        if e.is::<HeldAtLaunch>() {
            self.defer_held_launch(stage_id, session_id);
        } else {
            self.block_and_undo_session(
                stage_id,
                session_id,
                FailureType::InfrastructureError,
                format!("Failed to mark knowledge stage executing: {e:#}"),
            );
        }
        false
    }

    /// Mark a stage Blocked with an `InfrastructureError` after a failure that
    /// occurred *after* the spawn succeeded — a real agent is running under
    /// the session `stage.session` already names (O-11).
    ///
    /// Because the spawn already succeeded, the session record it produced
    /// must be left alone: deleting it or unlinking `stage.session` here would
    /// orphan a live agent instead of a stray file. That is what distinguishes
    /// this from [`Self::block_and_undo_session`], which is for failures
    /// *before* a spawn ever ran. We reload from disk (the in-memory copy may
    /// be stale) and best-effort transition + persist; failures here are
    /// logged, not propagated.
    pub(super) fn block_stranded_stage(&mut self, stage_id: &str, err_msg: String) {
        eprintln!("Stage '{stage_id}' blocked due to spawn-setup failure: {err_msg}");
        if !self.block_stage(
            stage_id,
            StageBlock::new(FailureType::InfrastructureError, vec![err_msg]),
        ) {
            eprintln!("Failed to persist Blocked state for '{stage_id}'");
        }
    }

    /// Remove a write-ahead session record whose agent never started.
    pub(super) fn discard_write_ahead_record(&self, session_id: &str) {
        let session_path = self
            .config
            .work_dir
            .join("sessions")
            .join(format!("{session_id}.md"));
        if let Err(e) = std::fs::remove_file(&session_path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                eprintln!("Warning: failed to remove stranded session record '{session_id}': {e}");
            }
        }
    }

    /// Stop a launch the stage's hold forbids: drop its write-ahead record
    /// and defer the stage (a hold is not a failure, so nothing is blocked).
    /// A reused recovery signal stays on disk for the next attempt.
    pub(super) fn defer_held_launch(&mut self, stage_id: &str, session_id: &str) {
        self.discard_write_ahead_record(session_id);
        self.spawn_blocks
            .insert(stage_id.to_string(), BlockReason::Held);
    }

    /// Mark a stage Blocked and undo an in-flight session write-ahead.
    ///
    /// The spawn paths write `.loom/work/sessions/<id>.md` and link
    /// `stage.session` to it BEFORE a session is actually spawned (see
    /// `write_ahead_session` and `launch_knowledge_stage`). A failure between
    /// that write-ahead and a successful spawn — invalid sandbox config, hook
    /// install, signal generation, the spawn call itself — must not leave the
    /// stage pointing at a session record for an agent that never started.
    /// This first attempts to delete the record, then clears `stage.session`
    /// while marking the stage Blocked. The operations are separate: deletion
    /// or the stage update can fail, leaving inconsistent on-disk state.
    ///
    /// Only for failures BEFORE a spawn succeeds. A failure after the spawn
    /// has already produced a live agent must use [`Self::block_stranded_stage`]
    /// instead, which leaves the (now real) session record alone.
    pub(super) fn block_and_undo_session(
        &mut self,
        stage_id: &str,
        session_id: &str,
        failure_type: FailureType,
        err_msg: String,
    ) {
        eprintln!("Stage '{stage_id}' blocked: {err_msg}");
        self.discard_write_ahead_record(session_id);
        let block = StageBlock {
            release_session: true,
            ..StageBlock::new(failure_type, vec![err_msg])
        };
        if !self.block_stage(stage_id, block) {
            eprintln!("Failed to persist Blocked state for '{stage_id}'");
        }
    }

    /// Insert a spawned session into `active_sessions`, refusing to replace a
    /// tracked session that may still be running.
    ///
    /// A `SessionType::Contract` session is routed to the companion map
    /// instead of `active_sessions`, under the same live-incumbent guard.
    ///
    /// A plain `.insert()` would drop the daemon's only handle on a live
    /// agent the moment a second session spawned into the same worktree, so
    /// an incumbent entry is kept whenever it is alive or its liveness cannot
    /// be established (a probe error). An incumbent the backend proves dead
    /// is replaced: that is the state left behind when another process (for
    /// example `loom stage reset --kill-session`) kills the session and
    /// rewrites the stage file while the daemon still holds its entry, and
    /// keeping it would leave every replacement session unmonitored.
    ///
    /// Returns `true` if the session was inserted, `false` if refused because
    /// a live (or unverifiable) entry already existed.
    pub(super) fn insert_active_session(&mut self, stage_id: &str, session: Session) -> bool {
        if session.session_type == SessionType::Contract {
            return self.insert_contract_session(stage_id, session);
        }
        if let Some(existing) = self.active_sessions.get(stage_id) {
            if !matches!(self.backend.is_session_alive(existing), Ok(false)) {
                tracing::error!(
                    stage_id = %stage_id,
                    incumbent_session = %existing.id,
                    rejected_session = %session.id,
                    "Refusing to evict an already-tracked active session"
                );
                return false;
            }
            tracing::warn!(
                stage_id = %stage_id,
                incumbent_session = %existing.id,
                replacement_session = %session.id,
                "Replacing a dead tracked session with its replacement"
            );
        }
        self.active_sessions.insert(stage_id.to_string(), session);
        true
    }

    fn insert_contract_session(&mut self, stage_id: &str, session: Session) -> bool {
        // The launch path names the new writer in the stage before tracking it,
        // so the incumbent is whatever is tracked, named or not.
        if let Some(existing) = self.contract_sessions.get(stage_id) {
            if !matches!(self.backend.is_session_alive(existing), Ok(false)) {
                tracing::error!(
                    stage_id = %stage_id,
                    incumbent_session = %existing.id,
                    rejected_session = %session.id,
                    "Refusing to evict an already-tracked active session"
                );
                return false;
            }
            tracing::warn!(
                stage_id = %stage_id,
                incumbent_session = %existing.id,
                replacement_session = %session.id,
                "Replacing a dead tracked session with its replacement"
            );
        }
        track_contract_session(self, stage_id, session);
        true
    }

    /// Track a session the backend just spawned. A refusal means the new agent
    /// runs beside a tracked one, so the stage is blocked for an operator to
    /// stop one of them instead of leaving the new session unmonitored.
    ///
    /// Returns `true` if the session is tracked.
    pub(super) fn track_spawned_session(&mut self, stage_id: &str, session: Session) -> bool {
        let incumbent = if session.session_type == SessionType::Contract {
            self.contract_sessions.get(stage_id)
        } else {
            self.active_sessions.get(stage_id)
        }
        .map(|s| s.id.clone());
        let new_id = session.id.clone();
        if self.insert_active_session(stage_id, session) {
            return true;
        }
        let incumbent = incumbent.unwrap_or_default();
        self.block_stranded_stage(
            stage_id,
            format!(
                "session '{new_id}' was spawned for stage '{stage_id}' while session \
                 '{incumbent}' is still tracked; stop the one that should not run, then \
                 retry the stage"
            ),
        );
        false
    }

    /// If the stage's recorded session points at an existing `recovery-*` signal
    /// file, return `(recovery_session_id, signal_path)` so the spawn path can
    /// reuse it and deliver the recovery context (C-5).
    pub(super) fn pending_recovery_signal(
        &self,
        stage: &Stage,
    ) -> Option<(String, std::path::PathBuf)> {
        let session_id = stage.session.as_ref()?;
        if !session_id.starts_with("recovery-") {
            return None;
        }
        let signal_path = self
            .config
            .work_dir
            .join("signals")
            .join(format!("{session_id}.md"));
        if signal_path.exists() {
            Some((session_id.clone(), signal_path))
        } else {
            None
        }
    }

    /// Remove `recovery-<stage_id>-*` signal files that do not belong to the
    /// session about to spawn, so stale recovery signals from prior attempts do
    /// not accumulate in `.loom/work/signals/` (C-5).
    ///
    /// Recovery session IDs are `recovery-<stage_id>-<8hex>-<timestamp>`. We
    /// match the trailing `<8hex>-<timestamp>` shape exactly so a sibling stage
    /// whose ID shares this stage's prefix (e.g. `auth` vs `auth-tests`) is not
    /// caught by a naive `starts_with` — the prefix-collision class behind O-5.
    pub(super) fn cleanup_stale_recovery_signals(&self, stage_id: &str, keep_session_id: &str) {
        let signals_dir = self.config.work_dir.join("signals");
        let prefix = format!("recovery-{stage_id}-");
        let keep_file = format!("{keep_session_id}.md");
        let Ok(entries) = std::fs::read_dir(&signals_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name == keep_file {
                continue;
            }
            let Some(stem) = name.strip_suffix(".md") else {
                continue;
            };
            let Some(suffix) = stem.strip_prefix(&prefix) else {
                continue;
            };
            // Suffix must be exactly `<8hex>-<digits>` for this stage — not a
            // sibling stage whose ID begins with `stage_id-`.
            if is_recovery_id_suffix(suffix) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Whether `suffix` is the `<8hex>-<timestamp>` tail of a recovery session ID.
///
/// Used to distinguish this stage's recovery signals from those of a sibling
/// stage whose ID merely begins with `<stage_id>-`.
fn is_recovery_id_suffix(suffix: &str) -> bool {
    let Some((hex, ts)) = suffix.split_once('-') else {
        return false;
    };
    hex.len() == 8
        && hex.chars().all(|c| c.is_ascii_hexdigit())
        && !ts.is_empty()
        && ts.chars().all(|c| c.is_ascii_digit())
}

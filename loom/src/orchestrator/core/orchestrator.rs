//! Main Orchestrator struct and public interface

use anyhow::Result;
use chrono::{DateTime, Utc};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::language::{detect_project_languages, DetectedLanguage};
use crate::models::session::{Session, SessionExitReason};
use crate::models::worktree::Worktree;
use crate::native_worker::runner::NativeRunner;
use crate::orchestrator::adjudication::{AdjudicatorRegistry, Escalation};
use crate::orchestrator::monitor::{Monitor, MonitorConfig};
use crate::plan::schema::SandboxConfig;
use crate::plan::ExecutionGraph;
use crate::skills::SkillIndex;

use super::clear_status_line;
use super::tick_state::TickStates;
use crate::orchestrator::liveness::LivenessService;
use crate::orchestrator::terminal::TmuxBackend;

/// Configuration for the orchestrator
#[derive(Debug, Clone)]
pub struct OrchestratorConfig {
    pub max_parallel_sessions: usize,
    /// Whether `max_parallel_sessions` binds as given: true when `loom run -p`
    /// was passed, and for every caller that sets the field itself (tests);
    /// false lets `ceilings.max_parallel` decide again on each tick (DP11).
    pub max_parallel_from_flag: bool,
    pub poll_interval: Duration,
    pub manual_mode: bool,
    /// Watch mode: continuously spawn ready stages until all are terminal
    pub watch_mode: bool,
    pub work_dir: PathBuf,
    pub repo_root: PathBuf,
    /// How often to print status updates during polling (default: 30 seconds)
    pub status_update_interval: Duration,
    /// Enable automatic merge when stages complete (default: true)
    pub auto_merge: bool,
    /// Base branch to use for stages with no dependencies (from config.toml)
    pub base_branch: Option<String>,
    /// Directory containing skill files (default: the installed Claude skills dir)
    pub skills_dir: Option<PathBuf>,
    /// Enable skill routing recommendations in signals (default: true)
    pub enable_skill_routing: bool,
    /// Plan-level sandbox configuration (defaults for all stages)
    pub sandbox_config: SandboxConfig,
    /// Shutdown flag for graceful termination (used by daemon)
    pub shutdown_flag: Option<Arc<AtomicBool>>,
    /// Identity of the singleton lock file this daemon holds open, captured
    /// once at startup. `None` outside the daemon (foreground run, tests)
    /// disables the per-tick check for a recreated state directory.
    pub lock_identity: Option<super::state_identity::LockIdentity>,
    /// The plan this orchestrator's execution graph was built from, read once
    /// at startup from `config.toml`. Used by the recovery sync to reject
    /// stage files that belong to a different plan than the one running.
    pub plan_id: Option<String>,
    /// How long a takedown waits for a killed agent to exit before calling it
    /// a survivor; tests set a short value.
    pub kill_confirm_timeout: Duration,
}

/// Default [`OrchestratorConfig::kill_confirm_timeout`], also the window
/// `loom stage reset --kill-session` waits. A loom-started `claude` took 1.7s
/// to 2.2s to exit after the kill on macOS; 6s is about 2.7 times that.
pub const DEFAULT_KILL_CONFIRM_TIMEOUT: Duration = Duration::from_secs(6);

impl Default for OrchestratorConfig {
    fn default() -> Self {
        Self {
            max_parallel_sessions: crate::user_config::ceilings::DEFAULT_MAX_PARALLEL as usize,
            max_parallel_from_flag: true,
            poll_interval: Duration::from_secs(5),
            manual_mode: false,
            watch_mode: false,
            work_dir: PathBuf::from(".loom/work"),
            repo_root: PathBuf::from("."),
            status_update_interval: Duration::from_secs(30),
            auto_merge: true,
            base_branch: None,
            skills_dir: None, // Defaults to the installed Claude skills dir
            enable_skill_routing: true,
            sandbox_config: SandboxConfig::default(),
            shutdown_flag: None,
            lock_identity: None,
            plan_id: None,
            kill_confirm_timeout: DEFAULT_KILL_CONFIRM_TIMEOUT,
        }
    }
}

/// A stall park that has not finished: the stage is latched `NeedsHandoff` and
/// still owes its operator this review.
#[derive(Debug, Clone)]
pub(super) struct PendingPark {
    pub(super) session_id: String,
    pub(super) review_reason: String,
    pub(super) reason: SessionExitReason,
}

/// Main orchestrator coordinating stage execution
pub struct Orchestrator {
    pub(super) config: OrchestratorConfig,
    pub(super) graph: ExecutionGraph,
    pub(super) active_sessions: HashMap<String, Session>,
    /// The contract writer running beside a stage session, by stage id.
    pub(super) contract_sessions: HashMap<String, Session>,
    pub(super) active_worktrees: HashMap<String, Worktree>,
    pub(super) monitor: Monitor,
    /// Track reported crashes to avoid duplicate messages
    pub(super) reported_crashes: HashSet<String>,
    /// Session backend — spawns and kills tmux sessions.
    pub(super) backend: Arc<TmuxBackend>,
    /// Liveness probe (shared with the monitor thread).
    pub(super) liveness: LivenessService,
    /// Skill index for generating skill recommendations in signals
    pub(super) skill_index: Option<SkillIndex>,
    /// Detected project languages for signal skill injection
    pub(super) detected_languages: Vec<DetectedLanguage>,
    /// Merge retry and skip-log suppression for each stage.
    pub(super) tick_states: TickStates,
    /// Target branch resolved for the current tick.
    pub(super) tick_target: Option<String>,
    /// Stages whose spool drain has already been reported as failing.
    /// Prevents the 5-second poll loop from flooding the logs.
    pub(super) spool_drain_error_logged: HashSet<String>,
    /// Adjudicator entry points. Stateless: dispute state lives on disk, so
    /// this survives a daemon restart without losing anything. Disputes are
    /// adjudicated by a session the terminal backend spawns on demand, so
    /// nothing is resolved up front.
    pub(super) adjudicators: AdjudicatorRegistry,
    /// Why each ready-but-unstarted stage did not spawn on the current tick.
    ///
    /// `start_stage` records its decline reason here and clears the entry when
    /// the stage does spawn; `start_ready_stages` serialises the map to
    /// `.loom/work/scheduling.json` at the end of every pass. Populated fresh each
    /// tick, so it never reports a reason that has since gone away.
    pub(super) spawn_blocks: HashMap<String, crate::orchestrator::scheduling_report::BlockReason>,
    /// Why the Codex lane is unavailable while an unfinished stage lists
    /// codex; refreshed every scheduling pass and published with the report.
    pub(super) codex_lane_note: Option<String>,
    /// Why the agy lane is unavailable while an unfinished stage lists agy;
    /// refreshed every scheduling pass and published with the report.
    pub(super) agy_lane_note: Option<String>,
    /// Current session records (stage id to session id) found dead at startup
    /// but too young to judge; re-judged on every scheduling pass. In memory only.
    pub(super) deferred_orphans: HashMap<String, String>,
    /// Stall parks deferred by a held admission lock or a surviving agent, by
    /// stage id; the handoff retry finishes them. In memory only: after a
    /// daemon restart such a stage is requeued. Persist it in the stage record
    /// if a restart is ever seen to lose a review.
    pub(super) pending_parks: HashMap<String, PendingPark>,
    /// When each stage was first seen ready-but-unstarted, for "queued for X".
    ///
    /// In-memory only: a daemon restart is a fresh scheduling attempt, so
    /// resetting the clock is the honest reading.
    pub(super) queued_since: HashMap<String, DateTime<Utc>>,
    /// The inputs a stage's blocked merge was last retried with and when, so
    /// a retry is skipped while nothing it depends on changed and the entry
    /// is under ten minutes old. In memory only: a daemon restart retries once.
    pub(super) blocked_merge_inputs: HashMap<String, (u64, Instant)>,
    /// When a stage's last retry ended in `FastForwardRefused`, which is not
    /// memoized (a transient lock clears with nothing the fingerprint sees):
    /// such a retry runs at most once a minute.
    pub(super) refused_merge_attempts: HashMap<String, Instant>,
    pub(super) held_merges: HashMap<String, super::merge_handler::HeldMerge>,
    /// Merged stages whose leftover cleanup is deferred: when the deferral
    /// was first seen, and whether its warning is recorded. In memory only.
    pub(super) deferred_cleanups: HashMap<String, (Instant, bool)>,
    /// Merged stages whose leftover worktree and branch have been dealt with
    /// this daemon session: cleaned up, or refused or failed and reported.
    /// A deferred cleanup is not recorded here and is retried every tick. In
    /// memory only: a daemon restart sweeps once more.
    pub(super) settled_leftovers: HashSet<String>,
    /// The target guard's hold as of the last `check_target_guard`; `None`
    /// while the target is clear. A check that errors leaves it held. In
    /// memory: the guard record in the state directory is the source of truth.
    pub(super) target_hold: Option<crate::git::target_guard::Hold>,
    /// Whether `target_hold` was printed for the operator. A hold judged
    /// while the merge lock was busy, or kept for an error, was not.
    pub(super) target_hold_announced: bool,
    /// The last target-guard error logged, so a repeating one logs once.
    pub(super) target_guard_error: Option<String>,
    /// The last error of a merged-ness probe against the accepted tip, so one
    /// repeating for every stage on every tick logs once.
    pub(super) merge_probe_error: Option<String>,
    /// Injectable Remote Control probe, so crash classification is unit
    /// testable without depending on the host's own claude install.
    pub(super) remote_control_active: fn(&Path) -> bool,
    /// The host-job runner `tick_host_jobs` drives; `None` when it could not
    /// be built, which leaves host jobs disabled for this run.
    pub(super) host_jobs: Option<crate::host_verify::runner::HostJobRunner>,
    /// Starts, reaps and settles native worker supervisors.
    pub(super) native_workers: NativeRunner,
    /// The unit scheduler's memory between ticks (`unit_dispatch`).
    pub(super) units: super::unit_dispatch::UnitTickState,
}

impl Orchestrator {
    /// Create a new orchestrator from config and execution graph
    pub fn new(config: OrchestratorConfig, graph: ExecutionGraph) -> Result<Self> {
        if config.max_parallel_sessions == 0 {
            anyhow::bail!("max_parallel_sessions must be at least 1");
        }
        let backend = Arc::new(TmuxBackend::new(config.work_dir.clone()));
        let liveness = LivenessService::new(Arc::clone(&backend));
        let monitor = Self::new_monitor(&config, liveness.clone());

        let skill_index = Self::load_skill_index(&config);
        let detected_languages = detect_project_languages(&config.repo_root);
        Self::reconcile_plan_amendments(&config);

        Ok(Self {
            native_workers: NativeRunner::new(config.work_dir.clone()),
            host_jobs: super::host_jobs::daemon_runner(&config.work_dir),
            config,
            graph,
            active_sessions: HashMap::new(),
            contract_sessions: HashMap::new(),
            active_worktrees: HashMap::new(),
            monitor,
            reported_crashes: HashSet::new(),
            backend,
            liveness,
            skill_index,
            detected_languages,
            tick_states: TickStates::default(),
            tick_target: None,
            spool_drain_error_logged: HashSet::new(),
            adjudicators: AdjudicatorRegistry::new(),
            spawn_blocks: HashMap::new(),
            codex_lane_note: None,
            agy_lane_note: None,
            deferred_orphans: HashMap::new(),
            pending_parks: HashMap::new(),
            queued_since: HashMap::new(),
            blocked_merge_inputs: HashMap::new(),
            refused_merge_attempts: HashMap::new(),
            held_merges: HashMap::new(),
            deferred_cleanups: HashMap::new(),
            settled_leftovers: HashSet::new(),
            target_hold: None,
            target_hold_announced: false,
            target_guard_error: None,
            merge_probe_error: None,
            remote_control_active: crate::remote_control::resolve,
            units: Default::default(),
        })
    }

    /// A monitor that polls at the configured interval and reads session
    /// liveness through `liveness`.
    fn new_monitor(config: &OrchestratorConfig, liveness: LivenessService) -> Monitor {
        let mut monitor = Monitor::new(MonitorConfig {
            poll_interval: config.poll_interval,
            work_dir: config.work_dir.clone(),
            ..Default::default()
        });
        monitor.set_liveness(liveness);
        monitor
    }

    /// Reconcile any orphaned plan-amendment snapshots from a prior crash.
    /// This is cheap (no I/O when no snapshots exist) and must happen BEFORE
    /// the first poll tick reads stage acceptance arrays.
    fn reconcile_plan_amendments(config: &OrchestratorConfig) {
        if let Err(e) = crate::plan::amendment::verify_plan_versions_consistency(
            &crate::fs::resolve_source_path(&config.work_dir)
                .ok()
                .flatten()
                .unwrap_or_default(),
            &config.work_dir,
        ) {
            tracing::warn!(
                target: "loom::adjudication",
                error = %e,
                "plan-amendment consistency check failed at startup",
            );
        }
    }

    /// Load the skill index from the configured or default directory
    fn load_skill_index(config: &OrchestratorConfig) -> Option<SkillIndex> {
        if !config.enable_skill_routing {
            return None;
        }
        // Use the configured directory, else wherever the last install put the skills.
        let skills_dir = config
            .skills_dir
            .clone()
            .or_else(crate::skills::installed_skills_dir)?;

        if !skills_dir.exists() {
            return None;
        }

        match crate::skills::load_with_catalog(&skills_dir) {
            Ok(index) => {
                if index.is_empty() {
                    None
                } else {
                    Some(index)
                }
            }
            Err(e) => {
                eprintln!("Warning: Failed to load skill index: {e}");
                None
            }
        }
    }

    /// Count currently running sessions
    pub fn running_session_count(&self) -> usize {
        self.active_sessions.len()
    }

    /// Poll `.loom/work/disputes/`: start an adjudication session for every
    /// dispute that needs one, and hand to a human every stage a guard
    /// escalates instead. See
    /// [`AdjudicatorRegistry::start_pending_adjudications`] and
    /// [`AdjudicatorRegistry::disputes_awaiting_session`] for the guards.
    pub(crate) fn check_pending_disputes(&mut self) -> Result<()> {
        let pass = match self.adjudicators.start_pending_adjudications(
            &self.backend,
            &self.config.work_dir,
            &self.config.repo_root,
        ) {
            Ok(pass) => pass,
            Err(error) => {
                tracing::warn!(target: "loom::adjudication", error = %format!("{error:#}"),
                    "could not scan for pending disputes; retrying next tick");
                return Ok(());
            }
        };
        for started in pass.started {
            clear_status_line();
            eprintln!(
                "Spawned adjudication session for stage '{}' dispute {}: {}",
                started.stage_id, started.dispute_id, started.session_id
            );
        }
        for escalation in pass.escalations {
            self.escalate_dispute(escalation);
        }
        Ok(())
    }

    /// Hand a disputed stage to a human, retiring its disputing agent first.
    ///
    /// Filing a dispute does not end the filing agent's session, so the stage
    /// still names a live, idle agent. It is retired exactly as before a
    /// verdict applies (handoff written, session killed, `stage.session`
    /// released) while the stage is still `NeedsAdjudication`, and only then
    /// is `NeedsHumanReview` written, so approving the review queues the stage
    /// for a fresh session instead of the executor re-adopting the idle one.
    /// The escalation is never deferred: an agent that survives the kill, or
    /// a retirement that fails, is named in the review reason instead, and
    /// `loom stage human-review --approve` refuses while it is live.
    fn escalate_dispute(&mut self, escalation: Escalation) {
        let unretired = unretired_detail(self.retire_disputing_agents(&escalation.stage_id));
        let escalation = match unretired {
            Some(detail) => {
                clear_status_line();
                eprintln!(
                    "Escalating stage '{}' with its disputing agent not retired: {detail}",
                    escalation.stage_id
                );
                escalation.with_unretired_agents(&detail)
            }
            None => escalation,
        };
        escalation.write(&self.config.work_dir);
    }
}

/// What a stage's review reason says of a retirement that left agents behind,
/// or `None` when `retired` took every agent down. `retired` is the result of
/// `retire_stage_agents`: the ids of the survivors, or why it failed.
pub(super) fn unretired_detail(retired: Result<Vec<String>>) -> Option<String> {
    match retired {
        Ok(survivors) if survivors.is_empty() => None,
        Ok(survivors) => Some(format!(
            "session(s) {} survived the retirement kill",
            survivors.join(", ")
        )),
        Err(error) => Some(format!("its agents could not be retired: {error:#}")),
    }
}

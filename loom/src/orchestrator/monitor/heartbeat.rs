//! Heartbeat protocol for session health monitoring.
//!
//! Sessions write heartbeat files to `.loom/work/heartbeat/<stage-id>.json` to indicate
//! they are still actively working. The heartbeat includes:
//! - Timestamp of last activity
//! - Resident context, in absolute tokens
//! - Path to the agent's transcript
//! - Last tool used
//!
//! The orchestrator polls these files to detect:
//! - Crashed sessions (PID dead)
//! - Hung sessions (PID alive but no heartbeat update for threshold duration)

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use super::progress::{age_secs, is_stale_at, Clock};

pub use super::heartbeat_store::{
    cleanup_judge_heartbeat, heartbeat_path, judge_heartbeat_path, read_heartbeat,
    remove_heartbeat, stage_context_tokens, write_heartbeat,
};

/// Record progress at a verdict resume so the watchdog measures silence
/// from the resume. Preserve the existing heartbeat details for that session.
pub fn refresh_for_resume(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
    activity: &str,
) -> anyhow::Result<()> {
    use super::heartbeat_store::{heartbeat_path, read_heartbeat, write_heartbeat};

    let now = Utc::now();
    let heartbeat = match read_heartbeat(&heartbeat_path(work_dir, stage_id)) {
        Ok(mut heartbeat) if heartbeat.session_id == session_id => {
            heartbeat.timestamp = now;
            heartbeat.progress_at = Some(now);
            heartbeat.activity_kind = Some(ActivityKind::Progress);
            heartbeat
        }
        _ => Heartbeat::new(stage_id.to_string(), session_id.to_string())
            .with_activity(activity.to_string()),
    };
    write_heartbeat(work_dir, &heartbeat)?;
    Ok(())
}

/// Default timeout for considering a session hung (5 minutes)
pub use crate::models::stage::DEFAULT_HUNG_TIMEOUT_SECS;

/// Default polling interval for heartbeat checks (10 seconds)
pub const DEFAULT_HEARTBEAT_POLL_SECS: u64 = 10;

/// File-stem suffix marking a heartbeat as an adjudication session's rather
/// than a stage agent's: `<stage-id>.adjudication.json`. A judge works on a
/// stage it does not own, so it gets a file of its own on the same stage key.
pub(super) const JUDGE_STEM_SUFFIX: &str = ".adjudication";

/// Whether the latest tool observation represented useful work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    Progress,
    Observation,
}

/// Heartbeat data written by Claude Code hooks
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heartbeat {
    /// Stage ID this heartbeat is for
    pub stage_id: String,
    /// Session ID
    pub session_id: String,
    /// Timestamp of this heartbeat
    pub timestamp: DateTime<Utc>,
    /// Most recent useful progress, distinct from observation-only polling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress_at: Option<DateTime<Utc>>,
    /// Classification of the tool call represented by `timestamp`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_kind: Option<ActivityKind>,
    /// Resident context in absolute tokens, as measured from the transcript.
    /// `None` means the hook could not measure it on this tick — it is not a
    /// reading of zero, and consumers must preserve the previous value.
    #[serde(default)]
    pub context_tokens: Option<u32>,
    /// Path to the agent's transcript file, as reported by the hook.
    #[serde(default)]
    pub transcript_path: Option<String>,
    /// Last tool that was used
    #[serde(default)]
    pub last_tool: Option<String>,
    /// Optional message about current activity
    #[serde(default)]
    pub activity: Option<String>,
    /// Written by a subagent's tool call rather than the stage's main agent.
    #[serde(default)]
    pub subagent: bool,
}

impl Heartbeat {
    /// Create a new heartbeat
    pub fn new(stage_id: String, session_id: String) -> Self {
        let now = Utc::now();
        Self {
            stage_id,
            session_id,
            timestamp: now,
            progress_at: Some(now),
            activity_kind: Some(ActivityKind::Progress),
            context_tokens: None,
            transcript_path: None,
            last_tool: None,
            activity: None,
            subagent: false,
        }
    }

    /// Create heartbeat with a resident-token reading
    pub fn with_context_tokens(mut self, tokens: u32) -> Self {
        self.context_tokens = Some(tokens);
        self
    }

    /// Create heartbeat with the agent's transcript path
    pub fn with_transcript_path(mut self, path: impl Into<String>) -> Self {
        self.transcript_path = Some(path.into());
        self
    }

    /// Create heartbeat with last tool
    pub fn with_last_tool(mut self, tool: String) -> Self {
        self.last_tool = Some(tool);
        self
    }

    /// Create heartbeat with activity message
    pub fn with_activity(mut self, activity: String) -> Self {
        self.activity = Some(activity);
        self
    }

    /// Return useful progress, falling back for legacy or malformed records.
    pub fn effective_progress_at(&self) -> DateTime<Utc> {
        self.progress_at
            .filter(|progress_at| *progress_at <= self.timestamp)
            .unwrap_or(self.timestamp)
    }

    /// Check if heartbeat is stale (older than timeout)
    pub fn is_stale(&self, timeout: Duration) -> bool {
        is_stale_at(Utc::now(), self.effective_progress_at(), timeout)
    }

    /// Get the age of this heartbeat
    pub fn age(&self) -> chrono::Duration {
        Utc::now().signed_duration_since(self.effective_progress_at())
    }
}

/// Result of checking a session's health via heartbeat
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeartbeatStatus {
    /// Session is healthy - recent heartbeat received
    Healthy,
    /// Session appears hung - PID alive but no recent heartbeat
    Hung {
        /// How long since useful progress.
        stale_duration_secs: u64,
        /// How long since the latest tool observation.
        observation_age_secs: u64,
    },
    /// No heartbeat file exists (session may not have started heartbeat yet)
    NoHeartbeat,
}

/// Watches heartbeat files and tracks session health.
///
/// The watcher holds no timeout of its own: the staleness threshold is
/// per-stage (`Stage::subagent_timeout_secs`) and one watcher serves every
/// stage, so callers resolve the budget and pass it to
/// [`HeartbeatWatcher::check_session_hung`].
#[derive(Debug)]
pub struct HeartbeatWatcher {
    /// Cached heartbeats by stage ID
    heartbeats: HashMap<String, Heartbeat>,
    /// Cached adjudication-session heartbeats, keyed by the stage the judge
    /// was spawned for. Held apart from `heartbeats` because one map would let
    /// a judge's timestamp answer for the stage agent's silence, and the stage
    /// agent's for the judge's.
    judge_heartbeats: HashMap<String, Heartbeat>,
    clock: Clock,
}

/// Hook timestamps have whole-second precision, so every heartbeat field is
/// part of the update discriminator. Context can change twice in one second
/// across native compaction even when the timestamp does not.
fn heartbeat_changed(previous: Option<&Heartbeat>, current: &Heartbeat) -> bool {
    previous != Some(current)
}

fn progress_advanced(previous: Option<&Heartbeat>, current: &Heartbeat) -> bool {
    previous.is_some_and(|previous| {
        previous.session_id == current.session_id
            && current.effective_progress_at() > previous.effective_progress_at()
    })
}

impl HeartbeatWatcher {
    /// Create a new heartbeat watcher
    pub fn new() -> Self {
        Self {
            heartbeats: HashMap::new(),
            judge_heartbeats: HashMap::new(),
            clock: Clock::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_now(now: DateTime<Utc>) -> Self {
        Self {
            clock: Clock::fixed(now),
            ..Self::new()
        }
    }

    pub(crate) fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    /// Poll heartbeat files and update cache
    pub fn poll(&mut self, work_dir: &Path) -> Result<Vec<HeartbeatUpdate>> {
        let heartbeat_dir = work_dir.join("heartbeat");
        if !heartbeat_dir.exists() {
            return Ok(Vec::new());
        }
        let mut updates = Vec::new();
        for entry in std::fs::read_dir(&heartbeat_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if let Some(stage_id) = stem.strip_suffix(JUDGE_STEM_SUFFIX) {
                self.cache_judge_heartbeat(stage_id, &path);
                continue;
            }
            let stage_id = stem.to_string();
            match read_heartbeat(&path) {
                Ok(heartbeat) => {
                    let previous = self.heartbeats.get(&stage_id);
                    let is_new = previous.is_none();
                    let is_updated = heartbeat_changed(previous, &heartbeat);
                    let progress_advanced = progress_advanced(previous, &heartbeat);
                    if is_new || is_updated {
                        updates.push(HeartbeatUpdate {
                            stage_id: stage_id.clone(),
                            heartbeat: heartbeat.clone(),
                            is_new,
                            progress_advanced,
                        });
                    }
                    self.heartbeats.insert(stage_id, heartbeat);
                }
                Err(e) => {
                    eprintln!(
                        "Warning: Failed to read heartbeat {}: {}",
                        path.display(),
                        e
                    );
                }
            }
        }
        Ok(updates)
    }

    /// Cache one judge's heartbeat under the stage it is adjudicating.
    ///
    /// Deliberately produces no [`HeartbeatUpdate`]: an update is applied to
    /// the STAGE's session record, and the judge is not that session. Emitting
    /// one would write the judge's context reading and transcript path onto
    /// the stage agent's record.
    fn cache_judge_heartbeat(&mut self, stage_id: &str, path: &Path) {
        match read_heartbeat(path) {
            Ok(heartbeat) => {
                self.judge_heartbeats
                    .insert(stage_id.to_string(), heartbeat);
            }
            Err(e) => eprintln!(
                "Warning: Failed to read heartbeat {}: {}",
                path.display(),
                e
            ),
        }
    }

    /// Get the heartbeat for a stage
    pub fn get_heartbeat(&self, stage_id: &str) -> Option<&Heartbeat> {
        self.heartbeats.get(stage_id)
    }

    /// The heartbeat last written by the adjudication session working on
    /// `stage_id`, if that judge has made a tool call at all.
    pub fn judge_heartbeat(&self, stage_id: &str) -> Option<&Heartbeat> {
        self.judge_heartbeats.get(stage_id)
    }

    /// Forget a stage's judge heartbeat, when that judge is closed.
    pub fn remove_judge(&mut self, stage_id: &str) {
        self.judge_heartbeats.remove(stage_id);
    }

    /// Check if a session is hung based on heartbeat staleness.
    ///
    /// `timeout` is the stage's response budget, resolved by the caller via
    /// [`Stage::effective_subagent_timeout_secs`]. It is a parameter rather than
    /// watcher state because the threshold is per-stage while one watcher serves
    /// every stage.
    ///
    /// `session_id` is the ID of the session currently occupying the stage.
    /// Heartbeat files are keyed by stage ID, so a heartbeat written by a
    /// previous session for the same stage can linger after that session
    /// exits. If the cached heartbeat's `session_id` does not match the
    /// session we are checking, it belongs to a stale/previous session and
    /// must NOT flag the fresh session as hung — treat it as `NoHeartbeat`
    /// (the fresh session has simply not written its own heartbeat yet).
    ///
    /// [`Stage::effective_subagent_timeout_secs`]: crate::models::stage::Stage::effective_subagent_timeout_secs
    pub fn check_session_hung(
        &self,
        stage_id: &str,
        session_id: &str,
        timeout: Duration,
    ) -> HeartbeatStatus {
        match self.heartbeats.get(stage_id) {
            None => HeartbeatStatus::NoHeartbeat,
            Some(heartbeat) if heartbeat.session_id != session_id => {
                // Stale heartbeat from a previous session for this stage.
                HeartbeatStatus::NoHeartbeat
            }
            Some(heartbeat) => {
                let now = self.now();
                if is_stale_at(now, heartbeat.effective_progress_at(), timeout) {
                    HeartbeatStatus::Hung {
                        stale_duration_secs: age_secs(now, heartbeat.effective_progress_at()),
                        observation_age_secs: age_secs(now, heartbeat.timestamp),
                    }
                } else {
                    HeartbeatStatus::Healthy
                }
            }
        }
    }

    /// Remove heartbeat for a stage (when session ends)
    pub fn remove(&mut self, stage_id: &str) {
        self.heartbeats.remove(stage_id);
    }

    /// Get all cached heartbeats
    pub fn all_heartbeats(&self) -> &HashMap<String, Heartbeat> {
        &self.heartbeats
    }
}

impl Default for HeartbeatWatcher {
    fn default() -> Self {
        Self::new()
    }
}

/// Update from polling heartbeat files
#[derive(Debug, Clone)]
pub struct HeartbeatUpdate {
    /// Stage ID
    pub stage_id: String,
    /// The heartbeat data
    pub heartbeat: Heartbeat,
    /// Whether this is a new heartbeat (first seen)
    pub is_new: bool,
    /// Whether useful progress moved beyond the watcher's previous high-water.
    pub progress_advanced: bool,
}

#[cfg(test)]
mod tests;

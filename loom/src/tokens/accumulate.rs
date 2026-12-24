//! Per-agent token state: totals, 30 s buckets, and where reading the agent's
//! one file stopped, with the dedupe state needed to continue from there.

use super::agy_line;
use super::children::replayed;
use super::claude_line::{self, ClaudeObservation};
use super::codex_line::{self, CodexLine, CodexTotals};
pub(super) use super::messages::MessageTable;
use super::messages::Observation;
use super::model::{
    AgentKind, ModelUsage, TokenUsage, BUCKET_SECS, MAX_MODEL_KEYS, OTHER_MODEL, UNKNOWN_MODEL,
};
use super::run_state::RunState;
use crate::context::untrusted::inline_safe;
use crate::provider_data::SYNTHETIC_MODEL;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Message ids remembered per Claude transcript; older ids are evicted.
#[cfg(test)]
pub(super) use super::messages::MESSAGE_TABLE_CAP;

/// A stage's agents by agent key.
pub(super) type StageAgents = BTreeMap<String, AgentState>;

/// The native worker unit a Codex agent's thread belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct NativeUnit {
    pub(super) unit_id: String,
    /// The model the unit was admitted with: the fallback for usage read
    /// before the rollout names one. Empty in a checkpoint that predates it.
    #[serde(default)]
    pub(super) model: String,
    /// The reasoning effort the unit was admitted with: the fallback for an
    /// agent whose rollout names none.
    pub(super) effort: String,
}

/// One agent's accumulated usage and the state of reading its file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct AgentState {
    pub(super) kind: AgentKind,
    pub(super) agent_type: Option<String>,
    /// The agent id the subagent's sidecar named as its spawner, unchecked
    /// against the other agents.
    pub(super) parent: Option<String>,
    /// For a codex agent started by a native worker: that worker's unit.
    pub(super) unit: Option<NativeUnit>,
    /// For a native worker's child thread: when the child started. Codex rows
    /// stamped before it set the baseline and count nothing.
    pub(super) not_before: Option<DateTime<Utc>>,
    /// How many `token_count` rows `not_before` left uncounted.
    #[serde(default)]
    pub(super) replayed_rows: usize,
    pub(super) model: Option<String>,
    /// The last reasoning effort a line named.
    pub(super) effort: Option<String>,
    /// Line timestamp of the first usage read from the file.
    pub(super) first_seen: Option<i64>,
    pub(crate) total: TokenUsage,
    /// `total` split by (model, effort): at most [`MAX_MODEL_KEYS`] keys plus
    /// one `(OTHER_MODEL, None)` key that absorbs the rest.
    pub(crate) by_model: Vec<ModelUsage>,
    /// Usage per bucket index (`unix_secs / BUCKET_SECS`).
    pub(crate) buckets: BTreeMap<i64, TokenUsage>,
    pub(super) unreadable: u64,
    pub(super) file: FileCursor,
    /// When the agent ran, as loom recorded it.
    pub(super) runs: RunState,
}

/// The agent's file, how far it was read, and what dedupe needs to go on.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct FileCursor {
    pub(super) path: String,
    pub(super) inode: u64,
    /// Byte offset just past the last complete line read.
    pub(super) offset: u64,
    /// Fingerprint of the file prefix ending at `offset` (see `anchor`); 0
    /// while `offset` is 0. A different one means the file was rewritten.
    pub(super) anchor: u64,
    /// The message-id table was emptied to fit the checkpoint cap; the next
    /// advance rebuilds the agent from offset 0.
    pub(super) table_shed: bool,
    pub(super) messages: MessageTable,
    /// The last Codex `total_token_usage` read.
    pub(super) codex_total: Option<CodexTotals>,
}

impl AgentState {
    pub(crate) fn new(kind: AgentKind, path: &str) -> Self {
        Self {
            kind,
            agent_type: None,
            parent: None,
            unit: None,
            not_before: None,
            replayed_rows: 0,
            model: None,
            effort: None,
            first_seen: None,
            total: TokenUsage::default(),
            by_model: Vec::new(),
            buckets: BTreeMap::new(),
            unreadable: 0,
            file: FileCursor {
                path: path.to_owned(),
                ..FileCursor::default()
            },
            runs: RunState::default(),
        }
    }

    /// Forgets everything read from the file, to read `path` (inode `inode`)
    /// again from offset 0. What did not come from the file is kept: the
    /// ledger's agent type, the sidecar's parent, the native unit, its child's
    /// start and the recorded runs.
    pub(super) fn restart(&mut self, path: &str, inode: u64) {
        let agent_type = self.agent_type.take();
        let parent = self.parent.take();
        let unit = self.unit.take();
        let runs = std::mem::take(&mut self.runs);
        *self = Self {
            agent_type,
            parent,
            unit,
            not_before: self.not_before,
            runs,
            ..Self::new(self.kind, path)
        };
        self.file.inode = inode;
    }

    /// Adds one complete line of the agent's file.
    pub(crate) fn ingest(&mut self, line: &str) {
        match self.kind {
            AgentKind::Main | AgentKind::Subagent => self.ingest_claude(line),
            AgentKind::Codex => self.ingest_codex(line),
            AgentKind::Agy => self.ingest_agy(line),
        }
    }

    /// Counts a line skipped unread, as one that fails to parse is counted.
    pub(super) fn count_unreadable(&mut self) {
        self.unreadable = self.unreadable.saturating_add(1);
    }

    /// Drops buckets before bucket index `oldest`; their usage stays in `total`.
    pub(super) fn prune(&mut self, oldest: i64) {
        self.runs.prune(oldest);
        self.buckets.retain(|bucket, _| *bucket >= oldest);
    }

    fn ingest_claude(&mut self, line: &str) {
        match claude_line::parse_observation(line) {
            ClaudeObservation::Usage {
                message_id,
                timestamp,
                model,
                effort,
                usage,
            } => {
                if self
                    .file
                    .messages
                    .is_stale(message_id.as_deref(), timestamp)
                {
                    return;
                }
                // An API-error row names the `<synthetic>` sentinel, not a model. A
                // value that sanitizes to nothing leaves the current one, as a line
                // without it does.
                if let Some(model) = model
                    .filter(|model| model != SYNTHETIC_MODEL)
                    .and_then(|model| visible(&model))
                {
                    self.model = Some(model);
                }
                if let Some(effort) = effort.and_then(|effort| visible(&effort)) {
                    self.effort = Some(effort);
                }
                self.revise_claude(message_id, timestamp, usage);
            }
            ClaudeObservation::Unreadable => self.count_unreadable(),
            ClaudeObservation::Other => {}
        }
    }

    fn revise_claude(&mut self, id: Option<String>, timestamp: DateTime<Utc>, usage: TokenUsage) {
        let observation = Observation::new(timestamp, usage, &self.model, &self.effort);
        if let Some(id) = id {
            if let Some(previous) = self.file.messages.replace(id, observation) {
                self.retract(&previous);
            }
        }
        self.add(timestamp.timestamp(), &usage);
    }

    fn retract(&mut self, previous: &Observation) {
        super::messages::subtract(&mut self.total, &previous.usage);
        if let Some(bucket) = self.buckets.get_mut(&previous.bucket) {
            super::messages::subtract(bucket, &previous.usage);
        }
        let key = self
            .by_model
            .iter()
            .position(|entry| entry.model == previous.model && entry.effort == previous.effort)
            .or_else(|| {
                self.by_model
                    .iter()
                    .position(|entry| entry.model == OTHER_MODEL && entry.effort.is_none())
            });
        if let Some(key) = key {
            super::messages::subtract(&mut self.by_model[key].total, &previous.usage);
        }
    }

    /// Counts the increase over the last cumulative total; a total with any
    /// field below the last one is a new baseline and counts in full. A row a
    /// child's rollout replays is a baseline that counts nothing.
    fn ingest_codex(&mut self, line: &str) {
        match codex_line::parse_line(line) {
            CodexLine::TokenCount { timestamp, total } if replayed(timestamp, self.not_before) => {
                self.file.codex_total = Some(total);
                self.replayed_rows = self.replayed_rows.saturating_add(1);
            }
            CodexLine::TokenCount { timestamp, total } => {
                let delta = self
                    .file
                    .codex_total
                    .and_then(|last| total.delta_since(&last))
                    .unwrap_or(total);
                self.file.codex_total = Some(total);
                self.add(timestamp.timestamp(), &delta.to_usage());
            }
            CodexLine::TurnContext { model, effort } => {
                self.model = visible(&model);
                self.effort = effort.as_deref().and_then(visible);
            }
            CodexLine::Unreadable => self.count_unreadable(),
            CodexLine::SessionMeta { .. } | CodexLine::Other => {}
        }
    }

    /// An agy journal line: every usage event is one prompt's own usage, added
    /// as it is (no baseline, no running total to difference).
    fn ingest_agy(&mut self, line: &str) {
        match agy_line::parse_line(line) {
            agy_line::AgyLine::Usage {
                timestamp,
                model,
                effort,
                usage,
            } => {
                self.model = visible(&model);
                self.effort = visible(&effort);
                self.add(timestamp, &usage);
            }
            agy_line::AgyLine::Unreadable => self.count_unreadable(),
            agy_line::AgyLine::Other => {}
        }
    }

    /// Adds usage to the total and to the bucket of the line's own timestamp.
    fn add(&mut self, timestamp: i64, usage: &TokenUsage) {
        if *usage == TokenUsage::default() {
            return;
        }
        self.first_seen.get_or_insert(timestamp);
        self.total.add(usage);
        self.buckets
            .entry(timestamp.div_euclid(BUCKET_SECS))
            .or_default()
            .add(usage);
        self.add_model_usage(usage);
    }

    /// Books `usage` under the agent's current (model, effort), each falling
    /// back to what its native unit was admitted with; a key past
    /// [`MAX_MODEL_KEYS`] goes to the `(OTHER_MODEL, None)` entry.
    fn add_model_usage(&mut self, usage: &TokenUsage) {
        let unit = self.unit.as_ref();
        let model = self
            .model
            .clone()
            .or_else(|| unit.and_then(|unit| visible(&unit.model)));
        let model = model.as_deref().unwrap_or(UNKNOWN_MODEL);
        let effort = self
            .effort
            .clone()
            .or_else(|| unit.and_then(|unit| visible(&unit.effort)));
        let effort = effort.as_deref();
        let same = |entry: &ModelUsage| entry.model == model && entry.effort.as_deref() == effort;
        if let Some(entry) = self.by_model.iter_mut().find(|entry| same(entry)) {
            entry.total.add(usage);
            return;
        }
        let is_other = |entry: &ModelUsage| entry.model == OTHER_MODEL && entry.effort.is_none();
        let keys = self
            .by_model
            .iter()
            .filter(|entry| !is_other(entry))
            .count();
        if keys < MAX_MODEL_KEYS {
            self.by_model.push(ModelUsage {
                model: model.to_owned(),
                effort: effort.map(str::to_owned),
                total: *usage,
            });
        } else if let Some(other) = self.by_model.iter_mut().find(|entry| is_other(entry)) {
            other.total.add(usage);
        } else {
            self.by_model.push(ModelUsage {
                model: OTHER_MODEL.to_owned(),
                effort: None,
                total: *usage,
            });
        }
    }
}

/// `value` made inline-safe, or `None` when nothing is left of it: a blank model or
/// effort would show as an empty label and collide with an absent one.
pub(super) fn visible(value: &str) -> Option<String> {
    Some(inline_safe(value)).filter(|safe| !safe.is_empty())
}

#[cfg(test)]
#[path = "accumulate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "accumulate_children_tests.rs"]
mod children_tests;

#[cfg(test)]
mod contract_tests;

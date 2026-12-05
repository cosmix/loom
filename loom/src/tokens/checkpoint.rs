//! Tracker state between passes, kept in `.loom/work/tokens/checkpoint.json`:
//! every agent's totals, buckets and file cursor, the Codex rollout lookups and
//! the whole-run history of working agents.

use super::accumulate::{AgentState, MessageTable, StageAgents};
use super::discover::{Source, ThreadLookup};
use super::tracker::CHECKPOINT_FILE;
use super::working::WorkingHistory;
use crate::fs::cache_io::atomic_write;
use crate::fs::safe_read::{is_not_found, read_bounded, OverLimit};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

pub(super) const CHECKPOINT_VERSION: u32 = 6;
pub(super) const MAX_CHECKPOINT_BYTES: usize = 8 * 1024 * 1024;

/// What [`Checkpoint::save`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Saved {
    /// The checkpoint file was replaced.
    Written,
    /// Nothing was written: the compact JSON is this many bytes, over
    /// [`MAX_CHECKPOINT_BYTES`], which `load` would refuse to read back.
    OverCap(usize),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Checkpoint {
    pub(super) version: u32,
    /// Agents by stage id, then by agent key.
    pub(super) stages: BTreeMap<String, StageAgents>,
    /// Codex rollout lookups by thread id.
    pub(super) threads: BTreeMap<String, ThreadLookup>,
    /// Agents working per bucket over the whole run, which `stages` cannot give
    /// once their buckets are pruned.
    pub(super) working: WorkingHistory,
}

/// The checkpoint's `version` alone.
#[derive(Deserialize)]
struct VersionProbe {
    version: u32,
}

fn unparseable(error: serde_json::Error) -> String {
    format!("checkpoint is unparseable ({error})")
}

impl Checkpoint {
    /// No state: the next pass reads every file from the start.
    pub(super) fn empty() -> Self {
        Self {
            version: CHECKPOINT_VERSION,
            stages: BTreeMap::new(),
            threads: BTreeMap::new(),
            working: WorkingHistory::default(),
        }
    }

    /// The checkpoint in `tokens_dir`, or [`Self::empty`] when it is missing,
    /// a symlink, not a regular file, over [`MAX_CHECKPOINT_BYTES`],
    /// unparseable, of another version, or holding a working history that is not
    /// sound. `read_bounded` opens no-follow and
    /// non-blocking and checks the size before reading, so neither a link nor
    /// a FIFO is ever read through. An empty checkpoint that is not just a
    /// first run comes with the reason, for the pass's warning.
    pub(super) fn load_reporting(tokens_dir: &Path) -> (Self, Option<String>) {
        match Self::try_load(tokens_dir) {
            Ok(Some(checkpoint)) => (checkpoint, None),
            Ok(None) => (Self::empty(), None),
            Err(reason) => {
                let warning = format!("{reason}; every transcript is read from the start");
                (Self::empty(), Some(warning))
            }
        }
    }

    /// The checkpoint, `None` when there is none yet, or why it is unusable.
    pub(super) fn try_load(tokens_dir: &Path) -> Result<Option<Self>, String> {
        let file = Path::new(CHECKPOINT_FILE);
        let bytes = match read_bounded(tokens_dir, file, MAX_CHECKPOINT_BYTES) {
            Ok(bytes) => bytes,
            Err(error) if is_not_found(&error) => return Ok(None),
            Err(error) if error.is::<OverLimit>() => {
                return Err(format!("checkpoint is over {MAX_CHECKPOINT_BYTES} bytes"));
            }
            Err(error) => return Err(format!("checkpoint is unreadable ({error:#})")),
        };
        // The version first: an older checkpoint lacks fields the current one
        // requires, so parsing it whole would blame a missing field.
        let probe = serde_json::from_slice::<VersionProbe>(&bytes).map_err(unparseable)?;
        if probe.version != CHECKPOINT_VERSION {
            return Err(format!("checkpoint is version {}", probe.version));
        }
        let checkpoint = serde_json::from_slice::<Self>(&bytes).map_err(unparseable)?;
        // A history that cannot be trusted is not replaced by an empty one: the
        // next pass would rebuild only the last hour. Refusing the checkpoint
        // sends it to read every transcript from the start instead, and the
        // history is rebuilt at unit 1, so it covers at most the last
        // `MAX_HISTORY_LEN` buckets (about 7 days) of the run. Revisit when a
        // run longer than that meets a refused checkpoint.
        if !checkpoint.working.is_sound() {
            return Err("checkpoint has an unusable working history".to_owned());
        }
        Ok(Some(checkpoint))
    }

    /// [`Self::load_reporting`] without the reason.
    #[cfg(test)]
    pub(super) fn load(tokens_dir: &Path) -> Self {
        Self::load_reporting(tokens_dir).0
    }

    /// Writes the checkpoint atomically as compact JSON, unless that is over
    /// [`MAX_CHECKPOINT_BYTES`]: the next `load` would refuse such a file and
    /// rescan every transcript from the start.
    pub(super) fn save(&self, tokens_dir: &Path) -> Result<Saved> {
        let json = serde_json::to_string(self).context("serializing the token checkpoint")?;
        if json.len() > MAX_CHECKPOINT_BYTES {
            return Ok(Saved::OverCap(json.len()));
        }
        atomic_write(&tokens_dir.join(CHECKPOINT_FILE), &json)
            .context("writing the token checkpoint")?;
        Ok(Saved::Written)
    }

    /// Empties the message-id table of every agent not in `keep`, given as
    /// `(stage id, agent key)`, and marks it shed. Totals stay exact until the
    /// file next grows; the agent is then rebuilt from offset 0, because a
    /// revised line for a forgotten id would otherwise be counted twice. An
    /// agent whose table is already empty (a Codex agent has none) is left
    /// alone.
    pub(super) fn clear_tables_except(&mut self, keep: &HashSet<(&str, &str)>) {
        for (stage_id, agents) in &mut self.stages {
            for (key, agent) in agents {
                let kept = keep.contains(&(stage_id.as_str(), key.as_str()));
                if !kept && !agent.file.messages.order.is_empty() {
                    agent.file.messages = MessageTable::default();
                    agent.file.table_shed = true;
                }
            }
        }
    }

    /// The state of `source`'s agent, created empty when new.
    pub(super) fn agent(&mut self, source: &Source) -> &mut AgentState {
        self.stages
            .entry(source.stage_id.clone())
            .or_default()
            .entry(source.key.clone())
            .or_insert_with(|| AgentState::new(source.kind, &source.path))
    }

    /// Drops every stage whose id `keep` refuses.
    pub(super) fn retain_stages(&mut self, keep: impl Fn(&str) -> bool) {
        self.stages.retain(|stage_id, _| keep(stage_id));
    }

    /// Drops every agent's buckets before bucket index `oldest`.
    pub(super) fn prune(&mut self, oldest: i64) {
        for agent in self
            .stages
            .values_mut()
            .flat_map(|agents| agents.values_mut())
        {
            agent.prune(oldest);
        }
    }
}

#[cfg(test)]
#[path = "checkpoint_tests.rs"]
mod tests;

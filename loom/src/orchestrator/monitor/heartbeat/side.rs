//! Side-channel heartbeat cache entries for companion sessions.
//!
//! Adjudication judges and contract writers each work on a stage whose record
//! names another session, so each writes a heartbeat file keyed by the stage
//! id with its own stem suffix and is cached apart from `heartbeats`.

use std::path::Path;

use super::{
    heartbeat_changed, progress_advanced, read_heartbeat, Heartbeat, HeartbeatUpdate,
    HeartbeatWatcher,
};

impl HeartbeatWatcher {
    /// Cache one judge's heartbeat under the stage it is adjudicating.
    ///
    /// Deliberately produces no [`HeartbeatUpdate`]: an update is applied to
    /// the STAGE's session record, and the judge is not that session. Emitting
    /// one would write the judge's context reading and transcript path onto
    /// the stage agent's record.
    pub(super) fn cache_judge_heartbeat(&mut self, stage_id: &str, path: &Path) {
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

    /// Cache one contract writer's heartbeat under its stage id and emit an
    /// update when it is new or changed.
    ///
    /// Unlike the judge's, the writer's heartbeat must become an update:
    /// `heartbeat_event` carries the heartbeat's own `session_id`, and
    /// `record_session_heartbeat_exact` writes only to the record of that id,
    /// so the update reaches the writer's record and never the stage
    /// session's. That record is where the writer's context size (its ceiling)
    /// and its transcript path (the token accounting of `tokens/discover.rs`)
    /// come from.
    pub(super) fn cache_contract_heartbeat(
        &mut self,
        stage_id: &str,
        path: &Path,
    ) -> Option<HeartbeatUpdate> {
        let heartbeat = match read_heartbeat(path) {
            Ok(heartbeat) => heartbeat,
            Err(e) => {
                eprintln!(
                    "Warning: Failed to read heartbeat {}: {}",
                    path.display(),
                    e
                );
                return None;
            }
        };
        let previous = self.contract_heartbeats.get(stage_id);
        let is_new = previous.is_none();
        let is_updated = heartbeat_changed(previous, &heartbeat);
        let progress_advanced = progress_advanced(previous, &heartbeat);
        let update = (is_new || is_updated).then(|| HeartbeatUpdate {
            stage_id: stage_id.to_string(),
            heartbeat: heartbeat.clone(),
            is_new,
            progress_advanced,
        });
        self.contract_heartbeats
            .insert(stage_id.to_string(), heartbeat);
        update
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

    /// The heartbeat last written by the contract writer working on
    /// `stage_id`, if that writer has written a heartbeat at all.
    pub fn contract_heartbeat(&self, stage_id: &str) -> Option<&Heartbeat> {
        self.contract_heartbeats.get(stage_id)
    }

    /// Forget a stage's contract writer heartbeat, when that writer is retired.
    pub fn remove_contract(&mut self, stage_id: &str) {
        self.contract_heartbeats.remove(stage_id);
    }
}

//! Throttle marks of one stage's running workers (common.md TH3, TH6).

use std::collections::HashMap;

use super::{started, NativeRead, Pass};
use crate::models::stage::Implementer;
use crate::units::queue::{UnitQueue, Worker};
use crate::units::throttle::{ThrottleSignal, ThrottleSource};

impl Pass<'_> {
    /// The API errors each running Claude worker's transcript gained since the last tick.
    pub(super) fn claude_marks(&mut self, queue: &UnitQueue) {
        for entry in started(queue) {
            let Some(Worker::Claude { agent_id }) = &entry.worker else {
                continue;
            };
            let stage_id = &self.stage.id;
            let found =
                self.ports
                    .claude_worker(self.work_dir, stage_id, self.session_id, agent_id);
            let Some(worker) = found else {
                continue;
            };
            let key = (stage_id.clone(), agent_id.clone());
            let offset = self.state.claude_offsets.get(&key).copied().unwrap_or(0);
            let read = match self.ports.claude_rows(&worker, agent_id, offset) {
                Ok(read) => read,
                Err(error) => {
                    self.warn(
                        &format!("{}/rows/{agent_id}", entry.id),
                        &format!(
                            "cannot read the transcript of unit '{}': {error:#}",
                            entry.id
                        ),
                    );
                    continue;
                }
            };
            self.state.claude_offsets.insert(key.clone(), read.offset);
            if let Some(newest) = read.signals.iter().map(|signal| signal.at).max() {
                let mark = self.state.claude_marks.entry(key).or_insert(newest);
                *mark = newest.max(*mark);
            }
            self.report.signals.extend(read.signals);
        }
    }

    /// Each started native entry's invocation, read once: a mark and the end it
    /// explains come from one state.
    pub(super) fn read_native(&mut self, queue: &UnitQueue) -> HashMap<String, NativeRead> {
        let mut reads = HashMap::new();
        for entry in started(queue) {
            let Some(Worker::Native { invocation_id }) = &entry.worker else {
                continue;
            };
            let read = self
                .ports
                .native_unit(self.work_dir, &self.stage.id, invocation_id);
            match read {
                Ok(read) => {
                    reads.insert(entry.id.clone(), read);
                }
                Err(error) => self.warn(
                    &format!("{}/native/{invocation_id}", entry.id),
                    &format!(
                        "cannot read worker {invocation_id} of unit '{}': {error:#}",
                        entry.id
                    ),
                ),
            }
        }
        reads
    }

    /// Marks of running workers count too: a provider may retry by itself. A repeat
    /// is harmless, `apply_tick` drops a signal it has applied.
    pub(super) fn native_marks(&mut self, queue: &UnitQueue, native: &HashMap<String, NativeRead>) {
        for entry in started(queue) {
            let Some(Some((unit, _))) = native.get(&entry.id) else {
                continue;
            };
            let provider = entry.lane.provider();
            let Some((at, will_retry)) = unit.throttle else {
                continue;
            };
            let source = match provider {
                Implementer::Claude => continue,
                Implementer::Codex if will_retry => ThrottleSource::CodexError,
                Implementer::Codex => ThrottleSource::CodexTurnFailed,
                Implementer::Agy => ThrottleSource::AgyPromptError,
            };
            self.report.signals.push(ThrottleSignal {
                provider,
                at,
                source,
            });
        }
    }
}

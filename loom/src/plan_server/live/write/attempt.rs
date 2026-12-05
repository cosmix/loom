use super::*;
use std::io;

pub(super) const WRITE_FAILED: &str = "The file could not be written.";

/// Every subscriber sees the reason, so it names no path: the error chain can
/// carry the project root (`safe_fs`). The full chain goes to the server log.
fn write_reason(error: &anyhow::Error) -> String {
    if too_large(error) {
        return "The document is over the 1 MiB edit limit.".into();
    }
    let kind = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<io::Error>())
        .map(io::Error::kind)
        .filter(|kind| *kind != io::ErrorKind::Other);
    match kind {
        Some(kind) => io::Error::from(kind).to_string(),
        None => WRITE_FAILED.into(),
    }
}

fn merge_reason(error: &anyhow::Error) -> String {
    if too_large(error) {
        "The change on disk and the unsaved edits together exceed the 1 MiB edit limit.".into()
    } else {
        "The change on disk could not be merged with the unsaved edits.".into()
    }
}

fn too_large(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| cause.to_string() == "too_large")
}

enum Attempt {
    Clean(WriteOutcome),
    Written(String, LiveEvent),
    NeedsMerge,
}

impl Work {
    pub(super) fn status(
        docs: &LiveDocs,
        statuses: &mut HashMap<PathBuf, WriteStatus>,
        path: &Path,
        status: WriteStatus,
        reason: Option<String>,
    ) {
        if statuses.get(path).unwrap_or(&WriteStatus::Saved) == &status {
            return;
        }
        if status == WriteStatus::Saved {
            statuses.remove(path);
        } else {
            statuses.insert(path.into(), status.clone());
        }
        let conns: Vec<_> = docs
            .subscribers(path)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        docs.send_writing(
            &conns,
            WritingMessage::Status {
                path: path.to_string_lossy().into_owned(),
                status,
                reason,
            },
        );
    }

    pub(super) fn write(&self, path: &Path, reason: WriteReason) -> WriteOutcome {
        let Some(docs) = self.docs.upgrade() else {
            return WriteOutcome::NotOpen;
        };
        let mut at = (self.clock)();
        let mut merges = 0;
        let outcome = loop {
            let attempt = docs.with_disk_lock(path, || {
                at = (self.clock)();
                self.try_write(&docs, path, reason)
            });
            match attempt {
                Ok(Attempt::NeedsMerge) if merges < 3 => {
                    if let Err(error) = (self.merge)(path) {
                        break self.failed(path, &format!("{error:#}"), merge_reason(&error));
                    }
                    merges += 1;
                }
                Ok(Attempt::NeedsMerge) => {
                    let reason = "document keeps changing on disk";
                    break self.failed(path, reason, reason.into());
                }
                Ok(Attempt::Clean(outcome)) => break outcome,
                Ok(Attempt::Written(hash, event)) => {
                    let outcome = WriteOutcome::Written { hash };
                    self.complete(&docs, path, &outcome, at);
                    docs.disk_events().emit(event);
                    return outcome;
                }
                Err(error) => break self.failed(path, &format!("{error:#}"), write_reason(&error)),
            }
        };
        self.complete(&docs, path, &outcome, at);
        outcome
    }

    fn try_write(&self, docs: &LiveDocs, path: &Path, reason: WriteReason) -> Result<Attempt> {
        let Some(take) = docs.take_for_write(path) else {
            return Ok(Attempt::Clean(if docs.write_state(path).is_some() {
                WriteOutcome::Unchanged
            } else {
                WriteOutcome::NotOpen
            }));
        };
        Self::status(
            docs,
            &mut lock(&self.statuses),
            path,
            WriteStatus::Saving,
            None,
        );
        #[cfg(test)]
        let result = WriteFault::check(path)
            .map_err(anyhow::Error::from)
            .and_then(|_| docs.replace_taken(path, &take));
        #[cfg(not(test))]
        let result = docs.replace_taken(path, &take);
        docs.finish_write(path, &take, result.as_ref().ok().cloned().flatten());
        let Some(hash) = result? else {
            return Ok(Attempt::NeedsMerge);
        };
        let event = LiveEvent::Written {
            path: path.into(),
            text: take.text,
            spans: take.spans,
            reason,
        };
        Ok(Attempt::Written(hash, event))
    }

    /// `detail` is the full error for the operator; `reason` is what clients see.
    pub(super) fn failed(&self, path: &Path, detail: &str, reason: String) -> WriteOutcome {
        tracing::warn!(path = %path.display(), "live write failed: {detail}");
        oplog::emit(&OpEvent::Warning {
            message: format!("live write failed: {}: {detail}", path.display()),
        });
        WriteOutcome::Failed { reason }
    }

    pub(super) fn complete(
        &self,
        docs: &LiveDocs,
        path: &Path,
        outcome: &WriteOutcome,
        at: Instant,
    ) {
        let mut statuses = lock(&self.statuses);
        self.scheduler.written(path, outcome, at);
        if docs.write_state(path) == Some(true) {
            if !self.scheduler.pending(path) {
                self.scheduler.edited(path);
            }
            if let WriteOutcome::Failed { reason } = outcome {
                Self::status(
                    docs,
                    &mut statuses,
                    path,
                    WriteStatus::CantWrite,
                    Some(reason.clone()),
                );
            }
        } else {
            self.scheduler.forget(path);
            Self::status(docs, &mut statuses, path, WriteStatus::Saved, None);
        }
    }
}

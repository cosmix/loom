use super::*;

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
                        break self.failed(path, format!("{error:#}"));
                    }
                    merges += 1;
                }
                Ok(Attempt::NeedsMerge) => {
                    break self.failed(path, "document keeps changing on disk".into())
                }
                Ok(Attempt::Clean(outcome)) => break outcome,
                Ok(Attempt::Written(hash, event)) => {
                    let outcome = WriteOutcome::Written { hash };
                    self.complete(&docs, path, &outcome, at);
                    docs.disk_events().emit(event);
                    return outcome;
                }
                Err(error) => break self.failed(path, format!("{error:#}")),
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

    pub(super) fn failed(&self, path: &Path, reason: String) -> WriteOutcome {
        oplog::emit(&OpEvent::Warning {
            message: format!("live write failed: {}: {reason}", path.display()),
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

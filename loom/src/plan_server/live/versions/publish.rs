mod summary;

use super::git::VersionMeta;
use super::*;
use crate::plan_server::live::text::diff::{hunks, Hunk};

pub(super) use summary::{burst_group, credits, kind_author, line_counts};

pub(super) enum Runs {
    Live(Vec<AuthorSpan>),
    Closed(Vec<AuthorSpan>),
    Disk,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Publication {
    Make,
    Event(std::time::SystemTime),
    Write(std::time::SystemTime),
    TurnEnd(std::time::SystemTime),
    Pin,
}

struct PreparedVersion {
    meta: VersionMeta,
    runs: Vec<AuthorSpan>,
    old: String,
    changes: Vec<Hunk>,
}

impl Versions {
    fn unchanged(
        &self,
        last: Option<&store::Last>,
        hash: &str,
        kind: &VersionKind,
        mode: Publication,
    ) -> Result<bool> {
        let Some(last) = last.filter(|last| last.hash == hash) else {
            return Ok(false);
        };
        if matches!(mode, Publication::Pin) {
            return Ok(false);
        }
        if matches!(mode, Publication::Write(_)) {
            return Ok(!(summary::closes_burst(kind)
                && summary::within_burst(
                    last.made_at,
                    mode.made_at(Some(last))?,
                    self.version_pause,
                )
                && matches!(
                    last.kind(&self.records)?,
                    VersionKind::Edit {
                        cause: EditCause::Interval
                    }
                )));
        }
        let endpoint = matches!(
            kind,
            VersionKind::ClaudeTurn { .. }
                | VersionKind::Edit {
                    cause: EditCause::Removed | EditCause::BeforeMerge
                }
        );
        if (matches!(mode, Publication::Event(_) | Publication::TurnEnd(_)) && endpoint)
            || matches!(kind, VersionKind::Restore { .. })
        {
            return Ok(kind == &last.kind(&self.records)?);
        }
        Ok(true)
    }

    fn reused_version(
        &self,
        path: &Path,
        text: &str,
        last: Option<&store::Last>,
        hash: &str,
        kind: &VersionKind,
        mode: Publication,
    ) -> Result<Option<VersionId>> {
        if matches!(mode, Publication::Event(_))
            && matches!(
                kind,
                VersionKind::Edit {
                    cause: EditCause::TurnStart { .. }
                }
            )
        {
            if let Some(id) = self.latest(path)? {
                if self.text_at(path, &id)? == text {
                    return Ok(Some(id));
                }
            }
            return Ok(None);
        }
        Ok(if self.unchanged(last, hash, kind, mode)? {
            last.map(|row| row.id.clone())
        } else {
            None
        })
    }

    fn attribution(
        &self,
        supplied: Runs,
        last: Option<&store::Last>,
        old: &str,
        text: &str,
        changes: &[Hunk],
        author: &Author,
    ) -> Result<Vec<AuthorSpan>> {
        let captured = match supplied {
            Runs::Live(runs) => {
                spans::validate(text, &runs)?;
                return Ok(runs);
            }
            Runs::Closed(runs) => runs,
            Runs::Disk => vec![AuthorSpan {
                len: text.len(),
                author: author.clone(),
            }],
        };
        let Some(last) = last else {
            spans::validate(text, &captured)?;
            return Ok(captured);
        };
        let previous = store::spans_for(&self.records, &last.id)?;
        spans::carry(old, &previous, text, &captured, changes, author)
    }

    pub(super) fn publish(
        &self,
        scope: &Scope,
        path: &Path,
        kind: VersionKind,
        text: &str,
        supplied: Runs,
        mode: Publication,
    ) -> Result<Option<VersionId>> {
        ensure!(text.len() <= MAX_EDIT_BYTES, "document exceeds edit limit");
        let hash = disk_io::revision(text);
        let last = store::last(&self.records, path)?;
        let endpoint = self.turn_endpoint(path, &kind, mode)?;
        if let Some(id) = self.reused_version(path, text, last.as_ref(), &hash, &kind, mode)? {
            if let Some((turn, start)) = endpoint {
                let feature = match scope {
                    Scope::Feature(name) => name.as_str(),
                    Scope::Plan(_) => "",
                };
                store::record_turn_path(
                    &self.records,
                    feature,
                    &turn,
                    path,
                    start.as_ref().unwrap_or(&id),
                    start.as_ref().map(|_| &id),
                )?;
                return Ok(Some(id));
            }
            return Ok(None);
        }
        let prepared = self.prepare_version(path, kind, text, supplied, mode, last.as_ref())?;
        self.commit_prepared(scope, text, prepared, last.as_ref(), &hash, endpoint)
            .map(Some)
    }

    fn prepare_version(
        &self,
        path: &Path,
        kind: VersionKind,
        text: &str,
        supplied: Runs,
        mode: Publication,
        last: Option<&store::Last>,
    ) -> Result<PreparedVersion> {
        let old = match last {
            Some(last) => self.text_at(path, &last.id)?,
            None => String::new(),
        };
        let changes = hunks(&old, text);
        let mut author = kind_author(&kind);
        let runs = self.attribution(supplied, last, &old, text, &changes, &author)?;
        if matches!(kind, VersionKind::Edit { .. }) {
            if let Some(h) = changes.iter().rfind(|h| !h.new.is_empty()) {
                author = spans::last_writer(&runs, h.new.clone());
            }
        }
        let made_at = mode.made_at(last)?;
        let meta = VersionMeta {
            path: path.into(),
            kind,
            author,
            made_at,
        };
        Ok(PreparedVersion {
            meta,
            runs,
            old,
            changes,
        })
    }

    fn group_for(
        &self,
        last: Option<&store::Last>,
        id: &VersionId,
        meta: &VersionMeta,
    ) -> Result<VersionId> {
        let Some(last) = last else {
            return Ok(id.clone());
        };
        let kind = last.kind(&self.records)?;
        Ok(burst_group(
            Some((&last.group, last.made_at, &kind)),
            id,
            &meta.kind,
            meta.made_at,
            self.version_pause,
        ))
    }

    fn commit_prepared(
        &self,
        scope: &Scope,
        text: &str,
        prepared: PreparedVersion,
        last: Option<&store::Last>,
        hash: &str,
        endpoint: Option<(String, Option<VersionId>)>,
    ) -> Result<VersionId> {
        let PreparedVersion {
            meta,
            runs,
            old,
            changes,
        } = prepared;
        let id = git::commit_version(&self.root, scope, &meta, text)?;
        #[cfg(test)]
        ensure!(
            !VersionFault::stopped(&meta.path),
            "interrupted after version ref update"
        );
        let (added, removed) = line_counts(&old, text, &changes);
        let row = VersionRow {
            group: self.group_for(last, &id, &meta)?,
            people: credits(&meta.kind, &runs),
            kind: meta.kind,
            id: id.clone(),
            path: meta.path,
            made_at: meta.made_at,
            added,
            removed,
            commit: None,
        };
        if let Some((turn, start)) = &endpoint {
            let ids = (
                turn.as_str(),
                start.as_ref().unwrap_or(&id),
                start.as_ref().map(|_| &id),
            );
            store::insert_with_recovery(&self.records, scope, &row, &runs, hash, Some(ids), true)?;
        } else {
            store::insert(&self.records, scope, &row, &runs, hash)?;
        }
        Ok(id)
    }
}

impl Publication {
    fn made_at(self, last: Option<&store::Last>) -> Result<u64> {
        let moment = match self {
            Publication::Write(at) | Publication::Event(at) | Publication::TurnEnd(at) => at,
            _ => std::time::SystemTime::now(),
        };
        let now = moment.duration_since(std::time::UNIX_EPOCH)?;
        Ok(u64::try_from(now.as_millis())?.max(last.map_or(0, |row| row.made_at)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_hunks_on_one_line_count_once() {
        for (old, new, counts) in [
            ("a one b two\n", "a red b blue\n", (1, 1)),
            ("a\nb\n", "a\nextra\nb\n", (1, 0)),
            ("a\nb\n", "ab\n", (1, 2)),
            ("one", "one\n", (1, 1)),
            ("abc\n", "", (0, 1)),
        ] {
            assert_eq!(line_counts(old, new, &hunks(old, new)), counts);
        }
    }

    #[test]
    fn pause_and_elapsed_time_each_close_a_burst() {
        let id = VersionId("next".into());
        let group = VersionId("first".into());
        let checkpoint = VersionKind::Edit {
            cause: EditCause::Interval,
        };
        let pause = VersionKind::Edit {
            cause: EditCause::Pause,
        };
        let group_at = |previous, time| {
            burst_group(
                Some((&group, 20, previous)),
                &id,
                &checkpoint,
                time,
                Duration::from_millis(10),
            )
        };
        assert_eq!(group_at(&checkpoint, 30), group);
        assert_eq!(group_at(&checkpoint, 31), id);
        assert_eq!(group_at(&pause, 21), id);
    }
}

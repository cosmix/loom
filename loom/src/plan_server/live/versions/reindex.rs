use super::git::{VersionMeta, REF_ROOT};
use super::*;
use crate::git::runner::run_git_checked_bytes;
use std::collections::HashMap;

impl Versions {
    pub fn reindex_refs(&self) -> Result<()> {
        let _guard = self.lock_publication();
        let refs = run_git_checked_bytes(
            &["for-each-ref", "--format=%(refname)", REF_ROOT],
            &self.root,
        )?;
        for name in refs.split(|&b| b == b'\n').filter(|name| !name.is_empty()) {
            if let Err(error) = self.reindex_ref(name) {
                tracing::warn!(reference = %String::from_utf8_lossy(name), "live version reindex failed: {error:#}");
            }
        }
        Ok(())
    }

    fn reindex_ref(&self, name: &[u8]) -> Result<()> {
        if let Some(scope) = git::scope_from_ref(std::str::from_utf8(name)?)? {
            self.reindex_scope(&scope)?;
        }
        Ok(())
    }

    /// Publication moves the ref before it inserts the row, so only commits at the tip of
    /// a chain can lack rows: the walk stops at the first indexed commit.
    fn reindex_scope(&self, scope: &Scope) -> Result<()> {
        let mut commits = Vec::new();
        git::walk_versions_until(
            &self.root,
            scope,
            |id| Ok(store::by_id(&self.records, id)?.is_some()),
            |id, meta| {
                commits.push((id.clone(), meta));
                Ok(())
            },
        )?;
        if commits.is_empty() {
            return Ok(());
        }
        let mut reader = git::RecoveryReader::start(&self.root)?;
        let last = last_per_path(&commits);
        // Per path, the row live publication would diff against, `store::last`'s greatest
        // `made_at`, with its text: carried forward so no blob is read twice, and seeded
        // from the store as a resumed run starts.
        let mut previous: HashMap<PathBuf, (VersionRow, String)> = HashMap::new();
        for ((id, meta), last) in commits.into_iter().zip(last).rev() {
            let path = meta.path.clone();
            let before = match previous.remove(&path) {
                Some(entry) => Some(entry),
                None => self.indexed_before(&path)?,
            };
            let removed = matches!(
                meta.kind,
                VersionKind::Edit {
                    cause: EditCause::Removed
                }
            );
            let text = reader.text(&id, &meta.path, removed)?;
            let recovered = Recovered { id, meta, last };
            let row = self.recover_row(scope, recovered, &text, before.as_ref())?;
            let newest = match before {
                Some(before) if before.0.made_at > row.made_at => before,
                _ => (row, text),
            };
            previous.insert(path, newest);
        }
        Ok(())
    }

    fn indexed_before(&self, path: &Path) -> Result<Option<(VersionRow, String)>> {
        let Some(row) = store::by_path(&self.records, path, 0, 1)?.pop() else {
            return Ok(None);
        };
        let text = self.text_at(&row.path, &row.id)?;
        Ok(Some((row, text)))
    }

    fn recover_row(
        &self,
        scope: &Scope,
        Recovered { id, meta, last }: Recovered,
        text: &str,
        previous: Option<&(VersionRow, String)>,
    ) -> Result<VersionRow> {
        let old = previous.map_or("", |(_, old)| old.as_str());
        let previous = previous.map(|(row, _)| row);
        let runs = [AuthorSpan {
            len: text.len(),
            author: meta.author,
        }];
        let (added, removed) = publish::line_counts(old, text);
        let group = publish::burst_group(
            previous.map(|r| (&r.group, r.made_at, &r.kind)),
            &id,
            &meta.kind,
            meta.made_at,
            self.version_pause,
        );
        let row = VersionRow {
            group,
            people: publish::credits(&meta.kind, &runs),
            kind: meta.kind,
            id,
            path: meta.path,
            made_at: meta.made_at,
            added,
            removed,
            commit: None,
        };
        let hash = last.then(|| disk_io::revision(text));
        self.insert_recovered(scope, &row, &runs, hash.as_deref(), previous)?;
        Ok(row)
    }

    fn insert_recovered(
        &self,
        scope: &Scope,
        row: &VersionRow,
        runs: &[AuthorSpan],
        hash: Option<&str>,
        previous: Option<&VersionRow>,
    ) -> Result<()> {
        let start;
        let endpoint = match &row.kind {
            VersionKind::Edit {
                cause: EditCause::TurnStart { turn },
            } => Some((turn.as_str(), &row.id, None)),
            VersionKind::ClaudeTurn { turn, .. } => {
                start = self.recovered_start(turn, row, previous)?;
                start.as_ref().map(|s| (turn.as_str(), s, Some(&row.id)))
            }
            _ => None,
        };
        store::insert_with_recovery(
            &self.records,
            scope,
            row,
            runs,
            hash.unwrap_or_default(),
            endpoint,
            hash.is_some(),
        )
    }

    fn recovered_start(
        &self,
        turn: &str,
        row: &VersionRow,
        previous: Option<&VersionRow>,
    ) -> Result<Option<VersionId>> {
        let path = &row.path;
        if let Some((start, _)) = store::turn_ids(&self.records, turn, path)? {
            return Ok(Some(start));
        }
        let started_at = store::started_at(&self.records, turn)?;
        if let Some(time) = started_at {
            if let Some(id) = self.version_before(path, time)? {
                return Ok(Some(id));
            }
        }
        if let Some(id) = store::merge_baseline(&self.records, path, started_at, row.made_at)? {
            return Ok(Some(id));
        }
        Ok(previous.map(|r| r.id.clone()))
    }
}

/// Per path, the commit `live_last_versions` would end at if every row moved it in turn:
/// the greatest `made_at`, a tie going to the newer commit. Only that row moves it and
/// needs a text hash; a kill before it leaves it unindexed, so the next start redoes it.
fn last_per_path(newest_first: &[(VersionId, VersionMeta)]) -> Vec<bool> {
    let mut best: HashMap<&Path, (usize, u64)> = HashMap::new();
    for (at, (_, meta)) in newest_first.iter().enumerate().rev() {
        let entry = best.entry(&meta.path).or_insert((at, meta.made_at));
        if meta.made_at >= entry.1 {
            *entry = (at, meta.made_at);
        }
    }
    let mut last = vec![false; newest_first.len()];
    for (at, _) in best.into_values() {
        last[at] = true;
    }
    last
}

/// One unindexed commit; `last` marks the one [`last_per_path`] chose for its path.
struct Recovered {
    id: VersionId,
    meta: VersionMeta,
    last: bool,
}

#[cfg(test)]
mod tests;

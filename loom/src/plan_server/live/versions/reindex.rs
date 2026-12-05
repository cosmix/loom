use super::git::{VersionMeta, REF_ROOT};
use super::*;
use crate::git::runner::run_git_checked_bytes;
use crate::plan_server::live::text::diff::hunks;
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
        let mut previous: HashMap<PathBuf, VersionRow> = HashMap::new();
        for (id, meta) in commits.into_iter().rev() {
            let path = meta.path.clone();
            let before = match previous.remove(&path) {
                Some(row) => Some(row),
                None => store::by_path(&self.records, &path, 0, 1)?.pop(),
            };
            let row = self.recover_row(scope, id, meta, before.as_ref())?;
            previous.insert(path, row);
        }
        Ok(())
    }

    fn recover_row(
        &self,
        scope: &Scope,
        id: VersionId,
        meta: VersionMeta,
        previous: Option<&VersionRow>,
    ) -> Result<VersionRow> {
        let text = self.recovery_text(&id, &meta)?;
        let old = match previous {
            Some(row) => self.text_at(&row.path, &row.id)?,
            None => String::new(),
        };
        let runs = [AuthorSpan {
            len: text.len(),
            author: meta.author,
        }];
        let (added, removed) = publish::line_counts(&old, &text, &hunks(&old, &text));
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
        self.insert_recovered(scope, &row, &runs, &text, previous)?;
        Ok(row)
    }

    fn recovery_text(&self, id: &VersionId, meta: &VersionMeta) -> Result<String> {
        if matches!(
            meta.kind,
            VersionKind::Edit {
                cause: EditCause::Removed
            }
        ) {
            git::removed_text(&self.root, id, &meta.path)
        } else {
            git::blob_text(&self.root, id, &meta.path)
        }
    }

    fn insert_recovered(
        &self,
        scope: &Scope,
        row: &VersionRow,
        runs: &[AuthorSpan],
        text: &str,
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
            &disk_io::revision(text),
            endpoint,
            true,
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

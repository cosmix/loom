use super::branch_stats::{self as branch, Window, SCAN_LIMIT};
use super::*;
use std::cmp::Reverse;
use std::collections::HashSet;

// Maximum version blobs read to locate the start of an uncommitted settle run.
pub(super) const SETTLED_SCAN_LIMIT: usize = 50;

// Stored versions precede branch commits at equal timestamps. SQLite rowid
// breaks ties between checkpoints, and git traversal breaks ties between commits.
pub(super) struct Cursor {
    pub time: u64,
    pub record_order: i64,
    pub branch: Option<VersionId>,
}

impl Cursor {
    fn newest() -> Self {
        Self {
            time: u64::MAX,
            record_order: i64::MAX,
            branch: None,
        }
    }

    pub(super) fn sql_time(&self) -> i64 {
        i64::try_from(self.time).unwrap_or(i64::MAX)
    }
}

pub(super) fn matches_page(row: &VersionRow, page: &Page) -> bool {
    let kind = match &row.kind {
        _ if row.commit.is_some() => KindFilter::Commit,
        VersionKind::ClaudeTurn { .. } => KindFilter::ClaudeTurn,
        VersionKind::Edit { .. } => KindFilter::Edit,
        VersionKind::Restore { .. } => KindFilter::Restore,
        VersionKind::Settle { .. } => KindFilter::Settle,
        VersionKind::RepositoryChange => KindFilter::RepositoryChange,
    };
    page.kind.is_none_or(|k| k == kind)
        && page.person.as_ref().is_none_or(|person| {
            row.people
                .iter()
                .any(|c| matches!(&c.author, Author::Person(p) if p == person))
        })
}

impl Versions {
    fn cursor(&self, id: Option<&VersionId>, grouped: bool) -> Result<Cursor> {
        let Some(id) = id else {
            return Ok(Cursor::newest());
        };
        if let Some(stored) = self.stored_cursor(id, grouped)? {
            return Ok(stored);
        }
        Ok(Cursor {
            time: branch::commit_time(&self.root, id)?,
            record_order: 0,
            branch: Some(id.clone()),
        })
    }

    pub(super) fn version_before(&self, path: &Path, time: u64) -> Result<Option<VersionId>> {
        if time == 0 {
            return Ok(None);
        }
        let high = Cursor {
            time: time - 1,
            record_order: i64::MAX,
            branch: None,
        };
        let saved = self.stored_before_time(path, time)?;
        let mut rows = self.branch_page(&self.doc_paths(path)?, &high, 1)?;
        rows.extend(saved);
        Ok(rows
            .into_iter()
            .max_by_key(|r| (r.made_at, r.commit.is_none()))
            .map(|r| r.id))
    }

    pub(super) fn oldest_in_latest_run(
        &self,
        path: &Path,
        mut matches: impl FnMut(&VersionRow) -> Result<bool>,
    ) -> Result<Option<VersionId>> {
        // Fetch one extra row to distinguish the end of history from the blob limit.
        let limit = SETTLED_SCAN_LIMIT + 1;
        let mut rows = store::by_path(&self.records, path, 0, limit)?;
        rows.extend(self.branch_page(&self.doc_paths(path)?, &Cursor::newest(), limit)?);
        rows.sort_by_key(|r| Reverse(r.made_at));
        let mut oldest = None;
        for (index, row) in rows.into_iter().enumerate() {
            if index == SETTLED_SCAN_LIMIT {
                return Ok(None);
            }
            if matches(&row)? {
                oldest = Some(row.id);
            } else if oldest.is_some() {
                break;
            }
        }
        Ok(oldest)
    }

    fn branch_page(
        &self,
        paths: &[String],
        cursor: &Cursor,
        limit: usize,
    ) -> Result<Vec<VersionRow>> {
        let window = match &cursor.branch {
            Some(id) => branch::after_commit(&self.root, paths, id, cursor.time, limit)?,
            None => Window {
                start: None,
                since: 0,
                until: cursor.time,
                skip: 0,
                limit,
            },
        };
        branch::read(&self.root, paths, window)
    }

    pub fn timeline(&self, path: &Path, page: Page) -> Result<Vec<VersionRow>> {
        Ok(self.document_page(path, &page, PAGE_GROUPS)?.0)
    }

    pub(super) fn document_page(
        &self,
        path: &Path,
        page: &Page,
        limit: usize,
    ) -> Result<(Vec<VersionRow>, bool)> {
        let cursor = self.cursor(page.before.as_ref(), true)?;
        let mut heads = if page.kind == Some(KindFilter::Commit) {
            vec![]
        } else {
            self.doc_heads(path, &cursor, page, limit + 1)?
        };
        if page.person.is_none() && page.kind.is_none_or(|k| k == KindFilter::Commit) {
            heads.extend(self.branch_page(&self.doc_paths(path)?, &cursor, limit + 1)?);
        }
        self.expand_page(heads, limit)
    }

    pub fn feature_history(
        &self,
        feature: &str,
        before: Option<VersionId>,
    ) -> Result<Vec<VersionRow>> {
        Ok(self.feature_page(feature, before.as_ref(), |_| true)?.0)
    }

    pub(super) fn feature_page(
        &self,
        feature: &str,
        before: Option<&VersionId>,
        visible: impl Fn(&Path) -> bool,
    ) -> Result<(Vec<VersionRow>, bool)> {
        let cursor = self.cursor(before, true)?;
        let mut heads = self.visible_heads(feature, &cursor, &visible)?;
        heads.extend(self.branch_page(
            &self.feature_specs(feature, &visible)?,
            &cursor,
            PAGE_GROUPS + 1,
        )?);
        heads.retain(|r| visible(&r.path));
        self.expand_page(heads, PAGE_GROUPS)
    }

    fn visible_heads(
        &self,
        feature: &str,
        cursor: &Cursor,
        visible: &impl Fn(&Path) -> bool,
    ) -> Result<Vec<VersionRow>> {
        let limit = PAGE_GROUPS + 1;
        let mut rows = store::by_feature(&self.records, feature, cursor, limit)?;
        let mut shown = vec![];
        loop {
            let last = rows
                .last()
                .filter(|_| rows.len() == limit)
                .map(|r| r.id.clone());
            shown.extend(rows.into_iter().filter(|r| visible(&r.path)));
            let Some(id) = last.filter(|_| shown.len() < limit) else {
                break;
            };
            let cursor = self.cursor(Some(&id), false)?;
            rows = store::by_feature(&self.records, feature, &cursor, limit)?;
        }
        Ok(shown)
    }

    fn expand_page(
        &self,
        mut heads: Vec<VersionRow>,
        limit: usize,
    ) -> Result<(Vec<VersionRow>, bool)> {
        heads.sort_by_key(|r| Reverse(r.made_at));
        let mut selected = HashSet::new();
        let mut rows = Vec::new();
        let mut more = false;
        for row in heads {
            if !selected.contains(&row.group) && selected.len() == limit {
                more = true;
                continue;
            }
            selected.insert(row.group.clone());
            if row.commit.is_some() {
                rows.push(row);
            } else {
                rows.extend(store::by_group(&self.records, &row.path, &row.group)?);
            }
        }
        rows.sort_by_key(|r| Reverse(r.made_at));
        Ok((rows, more))
    }

    pub(super) fn between(
        &self,
        path: &Path,
        from: &VersionId,
        to: Option<&VersionId>,
    ) -> Result<Vec<VersionRow>> {
        if to == Some(from) {
            return Ok(vec![]);
        }
        let mut low = self.cursor(Some(from), false)?;
        let mut high = self.cursor(to, false)?;
        if (low.time, low.record_order) > (high.time, high.record_order) {
            std::mem::swap(&mut low, &mut high);
        }
        let commits = self.interval_commits(path, &low, &high)?;
        let mut rows = self.stored_interval(path, &low, &high)?;
        rows.extend(commits);
        rows.sort_by_key(|r| Reverse(r.made_at));
        Ok(rows)
    }

    pub fn group(&self, path: &Path, group: &VersionId) -> Result<Vec<VersionRow>> {
        let rows = store::by_group(&self.records, path, group)?;
        if !rows.is_empty() || !git::owns_branch_commit(&self.root, path, group)? {
            return Ok(rows);
        }
        let rows = branch::read(
            &self.root,
            &self.doc_paths(path)?,
            Window {
                start: Some(group),
                skip: 0,
                since: 0,
                until: u64::MAX,
                limit: 1,
            },
        )?;
        Ok(rows.into_iter().filter(|r| r.id == *group).collect())
    }

    pub(super) fn feature_owns(
        &self,
        feature: &str,
        id: &VersionId,
        visible: impl Fn(&Path) -> bool,
    ) -> Result<bool> {
        if let Some(path) = self.stored_feature_path(feature, id)? {
            return Ok(visible(&path));
        }
        if !id.on_checked_out_branch(&self.root)? {
            return Ok(false);
        }
        let specs = self.feature_specs(feature, &visible)?;
        let mut args = vec![
            "diff-tree",
            "-m",
            "--root",
            "--no-renames",
            "--no-commit-id",
            "-r",
            "--name-only",
            "-z",
            &id.0,
            "--",
        ];
        args.extend(specs.iter().map(String::as_str));
        let bytes = crate::git::runner::run_git_checked_bytes(&args, &self.root)?;
        let docs_root = self.docs_root()?;
        Ok(bytes
            .split(|&b| b == 0)
            .filter_map(|b| std::str::from_utf8(b).ok())
            .filter_map(|s| Path::new(s).strip_prefix(docs_root.path()).ok())
            .any(|p| {
                p.extension().is_some_and(|s| s == "md")
                    && p.to_str()
                        .is_some_and(|s| check_relpath_syntax(s, &docs_root).is_ok())
                    && visible(p)
            }))
    }
}

impl Versions {
    fn interval_commits(
        &self,
        path: &Path,
        low: &Cursor,
        high: &Cursor,
    ) -> Result<Vec<VersionRow>> {
        let paths = branch::doc_paths(path, &self.docs_root()?)?;
        let mut window = match &high.branch {
            Some(id) => {
                let mut window =
                    branch::after_commit(&self.root, &paths, id, high.time, SCAN_LIMIT)?;
                window.skip -= 1; // The newer endpoint contributes.
                window
            }
            None => Window {
                start: None,
                until: high.time,
                since: 0,
                skip: 0,
                limit: SCAN_LIMIT,
            },
        };
        // A stored checkpoint precedes every branch commit in its millisecond.
        // Excluding it as the older endpoint excludes that entire git second.
        let second = low.time / 1000;
        window.since = (second + 1) * 1000;
        let mut commits = if window.since <= high.time {
            branch::read(&self.root, &paths, window)?
        } else {
            vec![]
        };
        let Some(id) = &low.branch else {
            return Ok(commits);
        };
        let remaining = SCAN_LIMIT - commits.len().min(SCAN_LIMIT);
        if remaining > 0 {
            commits.extend(self.interval_peers(&paths, id, low.time, high, remaining)?);
        }
        Ok(commits)
    }

    fn interval_peers(
        &self,
        paths: &[String],
        low: &VersionId,
        time: u64,
        high: &Cursor,
        limit: usize,
    ) -> Result<Vec<VersionRow>> {
        let low_pos = branch::after_commit(&self.root, paths, low, time, limit)?;
        let upper = high.branch.as_ref().filter(|_| high.time == time);
        let high_pos = upper
            .map(|id| branch::after_commit(&self.root, paths, id, time, limit))
            .transpose()?;
        let mut window = Window {
            start: None,
            until: time,
            since: time,
            skip: 0,
            limit,
        };
        if low_pos.start.is_none() && high_pos.as_ref().is_none_or(|pos| pos.start.is_none()) {
            let a = low_pos.skip - 1;
            let b = high_pos.as_ref().map_or(0, |pos| pos.skip - 1);
            window.skip = a.min(b);
            window.limit = limit.min(a.abs_diff(b));
            if window.limit == 0 {
                return Ok(vec![]);
            }
            return branch::read(&self.root, paths, window);
        }
        // Beyond the tie-scan cap, anchor at the newer commit if one was supplied.
        let mut stop = low;
        if let Some(id) = upper {
            let ancestry = crate::git::runner::run_git(
                &["merge-base", "--is-ancestor", &id.0, &low.0],
                &self.root,
            )?;
            if ancestry.status.success() {
                window.start = Some(low);
                stop = id;
            } else {
                window.start = Some(id);
            }
        }
        let mut rows = branch::read(&self.root, paths, window)?;
        if let Some(end) = rows.iter().position(|row| &row.id == stop) {
            rows.truncate(end);
        }
        Ok(rows)
    }
}

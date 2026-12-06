//! Read branch history and per-path line counts together.
use super::*;
use crate::fs::docs_root::{docs_root_for, DocsRoot};
use crate::fs::plan_lifecycle::{DONE_PREFIX, IN_PROGRESS_PREFIX, RETIRED_PREFIX};
use crate::git::runner::{run_git, run_git_checked, run_git_checked_bytes};
use crate::planning::kinds::{is_feature_name, plans_dir, product_dir};
use std::collections::BTreeSet;

// Queries that must find an endpoint among commits with the same second, or scan a
// comparison interval, may inspect this many commits. Ordinary pages ask for 51.
pub(super) const SCAN_LIMIT: usize = 2000;

pub(super) fn commit_time(root: &Path, id: &VersionId) -> Result<u64> {
    ensure!(git::is_object_id(&id.0), "invalid commit id");
    let seconds = run_git_checked(
        &["show", "-s", "--no-show-signature", "--format=%ct", &id.0],
        root,
    )?;
    seconds
        .trim()
        .parse::<u64>()?
        .checked_mul(1000)
        .context("invalid commit time")
}

pub(super) struct Window<'a> {
    pub start: Option<&'a VersionId>,
    pub until: u64,
    pub since: u64,
    pub skip: usize,
    pub limit: usize,
}

pub(super) fn read(root: &Path, paths: &[String], window: Window<'_>) -> Result<Vec<VersionRow>> {
    let head = run_git(&["rev-parse", "--verify", "--quiet", "HEAD"], root)?;
    if head.status.code() == Some(1) || paths.is_empty() {
        return Ok(vec![]);
    }
    ensure!(head.status.success(), "could not resolve HEAD");
    let limit = window.limit.to_string();
    let until = format!("--min-age={}", window.until / 1000);
    let since = format!("--max-age={}", window.since / 1000);
    let skip = format!("--skip={}", window.skip);
    let mut args = vec![
        "log",
        &skip,
        "-z",
        "--root",
        "--no-renames",
        "--no-ext-diff",
        "--no-textconv",
        "--no-show-signature",
        "--no-notes",
        "--diff-merges=first-parent",
        "--numstat",
        "--format=%H%x00%ct%x00%an%x00%h%x00%s",
        "-n",
        &limit,
    ];
    if window.until != u64::MAX {
        args.push(&until);
    }
    if window.since > 0 {
        args.push(&since);
    }
    args.extend([window.start.map_or("HEAD", |id| id.0.as_str()), "--"]);
    args.extend(paths.iter().map(String::as_str));
    let bytes = run_git_checked_bytes(&args, root)?;
    parse(&bytes, &docs_root_for(root)?)
}

// Count only peers in the cursor's second. The following log can skip those
// peers without loading their diffs, and still sees siblings of merged commits.
pub(super) fn after_commit<'a>(
    root: &Path,
    paths: &[String],
    id: &'a VersionId,
    time: u64,
    limit: usize,
) -> Result<Window<'a>> {
    let second = time / 1000;
    let since = format!("--max-age={second}");
    let until = format!("--min-age={second}");
    let count = format!("--max-count={SCAN_LIMIT}");
    let mut args = vec!["rev-list", &since, &until, &count, "HEAD", "--"];
    args.extend(paths.iter().map(String::as_str));
    let ids = run_git_checked(&args, root)?;
    let offset = ids.lines().position(|line| line == id.0);
    Ok(Window {
        start: offset.is_none().then_some(id),
        until: time,
        since: 0,
        skip: offset.map_or(1, |i| i + 1),
        limit,
    })
}

fn parse(bytes: &[u8], docs_root: &DocsRoot) -> Result<Vec<VersionRow>> {
    let mut fields = bytes.split(|&b| b == 0);
    let mut result = Vec::new();
    let mut header = None;
    while let Some(field) = fields.next() {
        let field = field.strip_prefix(b"\n").unwrap_or(field);
        if field.is_empty() {
            continue;
        }
        if !field.contains(&b'\t') {
            header = Some(commit_header(field, &mut fields)?);
            continue;
        }
        let mut stats = field.splitn(3, |&b| b == b'\t');
        let added = count(stats.next().context("missing additions")?)?;
        let removed = count(stats.next().context("missing deletions")?)?;
        let Some(path) = stats
            .next()
            .and_then(|b| std::str::from_utf8(b).ok())
            .and_then(|s| Path::new(s).strip_prefix(docs_root.path()).ok())
        else {
            continue;
        };
        if path
            .to_str()
            .is_none_or(|s| check_relpath_syntax(s, docs_root).is_err())
        {
            continue;
        }
        let (id, made_at, info) = header.as_ref().context("missing commit")?;
        let kind = VersionKind::RepositoryChange;
        result.push(VersionRow {
            group: id.clone(),
            id: id.clone(),
            made_at: *made_at,
            path: path.into(),
            people: publish::credits(&kind, &[]),
            kind,
            commit: Some(info.clone()),
            added,
            removed,
        });
    }
    Ok(result)
}

fn commit_header<'a>(
    field: &[u8],
    fields: &mut impl Iterator<Item = &'a [u8]>,
) -> Result<(VersionId, u64, CommitInfo)> {
    let id = VersionId(std::str::from_utf8(field)?.to_owned());
    let mut next = || -> Result<&str> {
        Ok(std::str::from_utf8(
            fields.next().context("missing commit metadata")?,
        )?)
    };
    let time = next()?
        .parse::<u64>()?
        .checked_mul(1000)
        .context("invalid commit time")?;
    let info = CommitInfo {
        author: next()?.into(),
        short_id: next()?.into(),
        message: next()?.into(),
    };
    Ok((id, time, info))
}

fn count(value: &[u8]) -> Result<u32> {
    if value == b"-" {
        return Ok(0);
    }
    Ok(std::str::from_utf8(value)?.parse()?)
}

pub(super) fn doc_paths(path: &Path, docs_root: &DocsRoot) -> Result<Vec<String>> {
    let rel = check_relpath_syntax(path.to_str().context("invalid document path")?, docs_root)?;
    Ok(vec![format!(":(literal){}", rel.display())])
}

impl Versions {
    /// The pathspec of document `path` (relative to the docs root) in the branch history.
    pub(super) fn doc_paths(&self, path: &Path) -> Result<Vec<String>> {
        doc_paths(path, &self.docs_root()?)
    }

    pub(super) fn feature_specs(
        &self,
        feature: &str,
        visible: &impl Fn(&Path) -> bool,
    ) -> Result<Vec<String>> {
        ensure!(is_feature_name(feature), "invalid feature");
        let docs_root = docs_root_for(&self.root)?;
        let plans = plans_dir(Some(feature), &docs_root);
        let product = product_dir(feature, &docs_root);
        let mut paths = BTreeSet::from([
            format!(":(glob){}/**/*.md", product.display()),
            format!(":(literal){}/index.md", plans.display()),
        ]);
        for dir in [plans.clone(), plans.join("archive")] {
            for prefix in ["", IN_PROGRESS_PREFIX, DONE_PREFIX, RETIRED_PREFIX] {
                paths.insert(format!(":(glob){}/{prefix}PLAN-?*.md", dir.display()));
            }
        }
        let slugs = |project: &Project| {
            project
                .tree
                .plans
                .values()
                .filter(|p| p.feature.as_deref() == Some(feature))
                .map(|p| p.slug.clone())
                .collect::<Vec<_>>()
        };
        let briefs = match self.context.upgrade() {
            Some(ctx) => slugs(&ctx.project()),
            None => slugs(&Project::load(&self.root)?),
        };
        for slug in briefs {
            let slug = glob_literal(&slug);
            for base in [&plans, &plans_dir(None, &docs_root)] {
                paths.insert(format!(":(glob){}/briefs/{slug}/**/*.md", base.display()));
            }
        }
        for path in store::feature_paths(&self.records, feature)? {
            if visible(&path)
                && path.extension().is_some_and(|s| s == "md")
                && !path.starts_with(product.strip_prefix(docs_root.path())?)
            {
                paths.extend(doc_paths(&path, &docs_root)?);
            }
        }
        Ok(paths.into_iter().collect())
    }
}

fn glob_literal(s: &str) -> String {
    let mut glob = String::new();
    for c in s.chars() {
        if matches!(c, '*' | '?' | '[' | '\\') {
            glob.push('\\');
        }
        glob.push(c);
    }
    glob
}

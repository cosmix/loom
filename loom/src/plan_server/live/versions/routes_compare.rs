use std::path::Path;

use serde::Deserialize;

use super::super::{Comparison, CreditRole, Passage, Side, VersionId, Versions};
use super::{
    check_owned, checked_doc, internal, no_feature, no_version, optional, version_id, versions,
    visible, Authors,
};
use crate::fs::safe_read::{is_not_found, read_to_string_bounded};
use crate::plan_server::context::PlanContext;
use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::plan_server::live::docs::disk_io;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::trace;
use crate::plan_server::wire::history::{AuthorView, ComparisonView, PassageView};
use crate::planning::trace::settle;

pub(super) fn comparison(req: &ApiRequest<'_>) -> Result<ComparisonView, ApiResponse> {
    let store = versions(req.ctx).ok_or_else(no_feature)?;
    let (path, feature) = checked_doc(req, &visible(req)?)?;
    let (from, to) = sides(req, &store, &path)?;
    let Some(from) = from else {
        return Ok(unversioned(feature, current_text(req.ctx, &path)?));
    };
    let to_id = match &to {
        Side::Current => None,
        Side::Version(id) => Some(id.clone()),
    };
    let Comparison {
        before,
        after,
        passages,
    } = store
        .compare(&path, &from, to)
        .map_err(|error| text_error(&path, error))?;
    check_size(&path, &before)?;
    check_size(&path, &after)?;
    let mut authors = Authors::new(req.ctx);
    let contributors = contributors(&store, &path, &from, to_id.as_ref(), &mut authors)?;
    let passages = passages
        .into_iter()
        .map(|passage| passage_view(passage, &mut authors))
        .collect();
    Ok(ComparisonView {
        feature,
        before,
        after,
        from: Some(from.0),
        to: to_id.map_or_else(|| "current".into(), |id| id.0),
        passages,
        contributors,
    })
}

fn unversioned(feature: String, current: String) -> ComparisonView {
    ComparisonView {
        feature,
        before: current.clone(),
        after: current,
        from: None,
        to: "current".into(),
        passages: vec![],
        contributors: vec![],
    }
}

fn passage_view(passage: Passage, authors: &mut Authors<'_>) -> PassageView {
    let author = passage
        .author
        .as_ref()
        .map(|author| authors.author(author, passage.git_author.as_deref()));
    PassageView {
        before: [passage.before.start, passage.before.end],
        after: [passage.after.start, passage.after.end],
        block: passage.block,
        author,
        git_author: passage.git_author,
    }
}

fn sides(
    req: &ApiRequest<'_>,
    store: &Versions,
    path: &Path,
) -> Result<(Option<VersionId>, Side), ApiResponse> {
    let from = optional(req, "from");
    if let Some(turn) = from.and_then(|value| value.strip_prefix("turn:")) {
        let (start, end) = store
            .turn_versions(turn, path)
            .map_err(internal)?
            .ok_or_else(no_version)?;
        check_owned(store, path, &start)?;
        check_owned(store, path, &end)?;
        return Ok((Some(start), Side::Version(end)));
    }
    // Validate the explicit endpoint before the settled fallback can read text.
    let to = match optional(req, "to") {
        None | Some("current") => Side::Current,
        Some(raw) => {
            let id = version_id(raw)?;
            check_owned(store, path, &id)?;
            Side::Version(id)
        }
    };
    let from = match from {
        None => store.latest(path).map_err(internal)?,
        Some("settled") => Some(settled_version(req, store, path)?),
        Some(raw) => match raw.strip_prefix("before_merge:") {
            Some(time) => Some(before_merge(store, path, time)?),
            None => Some(version_id(raw)?),
        },
    };
    if let Some(id) = &from {
        check_owned(store, path, id)?;
    }
    Ok((from, to))
}

/// `from=before_merge:<unix ms>`: the newest BeforeMerge version captured at or before then.
fn before_merge(store: &Versions, path: &Path, time: &str) -> Result<VersionId, ApiResponse> {
    let time = time
        .parse::<u64>()
        .map_err(|_| ApiResponse::error(400, "bad_request", "Invalid merge time."))?;
    store
        .before_merge_at(path, time)
        .map_err(internal)?
        .ok_or_else(|| ApiResponse::error(404, "not_found", "No version before that merge."))
}

fn settled_version(
    req: &ApiRequest<'_>,
    store: &Versions,
    path: &Path,
) -> Result<VersionId, ApiResponse> {
    let newest_settle = store.last_settle(path).map_err(internal)?;
    if let Some(id) = newest_settle {
        return Ok(id);
    }
    let missing = || ApiResponse::error(404, "not_found", "No settled version.");
    let current = current_text(req.ctx, path)?;
    let mark = settle::settled_line(&current).ok_or_else(missing)?;
    let mark = settle::render(&mark);
    if let Some(id) = committed_settle(req, path, &mark) {
        return Ok(id);
    }
    store
        .oldest_in_latest_run(path, |row| {
            let text = store.text_at(path, &row.id)?;
            Ok(settle::settled_line(&text).is_some_and(|line| settle::render(&line) == mark))
        })
        .map_err(|error| text_error(path, error))?
        .ok_or_else(missing)
}

fn committed_settle(req: &ApiRequest<'_>, path: &Path, mark: &str) -> Option<VersionId> {
    // The trace handler resolves the mark on disk. A live buffer may hold another mark.
    let disk_mark = settle::render(&settle::settled_line(&disk_text(req.ctx, path).ok()?)?);
    if disk_mark != mark {
        return None;
    }
    let route = trace::routes()
        .into_iter()
        .find(|route| route.path == "/api/settled-version")?;
    let response = (route.handler)(req);
    #[derive(Deserialize)]
    struct SettledVersion {
        commit: Option<String>,
    }
    let result: SettledVersion = serde_json::from_slice(&response.body).ok()?;
    result.commit.map(VersionId)
}

/// Read the current side for comparisons without a saved endpoint or for the settle lookup.
fn current_text(ctx: &PlanContext, path: &Path) -> Result<String, ApiResponse> {
    if let Some(text) = ctx.services().live().and_then(|live| live.docs.text(path)) {
        check_size(path, &text)?;
        return Ok(text);
    }
    disk_text(ctx, path)
}

fn disk_text(ctx: &PlanContext, path: &Path) -> Result<String, ApiResponse> {
    let repo_path = ctx.docs_root_or_respond()?.path().join(path);
    if ctx.project().tree.get(&repo_path).is_none() {
        return Ok(String::new());
    }
    match read_to_string_bounded(ctx.root(), &repo_path, MAX_EDIT_BYTES) {
        Ok(text) => Ok(disk_io::normalize(&text)),
        Err(error) if is_not_found(&error) => Ok(String::new()),
        Err(error) => Err(text_error(path, error)),
    }
}

fn contributors(
    store: &Versions,
    path: &Path,
    from: &VersionId,
    to: Option<&VersionId>,
    authors: &mut Authors<'_>,
) -> Result<Vec<AuthorView>, ApiResponse> {
    let mut result = Vec::new();
    for row in store.between(path, from, to).map_err(internal)? {
        for credit in &row.people {
            if matches!(credit.role, CreditRole::Asker) {
                continue;
            }
            let name = row.commit.as_ref().map(|commit| commit.author.as_str());
            let author = authors.author(&credit.author, name);
            if !result.contains(&author) {
                result.push(author);
            }
        }
    }
    Ok(result)
}

fn text_error(path: &Path, error: anyhow::Error) -> ApiResponse {
    if super::super::restore::too_large(&error) {
        too_large(path)
    } else {
        internal(error)
    }
}

fn check_size(path: &Path, text: &str) -> Result<(), ApiResponse> {
    if text.len() > MAX_EDIT_BYTES {
        return Err(too_large(path));
    }
    Ok(())
}

fn too_large(path: &Path) -> ApiResponse {
    let message = format!("A version of {} is over 1 MiB", path.display());
    ApiResponse::error(413, "too_large", &message)
}

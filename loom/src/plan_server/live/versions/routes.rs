//! Hosted history routes. The access filter uses repository-relative paths.

#[path = "routes_compare.rs"]
mod compare;
#[path = "routes_restore.rs"]
mod restore;
#[path = "routes_views.rs"]
mod views;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::timeline::matches_page;
use super::{scope_of, KindFilter, Page, Scope, VersionId, VersionRow, Versions, PAGE_GROUPS};
use crate::plan_server::context::PlanContext;
use crate::plan_server::files::doc;
use crate::plan_server::hosted::access::{
    denied_response, AccessDenied, Action, RouteAccess, Target, TargetFrom, Visible,
};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};
use crate::plan_server::wire::history::{FeatureHistoryPage, FeatureVersion, HistoryPage};
use views::Authors;

pub fn routes() -> Vec<RouteSpec> {
    let get = |path, from, handler: fn(&ApiRequest<'_>) -> ApiResponse| RouteSpec {
        method: Method::Get,
        path,
        body: BodyKind::None,
        role: Role::Viewer,
        access: RouteAccess::Feature {
            action: Action::ReadHistory,
            from,
        },
        handler,
    };
    let document = TargetFrom::DocQuery("path");
    vec![
        get("/api/history", document, |req| doc::respond(history(req))),
        get(
            "/api/history/feature",
            TargetFrom::Query("feature"),
            |req| doc::respond(feature_history(req)),
        ),
        get("/api/history/compare", document, |req| {
            doc::respond(compare::comparison(req))
        }),
        get("/api/history/restore-preview", document, |req| {
            doc::respond(restore::preview(req))
        }),
        RouteSpec {
            method: Method::Post,
            path: "/api/history/restore",
            body: BodyKind::Json,
            role: Role::Viewer,
            access: RouteAccess::Handler,
            handler: |req| doc::respond(restore::restore(req)),
        },
    ]
}

fn versions(ctx: &PlanContext) -> Option<Arc<Versions>> {
    if !ctx.is_hosted() {
        return None;
    }
    ctx.services().live()?.versions.get().cloned()
}

fn visible(req: &ApiRequest<'_>) -> Result<Visible, ApiResponse> {
    let person = req.person.as_deref().ok_or_else(no_feature)?;
    Ok(req.ctx.access().visible(person))
}

fn checked_doc(
    req: &ApiRequest<'_>,
    visibility: &Visible,
) -> Result<(PathBuf, String), ApiResponse> {
    let docs_root = req.ctx.docs_root_or_respond()?;
    let repo_path = doc::checked_path(req.query.get("path"), &docs_root)?;
    if !visibility.doc(&repo_path) {
        return Err(no_feature());
    }
    let path: PathBuf = repo_path.components().skip(1).collect();
    // Briefs inherit their plan's scope. Removed documents fall back to their path's owner.
    let feature = match scope_of(&req.ctx.project(), &path) {
        Some(Scope::Feature(feature)) => feature,
        Some(Scope::Plan(_)) => String::new(),
        None => match Target::of_doc(&repo_path, &docs_root) {
            Target::Feature(feature) => feature,
            _ => String::new(),
        },
    };
    if !feature.is_empty() && !visibility.feature(&feature) {
        return Err(no_feature());
    }
    Ok((path, feature))
}

fn history(req: &ApiRequest<'_>) -> Result<HistoryPage, ApiResponse> {
    let store = versions(req.ctx).ok_or_else(no_feature)?;
    let visibility = visible(req)?;
    let (path, feature) = checked_doc(req, &visibility)?;
    let before = owned_param(&store, &path, req, "before")?;
    let group = owned_param(&store, &path, req, "group")?;
    let page = Page {
        before,
        kind: kind_filter(optional(req, "kind"))?,
        person: optional(req, "person").map(|id| PersonId(id.to_owned())),
    };
    let (rows, more) = if let Some(group) = group {
        let rows = store.group(&path, &group).map_err(internal)?;
        (rows.into_iter().map(|row| (row, 1)).collect(), false)
    } else {
        document_page(&store, &path, page)?
    };
    let mut authors = Authors::new(req.ctx);
    let docs_root = req.ctx.docs_root_or_respond()?;
    let versions = rows
        .into_iter()
        .filter(|(row, _)| visibility.doc(&docs_root.path().join(&row.path)))
        .map(|(row, checkpoints)| authors.version(row, checkpoints))
        .collect();
    Ok(HistoryPage {
        feature,
        versions,
        more,
    })
}

fn document_page(
    store: &Versions,
    path: &Path,
    page: Page,
) -> Result<(Vec<(VersionRow, usize)>, bool), ApiResponse> {
    let (rows, more) = store
        .document_page(path, &page, PAGE_GROUPS)
        .map_err(internal)?;
    Ok((grouped(rows, &page), more))
}

fn feature_history(req: &ApiRequest<'_>) -> Result<FeatureHistoryPage, ApiResponse> {
    let store = versions(req.ctx).ok_or_else(no_feature)?;
    let visibility = visible(req)?;
    let feature = req
        .query
        .get("feature")
        .filter(|name| visibility.feature(name))
        .ok_or_else(no_feature)?;
    let before = optional(req, "before").map(version_id).transpose()?;
    let docs_root = req.ctx.docs_root_or_respond()?;
    let visible_doc = |p: &Path| visibility.doc(&docs_root.path().join(p));
    if let Some(id) = &before {
        if !store
            .feature_owns(feature, id, visible_doc)
            .map_err(internal)?
        {
            return Err(no_version());
        }
    }
    let (rows, more) = store
        .feature_page(feature, before.as_ref(), visible_doc)
        .map_err(internal)?;
    let rows = grouped(rows, &Page::default());
    let mut authors = Authors::new(req.ctx);
    let versions = rows
        .into_iter()
        .map(|(row, checkpoints)| feature_version(req.ctx, &mut authors, row, checkpoints))
        .collect();
    Ok(FeatureHistoryPage {
        feature: feature.to_owned(),
        versions,
        more,
    })
}

fn feature_version(
    ctx: &PlanContext,
    authors: &mut Authors<'_>,
    row: VersionRow,
    checkpoints: usize,
) -> FeatureVersion {
    FeatureVersion {
        gone: !ctx
            .docs_root()
            .is_ok_and(|docs_root| ctx.root().join(docs_root.path()).join(&row.path).is_file()),
        path: row.path.to_string_lossy().into_owned(),
        version: authors.version(row, checkpoints),
    }
}

fn grouped(rows: impl IntoIterator<Item = VersionRow>, page: &Page) -> Vec<(VersionRow, usize)> {
    let mut group_order = HashMap::new();
    let mut positions = HashMap::new();
    let mut groups: Vec<(VersionRow, usize)> = Vec::new();
    for row in rows {
        let order = group_order.len();
        group_order.entry(row.group.clone()).or_insert(order);
        let key = (row.path.clone(), row.group.clone());
        let index = positions.entry(key).or_insert(groups.len());
        if let Some((entry, count)) = groups.get_mut(*index) {
            *count += 1;
            if !matches_page(entry, page) && matches_page(&row, page) {
                *entry = row;
            }
        } else {
            groups.push((row, 1));
        }
    }
    // Keep every path of a commit together so the last displayed id is a group cursor.
    groups.sort_by_key(|(row, _)| group_order[&row.group]);
    groups
}

fn kind_filter(kind: Option<&str>) -> Result<Option<KindFilter>, ApiResponse> {
    let kind = match kind {
        None => return Ok(None),
        Some("edit") => KindFilter::Edit,
        Some("claude_turn") => KindFilter::ClaudeTurn,
        Some("settle") => KindFilter::Settle,
        Some("restore") => KindFilter::Restore,
        Some("repository_change") => KindFilter::RepositoryChange,
        Some("commit") => KindFilter::Commit,
        Some(_) => {
            return Err(ApiResponse::error(
                400,
                "bad_request",
                "Unknown version kind.",
            ))
        }
    };
    Ok(Some(kind))
}

fn optional<'a>(req: &'a ApiRequest<'_>, name: &str) -> Option<&'a str> {
    req.query.get(name).filter(|value| !value.is_empty())
}

fn owned_param(
    store: &Versions,
    path: &Path,
    req: &ApiRequest<'_>,
    name: &str,
) -> Result<Option<VersionId>, ApiResponse> {
    let id = optional(req, name).map(version_id).transpose()?;
    if let Some(id) = &id {
        check_owned(store, path, id)?;
    }
    Ok(id)
}

fn version_id(raw: &str) -> Result<VersionId, ApiResponse> {
    if super::git::is_object_id(raw) {
        Ok(VersionId(raw.to_owned()))
    } else {
        Err(no_version())
    }
}

fn check_owned(store: &Versions, path: &Path, id: &VersionId) -> Result<(), ApiResponse> {
    if store.owns(path, id).map_err(internal)? {
        Ok(())
    } else {
        Err(no_version())
    }
}

fn no_feature() -> ApiResponse {
    denied_response(&AccessDenied::NotFound)
}

fn no_version() -> ApiResponse {
    ApiResponse::error(404, "not_found", "No such version.")
}

fn internal(error: anyhow::Error) -> ApiResponse {
    tracing::warn!(%error, "document history could not be read");
    ApiResponse::error(500, "internal", "History could not be read.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::live::versions::VersionKind;

    fn row(path: &str, id: &str, group: &str) -> VersionRow {
        VersionRow {
            id: VersionId(id.into()),
            kind: VersionKind::RepositoryChange,
            group: VersionId(group.into()),
            path: path.into(),
            made_at: 0,
            people: vec![],
            added: 0,
            removed: 0,
            commit: None,
        }
    }

    #[test]
    fn test_grouped_keeps_newest_checkpoint_and_each_path_of_a_commit() {
        let rows = [
            row("a.md", "edit-2", "edit-1"),
            row("a.md", "commit", "commit"),
            row("a.md", "other", "other"),
            row("b.md", "commit", "commit"),
            row("a.md", "edit-1", "edit-1"),
        ];
        let groups = grouped(rows, &Page::default());
        assert_eq!(groups.len(), 4);
        assert_eq!((groups[0].0.id.0.as_str(), groups[0].1), ("edit-2", 2));
        assert_eq!(groups[1].0.id.0, "commit");
        assert_eq!(groups[2].0.id.0, "commit");
        assert_eq!(groups[1].0.path, Path::new("a.md"));
        assert_eq!(groups[2].0.path, Path::new("b.md"));
        assert_eq!(groups[3].0.id.0, "other");
    }
}

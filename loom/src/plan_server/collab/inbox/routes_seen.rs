use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use chrono::Utc;
use serde::Deserialize;
use serde_json::json;

use super::super::{records, seen};
use super::{bad, internal, missing, ok, push_after_commit, signed_in, Answer, EmptyBody};
use crate::fs::safe_read::is_not_found;
use crate::plan_server::collab::doc_key::{doc_key, live_path, live_path_stored};
use crate::plan_server::context::PlanContext;
use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::plan_server::hosted::access::{denied_response, Action};
use crate::plan_server::live::author::Author;
use crate::plan_server::live::versions::{scope_of, Scope, VersionId, Versions};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::planning::discover::Document;
use crate::planning::kinds::DocKind;
use crate::planning::paths::check_relpath_syntax;
use crate::planning::project::Project;

pub(super) fn list(req: &ApiRequest<'_>) -> Answer {
    let (hosted, person) = signed_in(req)?;
    let feature = req.query.get("feature").ok_or_else(missing)?;
    let store = versions(req.ctx)?;
    let docs = feature_docs(req.ctx, feature);
    let author = Author::Person(person.id.clone());
    let opened = hosted
        .records
        .read(|conn| records::has_opened(conn, &person.id, feature))
        .map_err(internal)?;
    if !opened {
        // Pinning can write through the same records store. Take the versions
        // before locking it to write the marker and baseline in one transaction.
        let current = document_versions(&store, &docs, &author, true).map_err(internal)?;
        let first = hosted
            .records
            .write(|tx| {
                let now = Utc::now();
                let first = seen::first_open(tx, &person.id, feature, now)?;
                if first {
                    seen::start_at_first_open(tx, &person.id, feature, &current, now)?;
                }
                Ok::<_, anyhow::Error>(first)
            })
            .map_err(internal)?;
        if first {
            return Ok(ApiResponse::json(200, &json!({ "changed": [] })));
        }
    }

    let current = document_versions(&store, &docs, &author, false).map_err(internal)?;
    let existing: HashSet<_> = docs.iter().map(|doc| doc_key(&doc.path)).collect();
    let mut changes = hosted
        .records
        .read(|conn| seen::changes(conn, &person.id, feature, &current))
        .map_err(internal)?;
    // An existing document without versions does not appear as a removal.
    changes.retain(|change| change.to.is_some() || !existing.contains(&change.doc_key));
    Ok(ApiResponse::json(200, &json!({ "changed": changes })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SeenBody {
    feature: String,
    doc_path: String,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    version: Option<String>,
}

pub(super) fn mark(req: &ApiRequest<'_>) -> Answer {
    let (hosted, person) = signed_in(req)?;
    let body: SeenBody = req.json()?;
    let feature = body.feature.as_str();
    req.ctx
        .access()
        .require_for_id(person, Some(feature), Action::SeeFeature, false)
        .map_err(|why| denied_response(&why))?;
    let docs_root = req.ctx.docs_root().map_err(|_| missing())?;
    let relative = body
        .doc_path
        .strip_prefix(&docs_root.prefix())
        .ok_or_else(missing)?;
    let path = check_relpath_syntax(relative, &docs_root).map_err(|_| missing())?;
    let key = doc_key(&path);
    let version = match body.version {
        Some(version) => Some(checked_version(req.ctx, feature, &path, relative, version)?),
        None => {
            require_removed(req.ctx, feature, &path, &key)?;
            None
        }
    };
    let saved = hosted
        .records
        .write(|tx| {
            if let Some(version) = &version {
                records::set_seen(
                    tx,
                    &person.id,
                    feature,
                    &key,
                    &body.doc_path,
                    &version.0,
                    &Utc::now().to_rfc3339(),
                )?;
                Ok(true)
            } else {
                records::drop_seen(tx, &person.id, feature, &key, &body.doc_path)
            }
        })
        .map_err(internal)?;
    if !saved {
        return Err(missing());
    }
    push_after_commit(req, Some(feature));
    Ok(ok())
}

pub(super) fn mark_all(req: &ApiRequest<'_>) -> Answer {
    let (hosted, person) = signed_in(req)?;
    let _: EmptyBody = req.json()?;
    let feature = req.query.get("feature").ok_or_else(missing)?;
    let docs = feature_docs(req.ctx, feature);
    let store = versions(req.ctx)?;
    let current = document_versions(&store, &docs, &Author::Person(person.id.clone()), true)
        .map_err(internal)?;
    hosted
        .records
        .write(|tx| seen::replace(tx, &person.id, feature, &current, Utc::now()))
        .map_err(internal)?;
    push_after_commit(req, Some(feature));
    Ok(ok())
}

/// A seen mark without a version records a removal, so no such document may still exist.
fn require_removed(ctx: &PlanContext, feature: &str, path: &Path, key: &str) -> Answer<()> {
    if ctx.project().tree.get(path).is_some()
        || feature_docs(ctx, feature)
            .iter()
            .any(|doc| doc_key(&doc.path) == key)
    {
        return Err(bad("An existing document needs a version."));
    }
    Ok(())
}

fn checked_version(
    ctx: &PlanContext,
    feature: &str,
    path: &Path,
    relative: &str,
    version: String,
) -> Answer<VersionId> {
    {
        let project = ctx.project();
        let doc = project.tree.get(path).ok_or_else(missing)?;
        if !belongs(&project, doc, feature) || !versionable(doc) {
            return Err(missing());
        }
    }
    if !matches!(version.len(), 40 | 64)
        || !version
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(bad("Invalid document version."));
    }
    let id = VersionId(version);
    if !versions(ctx)?
        .owns(Path::new(relative), &id)
        .map_err(internal)?
    {
        return Err(missing());
    }
    Ok(id)
}

fn feature_docs(ctx: &PlanContext, feature: &str) -> Vec<Document> {
    let project = ctx.project();
    project
        .tree
        .docs
        .iter()
        .filter(|doc| belongs(&project, doc, feature))
        .cloned()
        .collect()
}

fn belongs(project: &Project, doc: &Document, feature: &str) -> bool {
    if let DocKind::Plan { slug, .. } = &doc.kind {
        // Copies of a plan share one stable key. Use the same winner as discovery.
        if !project
            .tree
            .plan(slug)
            .is_some_and(|plan| plan.path == doc.path)
        {
            return false;
        }
    }
    live_path(&doc.path, &project.tree.docs_root).is_some_and(
        |path| matches!(scope_of(project, path), Some(Scope::Feature(owner)) if owner == feature),
    )
}

fn versionable(doc: &Document) -> bool {
    !doc.via_symlink && doc.size <= MAX_EDIT_BYTES as u64
}

fn versions(ctx: &PlanContext) -> Answer<Arc<Versions>> {
    ctx.services()
        .live()
        .and_then(|live| live.versions.get().cloned())
        .ok_or_else(|| ApiResponse::error(503, "unavailable", "Document versions are unavailable."))
}

fn document_versions(
    store: &Versions,
    docs: &[Document],
    author: &Author,
    pin_all: bool,
) -> anyhow::Result<Vec<seen::DocumentVersion>> {
    let mut current = Vec::new();
    for doc in docs.iter().filter(|doc| versionable(doc)) {
        let Some(path) = live_path_stored(&doc.path) else {
            continue;
        };
        let saved = if pin_all { None } else { store.latest(path)? };
        let version = match saved {
            Some(id) => Some(id),
            // Discovery can see a new file before the version store has any history for it.
            None => match store.pin_current(path, author.clone()) {
                Ok(version) => Some(version),
                Err(error)
                    if is_not_found(&error)
                        || error.downcast_ref::<std::string::FromUtf8Error>().is_some() =>
                {
                    None
                }
                Err(error) => return Err(error),
            },
        };
        if let Some(version) = version {
            current.push((
                doc_key(&doc.path),
                doc.path.to_string_lossy().into_owned(),
                version,
            ));
        }
    }
    Ok(current)
}

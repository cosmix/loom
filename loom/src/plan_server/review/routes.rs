//! HTTP routes of the review loop.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::fs::docs_root::DocsRoot;
use crate::git::revision::head_commit;
use crate::git::worktree::WorktreeGit;
use crate::plan_server::concept::links::implemented_by as section_plans;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{Action, RouteAccess, TargetFrom, Visible};
use crate::plan_server::request::{ApiRequest, ApiResponse, QueryParams};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};
use crate::plan_server::wire::paths::to_doc_rel;
use crate::plan_server::wire::review::{
    AtCommitResponse, BuiltNoteWire, BuiltResponse, ChangedDocWire, CompareResponse, DocChange,
    HashesResponse, ImplementedByResponse, OpenQuestionsMessage, RefResponse,
};
use crate::planning::paths::{check_relpath_syntax, symlink_component};

use super::built::{built_from, built_inputs, BuiltNote};
use super::compare::{
    changed_since, changed_since_where, commit_exists, discoverable, is_commit_id, resolve_ref,
    text_at, BlobTooLarge, ChangedDoc, ChangedDocChange, RefError,
};
use super::questions::open_question_counts;

/// The review-loop HTTP endpoints and their authorization rules.
pub fn routes() -> Vec<RouteSpec> {
    let viewer = |path, access, handler: fn(&ApiRequest<'_>) -> ApiResponse| RouteSpec {
        method: Method::Get,
        path,
        body: BodyKind::None,
        role: Role::Viewer,
        access,
        handler,
    };
    vec![
        RouteSpec {
            method: Method::Post,
            path: "/api/restore",
            body: BodyKind::Json,
            role: Role::Holder,
            access: RouteAccess::Handler,
            handler: super::turn_routes::restore,
        },
        viewer(
            "/api/turn-sections",
            RouteAccess::Handler,
            super::turn_routes::turn_sections,
        ),
        viewer("/api/hashes", RouteAccess::Handler, hashes),
        viewer("/api/ref", RouteAccess::Handler, reference),
        viewer("/api/compare", RouteAccess::Handler, compare),
        viewer(
            "/api/at-commit",
            RouteAccess::Feature {
                action: Action::ReadHistory,
                from: TargetFrom::RepoDocQuery("path"),
            },
            at_commit,
        ),
        viewer(
            "/api/built",
            RouteAccess::Feature {
                action: Action::ReadDocuments,
                from: TargetFrom::DocQuery("section"),
            },
            built,
        ),
        viewer("/api/open-questions", RouteAccess::Handler, open_questions),
        viewer("/api/implemented-by", RouteAccess::Handler, implemented_by),
    ]
}

/// Install review state and authoring, reconnect and watcher hooks.
pub fn install(ctx: &Arc<PlanContext>) {
    super::setup::install(ctx);
}

fn hashes(req: &ApiRequest<'_>) -> ApiResponse {
    let visible = visible(req);
    // Copy the hashes out and drop the guard before git runs: the watcher waits on it.
    let docs = {
        let project = req.ctx.project();
        project
            .docs
            .keys()
            .filter(|path| visible.as_ref().is_none_or(|visible| visible.doc(path)))
            .filter_map(|path| {
                project
                    .content_hash(path)
                    .map(|hash| (path.to_string_lossy().into_owned(), hash.to_owned()))
            })
            .collect()
    };
    let head = match head_commit(&WorktreeGit::discovered(req.ctx.root())) {
        Ok(head) => head,
        Err(_) => {
            return ApiResponse::error(500, "internal", "the current commit could not be read");
        }
    };
    ApiResponse::json(200, &HashesResponse { head, docs })
}

fn reference(req: &ApiRequest<'_>) -> ApiResponse {
    let name = match parameter(&req.query, "name") {
        Ok(name) => name,
        Err(error) => return error,
    };
    match resolve_ref(req.ctx.root(), name) {
        Ok(commit) => ApiResponse::json(200, &RefResponse { commit }),
        Err(RefError::Invalid(_)) => ApiResponse::error(400, "bad_ref", "the ref name is invalid"),
        Err(RefError::Unknown(_)) => {
            ApiResponse::error(404, "not_found", "the ref does not name a known commit")
        }
    }
}

fn compare(req: &ApiRequest<'_>) -> ApiResponse {
    let commit = match commit_parameter(&req.query) {
        Ok(commit) => commit,
        Err(error) => return error,
    };
    let root = req.ctx.root();
    let available = commit_exists(root, commit);
    let docs = if available {
        let changed = match visible(req) {
            Some(visible) => changed_since_where(root, commit, |path| visible.doc(path)),
            None => changed_since(root, commit),
        };
        match changed {
            Ok(docs) => docs.into_iter().map(changed_doc_wire).collect(),
            Err(_) => {
                return ApiResponse::error(500, "internal", "documents could not be compared");
            }
        }
    } else {
        Vec::new()
    };
    ApiResponse::json(
        200,
        &CompareResponse {
            commit: commit.to_owned(),
            available,
            docs,
        },
    )
}

fn changed_doc_wire(doc: ChangedDoc) -> ChangedDocWire {
    ChangedDocWire {
        path: doc.path,
        change: match doc.change {
            ChangedDocChange::Added => DocChange::Added,
            ChangedDocChange::Changed => DocChange::Changed,
            ChangedDocChange::Removed => DocChange::Removed,
        },
    }
}

fn at_commit(req: &ApiRequest<'_>) -> ApiResponse {
    let (commit, path, doc_rel) = match at_commit_query(req) {
        Ok(query) => query,
        Err(error) => return error,
    };
    let root = req.ctx.root();
    if !commit_exists(root, commit) {
        return ApiResponse::error(400, "bad_commit", "the commit is unavailable");
    }
    match text_at(root, commit, doc_rel) {
        Ok(text) => ApiResponse::json(
            200,
            &AtCommitResponse {
                path: path.to_owned(),
                text,
            },
        ),
        Err(error) if error.is::<BlobTooLarge>() => {
            ApiResponse::error(413, "too_large", "the committed document is over 1 MiB")
        }
        Err(_) => ApiResponse::error(500, "internal", "the committed document could not be read"),
    }
}

/// The commit, the requested path and that path relative to `doc/`, after the request-path
/// checks: syntax and symlinks (400), then discovery's name rules (404, as `/api/doc` answers
/// for a document discovery does not list). The path need not exist now: compare lists
/// documents removed since the commit, and the web reads their committed text here.
fn at_commit_query<'a>(
    req: &'a ApiRequest<'_>,
) -> Result<(&'a str, &'a str, &'a str), ApiResponse> {
    let commit = commit_parameter(&req.query)?;
    let path = parameter(&req.query, "path")?;
    let docs_root = req.ctx.docs_root_or_respond()?;
    let doc_rel = to_doc_rel(path, &docs_root).ok_or_else(|| {
        ApiResponse::error(400, "bad_path", "the path must be a repository document")
    })?;
    let rel = validate_doc_path(req.ctx.root(), &docs_root, doc_rel)?;
    if !discoverable(&rel, &docs_root) {
        let message = format!("{} is not a discovered document", rel.display());
        return Err(ApiResponse::error(404, "not_found", &message));
    }
    Ok((commit, path, doc_rel))
}

/// Notes for the section document at the doc-relative `section` path (`product/f/section_01.md`),
/// the form `/api/doc`, `/api/at-commit` and the other document routes take. A path that names no
/// discovered document, or one outside a feature's product sections, answers no notes.
fn built(req: &ApiRequest<'_>) -> ApiResponse {
    let section = match parameter(&req.query, "section") {
        Ok(section) => section,
        Err(error) => return error,
    };
    let docs_root = match req.ctx.docs_root_or_respond() {
        Ok(docs_root) => docs_root,
        Err(response) => return response,
    };
    let rel = match validate_doc_path(req.ctx.root(), &docs_root, section) {
        Ok(rel) => rel,
        Err(error) => return error,
    };
    // The guard covers only the project reads; git runs after it is dropped.
    let inputs = {
        let project = req.ctx.project();
        let id = project.tree.get(&rel).map(|doc| doc.id.0.clone());
        id.map(|id| built_inputs(&project, &id))
    };
    let Some(inputs) = inputs else {
        return built_response(Vec::new());
    };
    match inputs.and_then(built_from) {
        Ok(notes) => built_response(notes),
        Err(error) => {
            tracing::warn!("loom plan could not read built notes for {section}: {error:#}");
            ApiResponse::error(500, "internal", "built notes could not be read")
        }
    }
}

fn built_response(notes: Vec<BuiltNote>) -> ApiResponse {
    ApiResponse::json(
        200,
        &BuiltResponse {
            notes: notes.into_iter().map(built_note_wire).collect(),
        },
    )
}

fn built_note_wire(note: BuiltNote) -> BuiltNoteWire {
    match note {
        BuiltNote::ChangedAfter {
            slug,
            built,
            base_commit,
        } => BuiltNoteWire::ChangedAfter {
            slug,
            built,
            base_commit,
        },
        BuiltNote::Running { slug } => BuiltNoteWire::Running { slug },
    }
}

fn open_questions(req: &ApiRequest<'_>) -> ApiResponse {
    let mut counts = open_question_counts(&req.ctx.project());
    if let Some(visible) = visible(req) {
        counts.retain(|path, _| visible.doc(Path::new(path)));
    }
    ApiResponse::json(200, &OpenQuestionsMessage { counts })
}

fn implemented_by(req: &ApiRequest<'_>) -> ApiResponse {
    let visible = visible(req);
    let project = req.ctx.project();
    let mut sections = BTreeMap::new();
    for feature in &project.features {
        if visible
            .as_ref()
            .is_some_and(|visible| !visible.feature(&feature.name))
        {
            continue;
        }
        for &number in feature.implemented_by.keys() {
            let id = format!("product/{}/section_{number:02}", feature.name);
            sections.insert(id, section_plans(&project, &feature.name, number));
        }
    }
    ApiResponse::json(200, &ImplementedByResponse { sections })
}

fn visible(req: &ApiRequest<'_>) -> Option<Visible> {
    req.person
        .as_deref()
        .map(|person| req.ctx.access().visible(person))
}

fn parameter<'a>(query: &'a QueryParams, name: &str) -> Result<&'a str, ApiResponse> {
    query.get(name).ok_or_else(|| {
        ApiResponse::error(
            400,
            "bad_request",
            &format!("the {name} parameter is missing"),
        )
    })
}

fn commit_parameter(query: &QueryParams) -> Result<&str, ApiResponse> {
    let commit = parameter(query, "commit")?;
    if !is_commit_id(commit) {
        return Err(ApiResponse::error(
            400,
            "bad_commit",
            "the commit must be 40 lowercase hex digits",
        ));
    }
    Ok(commit)
}

/// The repository-relative path of `raw` (relative to `doc/`) when its syntax is valid and no
/// component is a symlink.
fn validate_doc_path(root: &Path, docs_root: &DocsRoot, raw: &str) -> Result<PathBuf, ApiResponse> {
    let rel = check_relpath_syntax(raw, docs_root)
        .map_err(|_| ApiResponse::error(400, "bad_path", "the document path is invalid"))?;
    match symlink_component(root, &rel) {
        Ok(None) => Ok(rel),
        Ok(Some(_)) => Err(ApiResponse::error(
            400,
            "bad_path",
            "the document path crosses a symlink",
        )),
        Err(_) => Err(ApiResponse::error(
            500,
            "internal",
            "the document path could not be checked",
        )),
    }
}

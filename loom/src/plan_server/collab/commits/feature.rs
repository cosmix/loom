use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::json;

use crate::fs::docs_root::DocsRoot;
use crate::git::status_entries::{parse_porcelain_v1_z, PORCELAIN_V1_Z};
use crate::git::user_git::run_literal;
use crate::plan_server::hosted::access::{denied_response, AccessDenied, Action};
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::live::docs::{WriteOutcome, WriteReason};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::run::commit::{commit_doc_changes_as, valid_message, valid_path};
use crate::plan_server::wire::run::ChangedPath;
use crate::planning::kinds::{feature_dir_name, is_feature_name, plans_dir, product_dir};

use super::{capture_commit, lock_commits, CommitAuthor, CommitReply};

fn require_owner<'a>(req: &'a ApiRequest<'_>) -> Result<(&'a Person, String), ApiResponse> {
    if !req.ctx.is_hosted() {
        return Err(ApiResponse::error(
            404,
            "not_found",
            "This route requires hosted mode.",
        ));
    }
    let person = req
        .person
        .as_deref()
        .ok_or_else(|| ApiResponse::error(401, "not_signed_in", "You are not signed in."))?;
    let feature = req
        .query
        .get("feature")
        .filter(|name| is_feature_name(name))
        .ok_or_else(|| ApiResponse::error(400, "bad_target", "Invalid request target."))?;
    let owner = req
        .ctx
        .project()
        .features
        .iter()
        .find(|row| row.name == feature)
        .map(|row| row.name.clone());
    req.ctx
        .access()
        .require_for_id(person, owner.as_deref(), Action::CommitChanges, false)
        .map_err(|why| denied_response(&why))?;
    let feature = owner.ok_or_else(|| denied_response(&AccessDenied::NotFound))?;
    if !req.ctx.access().visible(person).feature(&feature) {
        return Err(denied_response(&AccessDenied::NotFound));
    }
    Ok((person, feature))
}

fn is_feature_path(path: &str, feature: &str, docs_root: &DocsRoot) -> bool {
    valid_path(path, docs_root) && feature_dir_name(Path::new(path), docs_root) == Some(feature)
}

fn changed_documents(root: &Path, docs_root: &DocsRoot, feature: &str) -> Result<Vec<ChangedPath>> {
    let product = product_dir(feature, docs_root);
    let plans = plans_dir(Some(feature), docs_root);
    let [product, plans] = [product.as_path(), plans.as_path()]
        .map(|dir| dir.to_str().context("feature directory is not UTF-8"));
    let mut args = vec!["--no-optional-locks"];
    args.extend(PORCELAIN_V1_Z);
    // List additions and deletions independently, including moves across feature boundaries.
    args.push("--no-renames");
    let output = run_literal(root, &args, &[product?, plans?])
        .context("reading the feature's current changes")?;
    ensure!(output.status.success(), "git status failed for the feature");
    Ok(parse_porcelain_v1_z(&output.stdout)?
        .into_iter()
        .filter(|entry| {
            is_feature_path(&entry.path, feature, docs_root) && !root.join(&entry.path).is_dir()
        })
        .map(|entry| ChangedPath {
            status: entry.code_str().to_owned(),
            path: entry.path,
        })
        .collect())
}

pub(super) fn get_changes(req: &ApiRequest<'_>) -> ApiResponse {
    let (_, feature) = match require_owner(req) {
        Ok(owner) => owner,
        Err(response) => return response,
    };
    let docs_root = match req.ctx.docs_root_or_respond() {
        Ok(docs_root) => docs_root,
        Err(response) => return response,
    };
    let current = match changed_documents(req.ctx.root(), &docs_root, &feature) {
        Ok(current) => current,
        Err(_) => return changes_unavailable(),
    };
    let mut paths: BTreeSet<_> = current.into_iter().map(|change| change.path).collect();
    if let Some(live) = req.ctx.services().live() {
        paths.extend(
            live.docs
                .dirty_paths()
                .into_iter()
                .filter_map(|path| {
                    docs_root
                        .path()
                        .join(path)
                        .into_os_string()
                        .into_string()
                        .ok()
                })
                .filter(|path| is_feature_path(path, &feature, &docs_root)),
        );
    }
    ApiResponse::json(200, &json!({ "paths": paths }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommitRequest {
    paths: Vec<String>,
    message: String,
}

pub(super) fn post_commit(req: &ApiRequest<'_>) -> ApiResponse {
    let (person, feature) = match require_owner(req) {
        Ok(owner) => owner,
        Err(response) => return response,
    };
    let body: CommitRequest = match req.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    if !valid_message(&body.message) {
        return ApiResponse::error(
            400,
            "invalid_message",
            "Use a message of 1 to 2,000 bytes with no NUL byte.",
        );
    }
    let docs_root = match req.ctx.docs_root_or_respond() {
        Ok(docs_root) => docs_root,
        Err(response) => return response,
    };
    if body.paths.is_empty()
        || body
            .paths
            .iter()
            .any(|path| !is_feature_path(path, &feature, &docs_root))
    {
        return invalid_paths();
    }
    let author = match CommitAuthor::for_context(req.ctx, person).as_arg() {
        Ok(author) => author,
        Err(_) => {
            return ApiResponse::error(
                400,
                "invalid_author",
                "Invalid commit author name or email.",
            );
        }
    };
    let _guard = lock_commits();
    if let Err(response) = flush_feature(req, &feature) {
        return response;
    }
    match commit_feature_docs(req.ctx.root(), &docs_root, &feature, &body, &author) {
        Ok(reply) => ApiResponse::json(200, &reply),
        Err(response) => response,
    }
}

fn flush_feature(req: &ApiRequest<'_>, feature: &str) -> Result<(), ApiResponse> {
    if let Err(reason) = req.ctx.refuse_if_stopping() {
        return Err(ApiResponse::error(503, "stopping", reason));
    }
    let Some(live) = req.ctx.services().live() else {
        return Err(ApiResponse::error(
            503,
            "unavailable",
            "Live documents are unavailable.",
        ));
    };
    if live
        .docs
        .write_feature(feature, WriteReason::BeforeCommit)
        .into_iter()
        .any(|(_, outcome)| matches!(outcome, WriteOutcome::Failed { .. }))
    {
        let reply = CommitReply::refused("not committed: a feature document could not be written");
        return Err(ApiResponse::json(200, &reply));
    }
    Ok(())
}

fn commit_feature_docs(
    root: &Path,
    docs_root: &DocsRoot,
    feature: &str,
    body: &CommitRequest,
    author: &str,
) -> Result<CommitReply, ApiResponse> {
    let current = changed_documents(root, docs_root, feature).map_err(|_| changes_unavailable())?;
    let paths: BTreeSet<_> = current.iter().map(|change| change.path.as_str()).collect();
    if body.paths.iter().any(|path| !paths.contains(path.as_str())) {
        return Err(invalid_paths());
    }
    Ok(capture_commit(|on_line| {
        commit_doc_changes_as(root, &body.paths, &body.message, &current, author, on_line)
    }))
}

fn invalid_paths() -> ApiResponse {
    ApiResponse::error(
        400,
        "invalid_paths",
        "Select current changes in this feature.",
    )
}

fn changes_unavailable() -> ApiResponse {
    ApiResponse::error(
        500,
        "internal",
        "The feature's current changes could not be read.",
    )
}

#[cfg(test)]
#[path = "tests_feature.rs"]
mod tests;

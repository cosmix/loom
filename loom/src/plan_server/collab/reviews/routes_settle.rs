use std::path::Path;

use anyhow::Context;

use crate::plan_server::hosted::access::{denied_response, Action, Target};
use crate::plan_server::records::{people, Records};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::reviews::{ReviewState, SettlePreviewView, SettleSnapshotView};
use crate::planning::trace::DocRole;

use super::super::{panel, records, settle};
use super::{can_read, check_feature, doc_query, internal, not_found, signed_in, valid_version};

pub(super) fn read_snapshot(req: &ApiRequest<'_>) -> ApiResponse {
    let read = || {
        let person = signed_in(req)?;
        let version = req
            .query
            .get("version")
            .filter(|id| valid_version(id))
            .ok_or_else(not_found)?;
        let store = Records::of(req.ctx)
            .context("Review records unavailable.")
            .map_err(internal)?;
        let row = store
            .read(|conn| records::snapshot(conn, version))
            .map_err(internal)?
            .ok_or_else(not_found)?;
        req.ctx
            .access()
            .require_for_id(person, Some(&row.feature), Action::ReadComments, false)
            .map_err(|why| denied_response(&why))?;
        let docs_root = req.ctx.docs_root_or_respond()?;
        if Target::of_doc(Path::new(&row.doc_path), &docs_root)
            != Target::Feature(row.feature.clone())
            || !can_read(req, person, &row.feature, &row.doc_path)
        {
            return Err(not_found());
        }
        let settled_by = people::get(&store, &row.settled_by).map_err(internal)?;
        let view = SettleSnapshotView {
            version: row.version,
            settled_by: settled_by
                .as_ref()
                .map(Into::into)
                .unwrap_or_else(|| panel::unknown_person(&row.settled_by)),
            settled_at: row.settled_at,
            reviewers: serde_json::from_str(&row.reviewers_json)
                .context("Read the saved reviewer views.")
                .map_err(internal)?,
            open_threads: row.open_threads,
        };
        Ok(ApiResponse::json(200, &view))
    };
    read().unwrap_or_else(|response| response)
}

pub(super) fn preview(req: &ApiRequest<'_>) -> ApiResponse {
    let read = || {
        let person = signed_in(req)?;
        let path = doc_query(req)?;
        let (doc, role) =
            panel::ReviewDocument::load_settle(req.ctx, path).map_err(|_| not_found())?;
        check_feature(req, person, doc.feature(), path)?;
        let view = preview_view(req, &doc, role).map_err(internal)?;
        Ok(ApiResponse::json(200, &view))
    };
    read().unwrap_or_else(|response| response)
}

fn preview_view(
    req: &ApiRequest<'_>,
    doc: &panel::ReviewDocument,
    role: DocRole,
) -> anyhow::Result<SettlePreviewView> {
    let store = Records::of(req.ctx).context("Review records unavailable.")?;
    let inputs = store.read(|conn| settle::inputs(conn, doc.feature(), &doc.doc_key))?;
    let reviewers = if matches!(role, DocRole::Plan | DocRole::Section) {
        let versions = panel::versions(req.ctx)?;
        let people = panel::load_people(&store, &inputs, None)?;
        panel::reviewer_views(&inputs, &versions, &doc.paths, &people)
    } else {
        Vec::new()
    };
    let mut warnings = Vec::new();
    if reviewers
        .iter()
        .any(|reviewer| reviewer.state == ReviewState::Stale)
    {
        warnings.push("There is a stale approval.".to_owned());
    }
    if reviewers
        .iter()
        .any(|reviewer| reviewer.state == ReviewState::ChangesRequested)
    {
        warnings.push("A reviewer has requested changes.".to_owned());
    }
    if inputs.open_threads > 0 {
        warnings.push("Open threads will stay open after settling.".to_owned());
    }
    Ok(SettlePreviewView {
        reviewers,
        open_threads: inputs.open_threads,
        warnings,
    })
}

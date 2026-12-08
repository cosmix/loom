//! `POST /api/findings/group`: retitle, resummarize or regrade a group, which pins it.

use serde::Deserialize;

use super::status_route::{check_feature, update_ledger};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::trace::ImportanceView;
use crate::planning::findings::{parse, upsert_group, FindingGroup, Importance};
use crate::planning::trace::shown_importance;
use crate::utils::text::single_line;

/// The longest group summary, in characters: three sentences (common.md D1) of at most 200
/// characters each, the cap of a finding's reason (`planning::findings::reason`).
const MAX_SUMMARY_CHARS: usize = 600;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupRequest {
    feature: String,
    id: String,
    /// The `normalized_hash` of the ledger text the reader opened.
    hash: String,
    title: Option<String>,
    summary: Option<String>,
    importance: Option<ImportanceView>,
}

pub fn group_route(req: &ApiRequest<'_>) -> ApiResponse {
    let body: GroupRequest = match req.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    if let Err(response) = check_feature(req, &body.feature) {
        return response;
    }
    let blank = |title: &String| single_line(title).is_empty();
    if body.title.as_ref().is_some_and(blank) {
        return ApiResponse::error(400, "bad_request", "a group needs a title");
    }
    let long = |summary: &String| single_line(summary).chars().count() > MAX_SUMMARY_CHARS;
    if body.summary.as_ref().is_some_and(long) {
        return ApiResponse::error(
            400,
            "bad_request",
            &format!("a group summary is at most {MAX_SUMMARY_CHARS} characters"),
        );
    }
    update_ledger(req, &body.feature, &body.hash, |text| {
        edited(req, text, &body)
    })
}

fn edited(req: &ApiRequest<'_>, text: &str, body: &GroupRequest) -> Result<String, String> {
    let ledger = parse(text);
    let old = ledger.groups.iter().find(|group| group.id == body.id);
    let old = old.ok_or_else(|| format!("the ledger has no such group: {}", body.id))?;
    // Pinning stores what the reader saw, so a rename does not regrade the group. The project
    // guard is dropped here: the save that follows reads the project again.
    let shown = {
        let project = req.ctx.project();
        project
            .feature(&body.feature)
            .map_or(old.importance, |feature| {
                shown_importance(&project, feature, &ledger, old)
            })
    };
    let group = FindingGroup {
        id: old.id.clone(),
        title: body.title.clone().unwrap_or_else(|| old.title.clone()),
        summary: body
            .summary
            .clone()
            .map_or_else(|| old.summary.clone(), |summary| single_line(&summary)),
        importance: body.importance.map_or(shown, importance_of),
        pinned: true,
    };
    upsert_group(text, group).map_err(|error| error.to_string())
}

fn importance_of(view: ImportanceView) -> Importance {
    match view {
        ImportanceView::High => Importance::High,
        ImportanceView::Normal => Importance::Normal,
        ImportanceView::Low => Importance::Low,
    }
}

//! `POST /api/findings/sort`: sort a feature's findings now.

use serde::Deserialize;
use serde_json::json;

use super::{request_sort, Requested, Trigger};
use crate::plan_server::authoring::Refusal;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::trace::check_feature;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SortRequest {
    feature: String,
}

/// Open to every browser that may triage, holder or not: a sort takes no authoring.
pub(in crate::plan_server) fn sort_now_route(req: &ApiRequest<'_>) -> ApiResponse {
    let body: SortRequest = match req.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    // The gate refuses the other findings writers here; it checks no viewer route.
    if req.ctx.read_only().is_read_only() {
        let message = req.ctx.refusal_message(&Refusal::ReadOnlyMode);
        return ApiResponse::error(403, "read_only", &message);
    }
    if let Err(response) = check_feature(req, &body.feature) {
        return response;
    }
    let result = match request_sort(req.ctx, &body.feature, Trigger::SortNow) {
        Requested::Started => "started",
        Requested::Queued => "queued",
        Requested::Ignored => "ignored",
        Requested::Refused(reason) => return ApiResponse::error(409, "refused", &reason),
    };
    ApiResponse::json(200, &json!({ "result": result }))
}

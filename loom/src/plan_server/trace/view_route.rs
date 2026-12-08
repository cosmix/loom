//! `GET /api/trace/<feature>`: the feature's `TraceView`. Opening the page also asks for a sort
//! of its findings.

use super::status_route::check_feature;
use crate::plan_server::findings_sort::{request_sort, Trigger};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::trace::TraceView;
use crate::planning::kinds::is_feature_name;

/// The route prefix; the feature name follows.
pub const PREFIX: &str = "/api/trace/";

pub fn trace_route(req: &ApiRequest<'_>) -> ApiResponse {
    let name = req.head.path.strip_prefix(PREFIX).unwrap_or_default();
    let view = is_feature_name(name)
        .then(|| {
            let project = req.ctx.project();
            project
                .feature(name)
                .map(|feature| TraceView::from(&feature.trace))
        })
        .flatten();
    match view {
        Some(mut view) => {
            attach_sort(req, name, &mut view);
            ApiResponse::json(200, &view)
        }
        None => ApiResponse::error(404, "not_found", "no such feature"),
    }
}

/// A load by a reader who may triage asks for a sort, so nobody else's page view starts a
/// session. Every reader sees where the sort stands.
fn attach_sort(req: &ApiRequest<'_>, feature: &str, view: &mut TraceView) {
    if check_feature(req, feature).is_ok() {
        request_sort(req.ctx, feature, Trigger::TraceLoad);
    }
    if let Some(queue) = req.ctx.services().sort_queue() {
        view.findings_sort = queue.state(feature).into();
    }
}

use std::collections::HashSet;

use serde::Deserialize;

use super::status_route::{apply_status, check_feature, status_of, update_ledger};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::trace::FindingStatusView;

/// Most findings one request may change.
pub(super) const MAX_STATUS_IDS: usize = 200;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusManyRequest {
    feature: String,
    ids: Vec<String>,
    hash: String,
    status: FindingStatusView,
}

pub fn status_many_route(req: &ApiRequest<'_>) -> ApiResponse {
    let body: StatusManyRequest = match req.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    if let Err(response) = check_feature(req, &body.feature) {
        return response;
    }
    if let Err(response) = check_ids(&body.ids) {
        return response;
    }
    let status = match status_of(&body.status) {
        Ok(status) => status,
        Err(message) => return ApiResponse::error(400, "bad_request", message),
    };
    update_ledger(req, &body.feature, &body.hash, |text| {
        apply_status(req, text, &body.ids, &status)
    })
}

/// Refuse an id list that is empty, longer than [`MAX_STATUS_IDS`] or repeats an id.
pub(super) fn check_ids(ids: &[String]) -> Result<(), ApiResponse> {
    if ids.is_empty() || ids.len() > MAX_STATUS_IDS {
        return Err(ApiResponse::error(
            400,
            "bad_request",
            &format!("ids must contain 1 to {MAX_STATUS_IDS} entries"),
        ));
    }
    if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
        return Err(ApiResponse::error(
            400,
            "bad_request",
            "ids must not contain duplicates",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn test_status_many_route_requires_triage_permission() {
    use crate::fs::docs_root::DocsRoot;
    use crate::plan_server::hosted::access::FeatureRole;
    use crate::plan_server::tests::support::{json_body, post_as, serve_hosted_with, skip, status};
    use crate::planning::findings::ledger_path;
    use crate::planning::sections::normalized_hash;

    if skip("test_status_many_route_requires_triage_permission") {
        return;
    }
    let server = serve_hosted_with("ada", &[("bo", FeatureRole::Editor)]);
    let ledger = server
        .ctx
        .root()
        .join(ledger_path("alpha", &DocsRoot::default()));
    std::fs::create_dir_all(ledger.parent().expect("ledger directory"))
        .expect("make ledger directory");
    let text = "# Findings\n\n## F-1 Flag\n\nStatus: open\n\nRename the flag.\n";
    std::fs::write(&ledger, text).expect("write ledger");
    // The save only edits a discovered document, so the project reloads with the ledger in it.
    let root = server.ctx.root().to_path_buf();
    *server.ctx.project_mut() = crate::planning::project::Project::load(&root).expect("load");
    let body = serde_json::json!({
        "feature": "alpha", "ids": ["F-1"], "hash": normalized_hash(text),
        "status": {"kind": "dropped", "detail": "noise"}
    });
    let post = |person| {
        post_as(
            &server,
            person,
            "/api/findings/status-many",
            "application/json",
            &body.to_string(),
        )
    };
    let viewer = post("carol");
    let after_viewer = std::fs::read_to_string(&ledger).expect("read ledger");
    let editor = post("bo");
    server.stop().expect("stop hosted planner");
    assert_eq!(status(&viewer), 403, "{viewer}");
    assert_eq!(json_body(&viewer)["error"], "forbidden_role");
    assert!(!viewer.contains("Rename the flag."));
    assert_eq!(
        after_viewer, text,
        "a refused viewer leaves the ledger alone"
    );
    assert_eq!(status(&editor), 200, "{editor}");
}

use std::collections::HashSet;

use serde::Deserialize;

use super::status_route::{check_feature, status_of, update_ledger};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::trace::FindingStatusView;
use crate::planning::findings::set_status;

/// Most findings one request may change.
const MAX_IDS: usize = 200;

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
    if body.ids.is_empty() || body.ids.len() > MAX_IDS {
        return ApiResponse::error(
            400,
            "bad_request",
            &format!("ids must contain 1 to {MAX_IDS} entries"),
        );
    }
    if body.ids.iter().collect::<HashSet<_>>().len() != body.ids.len() {
        return ApiResponse::error(400, "bad_request", "ids must not contain duplicates");
    }
    let status = match status_of(&body.status) {
        Ok(status) => status,
        Err(message) => return ApiResponse::error(400, "bad_request", message),
    };
    update_ledger(req, &body.feature, &body.hash, |text| {
        let mut text = text.to_owned();
        for id in &body.ids {
            text = set_status(&text, id, &status)
                .map_err(|_| format!("the ledger has no such finding: {id}"))?;
        }
        Ok(text)
    })
}

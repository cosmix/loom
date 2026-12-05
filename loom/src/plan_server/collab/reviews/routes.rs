use std::path::Path;

use crate::plan_server::collab::commits;
use crate::plan_server::hosted::access::{
    denied_response, AccessDenied, Action, RouteAccess, TargetFrom,
};
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};

use super::{candidates, panel};

#[path = "routes_settle.rs"]
mod settlement;
#[path = "routes_write.rs"]
mod write;

#[cfg(test)]
#[path = "routes_tests.rs"]
mod tests;

pub fn routes() -> Vec<RouteSpec> {
    let feature = |action| RouteAccess::Feature {
        action,
        from: TargetFrom::Query("feature"),
    };
    let get = |path, access, handler| RouteSpec {
        method: Method::Get,
        path,
        body: BodyKind::None,
        role: Role::Viewer,
        access,
        handler,
    };
    let post = |path, handler| RouteSpec {
        method: Method::Post,
        path,
        body: BodyKind::JsonUpTo { max: 64 * 1024 },
        role: Role::Viewer,
        access: RouteAccess::Handler,
        handler,
    };
    let mut routes = vec![
        get("/api/reviews", feature(Action::ReadComments), read_panel),
        get(
            "/api/reviews/candidates",
            feature(Action::RequestReview),
            read_candidates,
        ),
        get(
            "/api/reviews/snapshot",
            RouteAccess::Handler,
            settlement::read_snapshot,
        ),
        get(
            "/api/reviews/settle-preview",
            feature(Action::MarkSettled),
            settlement::preview,
        ),
        post("/api/reviews/request", write::request),
        post("/api/reviews/withdraw", write::withdraw),
        post("/api/reviews/answer", write::answer),
    ];
    routes.extend(commits::routes());
    routes
}

fn read_panel(req: &ApiRequest<'_>) -> ApiResponse {
    let read = || {
        let person = signed_in(req)?;
        let path = doc_query(req)?;
        let doc = panel::ReviewDocument::load(req.ctx, path).map_err(|_| not_found())?;
        check_feature(req, person, doc.feature(), path)?;
        let view = panel::panel(req.ctx, person, &doc).map_err(internal)?;
        Ok(ApiResponse::json(200, &view))
    };
    read().unwrap_or_else(|response| response)
}

fn read_candidates(req: &ApiRequest<'_>) -> ApiResponse {
    let read = || {
        let person = signed_in(req)?;
        let feature = req.query.get("feature").ok_or_else(not_found)?;
        let query = req.query.get("q").unwrap_or_default();
        if query.chars().count() > 256 {
            return Err(ApiResponse::error(
                400,
                "bad_request",
                "The reviewer search is too long.",
            ));
        }
        let candidates =
            candidates::candidates(req.ctx, person, feature, query).map_err(internal)?;
        Ok(ApiResponse::json(
            200,
            &serde_json::json!({ "candidates": candidates }),
        ))
    };
    read().unwrap_or_else(|response| response)
}

fn doc_query<'a>(req: &'a ApiRequest<'_>) -> Result<&'a str, ApiResponse> {
    req.query
        .get("doc")
        .ok_or_else(|| ApiResponse::error(400, "bad_request", "A document path is required."))
}

fn check_feature(
    req: &ApiRequest<'_>,
    person: &Person,
    feature: &str,
    path: &str,
) -> Result<(), ApiResponse> {
    if req.query.get("feature") != Some(feature) || !can_read(req, person, feature, path) {
        return Err(not_found());
    }
    Ok(())
}

fn can_read(req: &ApiRequest<'_>, person: &Person, feature: &str, path: &str) -> bool {
    let visible = req.ctx.access().visible(person);
    visible.feature(feature) && visible.doc(Path::new(path))
}

fn signed_in<'a>(req: &'a ApiRequest<'_>) -> Result<&'a Person, ApiResponse> {
    if !req.ctx.is_hosted() {
        return Err(not_found());
    }
    req.person
        .as_deref()
        .ok_or_else(|| ApiResponse::error(401, "not_signed_in", "You are not signed in."))
}

fn not_found() -> ApiResponse {
    denied_response(&AccessDenied::NotFound)
}

fn internal(error: anyhow::Error) -> ApiResponse {
    tracing::warn!(%error, "Review route failed");
    ApiResponse::error(
        500,
        "internal",
        "The review operation could not be completed.",
    )
}

fn valid_version(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

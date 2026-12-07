//! Server status and caller identity routes.

use chrono::Utc;
use serde::Deserialize;

use super::context::PlanContext;
use super::hosted::access::RouteAccess;
use super::hosted::identity::open::nickname_person;
use super::records::people;
use super::request::{ApiRequest, ApiResponse};
use super::routes::{BodyKind, Method, Role, RouteSpec};

#[cfg(test)]
mod tests;

pub fn routes() -> Vec<RouteSpec> {
    vec![
        RouteSpec {
            method: Method::Get,
            path: "/api/server",
            body: BodyKind::None,
            role: Role::Viewer,
            access: RouteAccess::Open,
            handler: server,
        },
        RouteSpec {
            method: Method::Get,
            path: "/api/me",
            body: BodyKind::None,
            role: Role::Viewer,
            access: RouteAccess::Open,
            handler: me,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/nickname",
            body: BodyKind::Json,
            role: Role::Viewer,
            access: RouteAccess::Open,
            handler: nickname,
        },
    ]
}

/// Read the live scheduler setting for a server status snapshot.
pub(super) fn summaries_auto(ctx: &PlanContext) -> bool {
    ctx.services()
        .rebuilds()
        .is_none_or(|rebuilds| rebuilds.auto_enabled())
}

fn server(req: &ApiRequest<'_>) -> ApiResponse {
    let info = req.ctx.server_info(
        req.browser,
        req.public_id,
        req.person.as_deref(),
        req.sign_out_url.as_deref(),
    );
    ApiResponse::json(200, &info)
}

fn me(req: &ApiRequest<'_>) -> ApiResponse {
    let info = req.ctx.server_info(
        req.browser,
        req.public_id,
        req.person.as_deref(),
        req.sign_out_url.as_deref(),
    );
    ApiResponse::json(200, &info.you)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nickname {
    nickname: String,
}

fn nickname(req: &ApiRequest<'_>) -> ApiResponse {
    let Some(hosted) = req.ctx.hosted().filter(|h| h.config.provider.is_none()) else {
        return ApiResponse::error(404, "not_found", "no such API route");
    };
    let Some(visitor) = req.person.as_deref() else {
        return ApiResponse::error(
            500,
            "internal",
            "the planner could not identify this visitor",
        );
    };
    if let Err(reason) = req.ctx.refuse_if_stopping() {
        return ApiResponse::error(503, "stopping", reason);
    }
    let body: Nickname = match req.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    let person = match nickname_person(&visitor.id, &body.nickname) {
        Ok(person) => person,
        Err(reason) => return ApiResponse::error(400, "bad_nickname", reason),
    };
    match people::upsert_person(&hosted.records, &person, Utc::now()) {
        Ok(true) => people::new_person_seen(req.ctx, &person),
        Ok(false) => {}
        Err(error) => {
            tracing::warn!("could not save open planner nickname: {error:#}");
            return ApiResponse::error(500, "internal", "the nickname could not be saved");
        }
    }
    // The person's open sockets were admitted with the profile they had then.
    super::live::profile_changed(req.ctx, &person);
    super::collab::rooms::room::profile_changed(req.ctx, &person);
    let info = req.ctx.server_info(
        req.browser,
        req.public_id,
        Some(&person),
        req.sign_out_url.as_deref(),
    );
    ApiResponse::json(200, &info.you)
}

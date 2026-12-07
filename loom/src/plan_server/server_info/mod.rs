//! Server status and caller identity routes.

use chrono::Utc;
use serde::{Deserialize, Serialize};

use super::context::PlanContext;
use super::context_hosted::Hosted;
use super::hosted::access::RouteAccess;
use super::hosted::identity::open::nickname_person;
use super::hosted::identity::Person;
use super::records::{nicknames, people};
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
            method: Method::Get,
            path: "/api/nickname",
            body: BodyKind::None,
            role: Role::Viewer,
            access: RouteAccess::Open,
            handler: nickname_check,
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

/// The open planner and the person a nickname route acts for, else the refusal.
fn open_visitor<'a>(req: &'a ApiRequest<'_>) -> Result<(&'a Hosted, &'a Person), ApiResponse> {
    let Some(hosted) = req.ctx.hosted().filter(|h| h.config.provider.is_none()) else {
        return Err(ApiResponse::error(404, "not_found", "no such API route"));
    };
    let Some(visitor) = req.person.as_deref() else {
        return Err(ApiResponse::error(
            500,
            "internal",
            "the planner could not identify this visitor",
        ));
    };
    Ok((hosted, visitor))
}

#[derive(Serialize)]
struct NicknameCheck {
    /// The name a save of the asked nickname would store now.
    name: String,
}

/// The name `?name=` would be saved as: itself, or numbered when someone else holds it. It tells
/// no more than the people list every visitor can read already.
fn nickname_check(req: &ApiRequest<'_>) -> ApiResponse {
    let (hosted, visitor) = match open_visitor(req) {
        Ok(found) => found,
        Err(response) => return response,
    };
    let wanted = req.query.get("name").unwrap_or_default();
    let person = match nickname_person(&visitor.id, wanted) {
        Ok(person) => person,
        Err(reason) => return ApiResponse::error(400, "bad_nickname", reason),
    };
    match nicknames::name_for(&hosted.records, &person.id, &person.display_name) {
        Ok(name) => ApiResponse::json(200, &NicknameCheck { name }),
        Err(error) => {
            tracing::warn!("could not check an open planner nickname: {error:#}");
            ApiResponse::error(500, "internal", "the nickname could not be checked")
        }
    }
}

fn nickname(req: &ApiRequest<'_>) -> ApiResponse {
    let (hosted, visitor) = match open_visitor(req) {
        Ok(found) => found,
        Err(response) => return response,
    };
    if let Err(reason) = req.ctx.refuse_if_stopping() {
        return ApiResponse::error(503, "stopping", reason);
    }
    let body: Nickname = match req.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    let wanted = match nickname_person(&visitor.id, &body.nickname) {
        Ok(person) => person,
        Err(reason) => return ApiResponse::error(400, "bad_nickname", reason),
    };
    // Someone else's name comes back numbered: the response carries the name stored.
    let person = match nicknames::save_nickname(&hosted.records, &wanted, Utc::now()) {
        Ok((person, true)) => {
            people::new_person_seen(req.ctx, &person);
            person
        }
        Ok((person, false)) => person,
        Err(error) => {
            tracing::warn!("could not save open planner nickname: {error:#}");
            return ApiResponse::error(500, "internal", "the nickname could not be saved");
        }
    };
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

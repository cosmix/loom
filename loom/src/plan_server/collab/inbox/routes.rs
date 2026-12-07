//! Hosted inbox and last-seen endpoints.

use chrono::Utc;
use serde::Deserialize;
use serde_json::json;

use super::{derive, read, subscriber, view};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::access::{
    denied_response, AccessDenied, Action, RouteAccess, TargetFrom,
};
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};
use crate::plan_server::wire::inbox::InboxView;

#[path = "routes_seen.rs"]
mod last_seen;
#[cfg(test)]
#[path = "routes_tests.rs"]
mod tests;

/// Most items one `/api/inbox` answer lists. Raise it with a "more" control in the popover.
const LIST_LIMIT: usize = 200;

type Answer<T = ApiResponse> = Result<T, ApiResponse>;
type Handler = fn(&ApiRequest<'_>) -> ApiResponse;

pub fn routes() -> Vec<RouteSpec> {
    let feature = RouteAccess::Feature {
        action: Action::SeeFeature,
        from: TargetFrom::Query("feature"),
    };
    let get = |path, access, handler: Handler| RouteSpec {
        method: Method::Get,
        path,
        body: BodyKind::None,
        role: Role::Viewer,
        access,
        handler,
    };
    let post = |path, access, handler: Handler| RouteSpec {
        method: Method::Post,
        path,
        body: BodyKind::JsonUpTo { max: 64 * 1024 },
        role: Role::Viewer,
        access,
        handler,
    };
    vec![
        get("/api/inbox", RouteAccess::Handler, |req| respond(list(req))),
        post("/api/inbox/read", RouteAccess::Handler, |req| {
            respond(mark(req))
        }),
        post("/api/inbox/read-all", RouteAccess::Handler, |req| {
            respond(mark_all(req))
        }),
        get("/api/seen", feature, |req| respond(last_seen::list(req))),
        post("/api/seen", RouteAccess::Handler, |req| {
            respond(last_seen::mark(req))
        }),
        post("/api/seen/all", feature, |req| {
            respond(last_seen::mark_all(req))
        }),
    ]
}

fn respond(answer: Answer) -> ApiResponse {
    answer.unwrap_or_else(|response| response)
}

fn signed_in<'a>(req: &'a ApiRequest<'_>) -> Answer<(&'a Hosted, &'a Person)> {
    let hosted = req.ctx.hosted().ok_or_else(missing)?;
    let person = req
        .person
        .as_deref()
        .ok_or_else(|| ApiResponse::error(401, "not_signed_in", "You are not signed in."))?;
    Ok((hosted, person))
}

fn missing() -> ApiResponse {
    denied_response(&AccessDenied::NotFound)
}

fn bad(message: &str) -> ApiResponse {
    ApiResponse::error(400, "bad_request", message)
}

fn internal(_: anyhow::Error) -> ApiResponse {
    ApiResponse::error(500, "internal", "Could not complete the inbox request.")
}

fn ok() -> ApiResponse {
    ApiResponse::json(200, &json!({ "ok": true }))
}

fn list(req: &ApiRequest<'_>) -> Answer {
    let (hosted, person) = signed_in(req)?;
    let mut items = derive::items_for_person(req.ctx, person, Utc::now()).map_err(internal)?;
    let summary = view::summary(req.ctx, &person.id, &items).map_err(internal)?;
    let total = u32::try_from(items.len()).unwrap_or(u32::MAX);
    // The list is newest first; the popover shows the newest items and the summary counts all.
    items.truncate(LIST_LIMIT);
    let items = view::views(req.ctx, items).map_err(internal)?;
    Ok(ApiResponse::json(
        200,
        &InboxView {
            items,
            total,
            summary,
            read_period_days: hosted.config.inbox_read_period.as_secs() / 86_400,
        },
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadBody {
    keys: Vec<String>,
    read: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyBody {}

fn mark(req: &ApiRequest<'_>) -> Answer {
    let (hosted, person) = signed_in(req)?;
    let body: ReadBody = req.json()?;
    if body.keys.len() > read::MAX_KEYS {
        return Err(bad("Too many inbox keys."));
    }
    write_read(req, hosted, person, Some(&body.keys), body.read)
}

fn mark_all(req: &ApiRequest<'_>) -> Answer {
    let (hosted, person) = signed_in(req)?;
    let _: EmptyBody = req.json()?;
    write_read(req, hosted, person, None, true)
}

fn write_read(
    req: &ApiRequest<'_>,
    hosted: &Hosted,
    person: &Person,
    keys: Option<&[String]>,
    read: bool,
) -> Answer {
    // Taken before the snapshot: writers stamp events under the records lock, so every event
    // committed after the snapshot, which these marks did not see, is later than `now`.
    let now = Utc::now();
    let items = derive::items_for_person(req.ctx, person, now).map_err(internal)?;
    hosted
        .records
        .write(|tx| read::mark_current(tx, &person.id, &items, keys, read, now))
        .map_err(internal)?;
    push_after_commit(req, None);
    Ok(ok())
}

fn push_after_commit(req: &ApiRequest<'_>, seen: Option<&str>) {
    if let Some(person) = &req.person {
        subscriber::after_commit(req.ctx, person.clone(), seen.map(str::to_owned));
    }
}

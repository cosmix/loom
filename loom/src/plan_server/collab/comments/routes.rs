//! Hosted comment endpoints. Every write resolves its owning document or record before authorization.
use std::path::Path;
use std::sync::Arc;

use crate::plan_server::collab::doc_key::doc_key;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{
    denied_response, AccessDenied, Action, FeatureRole, RouteAccess, Target, TargetFrom,
};
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::records::Records;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};
use crate::planning::paths::check_relpath_syntax;
use serde::Serialize;

use crate::plan_server::collab::comments::{
    anchor, publish_deletion, publish_thread, records, suggest, summary, threads, views,
};
#[path = "routes/create.rs"]
mod create;
#[path = "routes/mutations.rs"]
mod mutations;
#[cfg(test)]
#[path = "route_tests.rs"]
mod tests;

type Answer<T = ApiResponse> = Result<T, ApiResponse>;
type Handler = fn(&ApiRequest<'_>) -> ApiResponse;

pub fn routes() -> Vec<RouteSpec> {
    let get = |path, handler: Handler| RouteSpec {
        path,
        handler,
        method: Method::Get,
        body: BodyKind::None,
        role: Role::Viewer,
        access: RouteAccess::Feature {
            action: Action::ReadComments,
            from: TargetFrom::Query("feature"),
        },
    };
    let post = |path, handler: Handler| RouteSpec {
        path,
        handler,
        method: Method::Post,
        body: BodyKind::JsonUpTo { max: 64 * 1024 },
        role: Role::Viewer,
        access: RouteAccess::Handler,
    };
    vec![
        get("/api/comments", |r| handle(r, list)),
        get("/api/comments/summary", |r| handle(r, read_summary)),
        post("/api/comments/thread", |r| handle(r, create::start)),
        post("/api/comments/reply", |r| handle(r, create::reply)),
        post("/api/comments/edit", |r| handle(r, mutations::edit)),
        post("/api/comments/delete", |r| handle(r, mutations::delete)),
        post("/api/comments/resolve", |r| handle(r, mutations::resolve)),
        post("/api/comments/reopen", |r| handle(r, mutations::reopen)),
        post("/api/comments/suggestion/accept", |r| {
            handle(r, mutations::accept)
        }),
        post("/api/comments/suggestion/reject", |r| {
            handle(r, mutations::reject)
        }),
    ]
}

struct Session<'a> {
    ctx: &'a PlanContext,
    person: &'a Person,
    db: Arc<Records>,
}

fn handle(
    req: &ApiRequest<'_>,
    handler: fn(&ApiRequest<'_>, &Session<'_>) -> Answer,
) -> ApiResponse {
    let Some(db) = Records::of(req.ctx) else {
        return missing();
    };
    let Some(person) = req.person.as_deref() else {
        return ApiResponse::error(401, "not_signed_in", "You are not signed in.");
    };
    handler(
        req,
        &Session {
            ctx: req.ctx,
            person,
            db,
        },
    )
    .unwrap_or_else(|e| e)
}

fn missing() -> ApiResponse {
    denied_response(&AccessDenied::NotFound)
}

fn bad(message: &str) -> ApiResponse {
    ApiResponse::error(400, "bad_request", message)
}

fn failure(error: anyhow::Error) -> ApiResponse {
    if error.chain().any(|e| {
        matches!(
            e.to_string().as_str(),
            "No feature here." | "No summary here."
        )
    }) {
        return missing();
    }
    let message = error.root_cause().to_string();
    match message.as_str() {
        "A comment needs text."
        | "A comment holds at most 10,000 characters."
        | "Select a passage first."
        | "invalid selection start"
        | "invalid selection end"
        | "The selected passage changed."
        | "A suggestion needs one passage."
        | "Comment deleted"
        | "Passage removed."
        | "This plan is locked."
        | "Suggestion already answered."
        | "Suggestion acceptance in progress." => bad(&message),
        crate::plan_session::scope::writes::ROLE_TOO_LOW => {
            denied_response(&AccessDenied::RoleTooLow {
                needed: FeatureRole::Commenter,
            })
        }
        _ => ApiResponse::error(500, "internal", "Could not complete the comment request."),
    }
}

fn ok(value: &impl Serialize) -> Answer {
    Ok(ApiResponse::json(200, value))
}

fn id(value: &str) -> Answer<&str> {
    if value.is_empty() || value.len() > 128 {
        return Err(missing());
    }
    Ok(value)
}

fn feature_of_doc(ctx: &PlanContext, path: &str) -> Answer<String> {
    let root = ctx.docs_root().map_err(|_| missing())?;
    let rel = check_relpath_syntax(
        path.strip_prefix(&root.prefix()).ok_or_else(missing)?,
        &root,
    )
    .map_err(|_| missing())?;
    let project = ctx.project();
    let doc = project.tree.get(&rel).ok_or_else(missing)?;
    match Target::of_doc(&doc.path, &root) {
        Target::Feature(feature) => Ok(feature),
        Target::Standalone => Ok(String::new()),
        Target::ProjectWide => Err(denied_response(&AccessDenied::ReadOnlyDocument)),
    }
}

impl Session<'_> {
    fn require(&self, feature: &str, action: Action, own: bool) -> Answer<FeatureRole> {
        let access = self.ctx.access();
        if feature.is_empty() {
            access
                .require(self.person, &Target::Standalone, action, own)
                .map_err(|why| denied_response(&why))?;
            // A standalone write passes the check only for a level holder or an open planner.
            return Ok(FeatureRole::Owner);
        }
        access
            .require_for_id(self.person, Some(feature), action, own)
            .map_err(|why| denied_response(&why))?;
        if !access.visible(self.person).feature(feature) {
            return Err(missing());
        }
        access.role_of(self.person, feature).ok_or_else(missing)
    }

    fn thread(&self, value: &str) -> Answer<records::ThreadRow> {
        let value = id(value)?;
        self.db
            .read(|c| records::thread(c, value))
            .map_err(failure)?
            .ok_or_else(missing)
    }

    fn view(&self, thread: &str) -> Answer {
        let thread = views::thread_view(self.ctx, thread).map_err(failure)?;
        ok(&serde_json::json!({ "thread": thread }))
    }

    fn publish(&self, thread: &str) -> Answer {
        publish_thread(self.ctx, thread, Some(&self.person.id));
        self.view(thread)
    }
}

fn flag(req: &ApiRequest<'_>, name: &str) -> Answer<bool> {
    match req.query.get(name) {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        _ => Err(bad("Expected a boolean filter.")),
    }
}

fn list(req: &ApiRequest<'_>, s: &Session<'_>) -> Answer {
    let feature = req.query.get("feature").ok_or_else(missing)?;
    s.require(feature, Action::ReadComments, false)?;
    let doc = req.query.get("doc");
    if let Some(path) = doc {
        if feature_of_doc(s.ctx, path)? != feature {
            return Err(missing());
        }
    } else if feature.is_empty() {
        return Err(missing());
    }
    let key = doc.map(|path| doc_key(Path::new(path)));
    let filter = views::ThreadFilter {
        doc_key: key.as_deref(),
        state: req
            .query
            .get("state")
            .map(records::ThreadState::parse)
            .transpose()
            .map_err(|_| bad("Expected open or resolved."))?,
        mine: flag(req, "mine")?.then_some(&s.person.id),
        mentions: flag(req, "mentions")?.then_some(&s.person.id),
    };
    let threads = views::list(s.ctx, feature, &filter).map_err(failure)?;
    let counts = s.db.read(|c| views::counts(c, feature)).map_err(failure)?;
    ok(&serde_json::json!({ "threads": threads, "counts": counts }))
}

fn read_summary(req: &ApiRequest<'_>, s: &Session<'_>) -> Answer {
    let feature = req.query.get("feature").ok_or_else(missing)?;
    s.require(feature, Action::ReadComments, false)?;
    let key = req.query.get("summary").ok_or_else(missing)?;
    ok(&summary::read(s.ctx, s.person, feature, key).map_err(failure)?)
}

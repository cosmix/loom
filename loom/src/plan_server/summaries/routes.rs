//! The `/api/summaries/...` routes.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use serde::Deserialize;

use super::rebuilds::{Rebuilds, ReleaseRefused};
use super::scheduler::{AnswerRefused, AnswerRight};
use super::AUTO_KEY;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::frames::filter_for;
use crate::plan_server::hosted::access::{
    denied_response, AccessDenied, Action, RouteAccess, Target,
};
use crate::plan_server::lifecycle::{line, safe};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};
use crate::plan_server::wire::message::PlanMessage;
use crate::planning::kinds::vision_path;
use crate::planning::summary::cost::Trigger;
use crate::planning::summary::store::{expected_ids, source_of, validate_id};
use crate::user_config::{self, ConfigScope, ConfigValue};

const PROJECT_CONFIG: &str = ".loom/work/config.toml";

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_installed;

#[derive(Deserialize)]
struct Ids {
    ids: Vec<String>,
}

#[derive(Deserialize)]
struct Answer {
    question: String,
    rebuild: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Auto {
    enabled: bool,
}

/// Summary panel reads, automatic budget, rebuild, terminal-claim release and approval actions.
pub fn routes() -> Vec<RouteSpec> {
    vec![
        RouteSpec {
            method: Method::Get,
            path: "/api/summaries/panel",
            body: BodyKind::None,
            role: Role::Viewer,
            access: RouteAccess::Handler,
            handler: panel,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/summaries/rebuild",
            body: BodyKind::Json,
            role: Role::Viewer,
            access: RouteAccess::Handler,
            handler: rebuild,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/summaries/auto",
            body: BodyKind::Json,
            role: Role::Viewer,
            access: RouteAccess::SoloOnly,
            handler: auto,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/summaries/release",
            body: BodyKind::Json,
            role: Role::Viewer,
            access: RouteAccess::Handler,
            handler: release,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/summaries/answer",
            body: BodyKind::Json,
            role: Role::Viewer,
            access: RouteAccess::Handler,
            handler: answer,
        },
    ]
}

fn state(req: &ApiRequest<'_>) -> Result<Arc<Rebuilds>, ApiResponse> {
    req.ctx
        .services()
        .rebuilds()
        .ok_or_else(|| ApiResponse::error(500, "internal", "summary rebuilds are unavailable"))
}

fn writable(req: &ApiRequest<'_>) -> Result<(Arc<Rebuilds>, AnswerRight), ApiResponse> {
    let rebuilds = state(req)?;
    let right = write_right(req, rebuilds.panel().read_only.as_deref())?;
    Ok((rebuilds, right))
}

fn write_right(req: &ApiRequest<'_>, read_only: Option<&str>) -> Result<AnswerRight, ApiResponse> {
    if let Some(reason) = read_only {
        return Err(ApiResponse::error(409, "read_only", &safe(reason)));
    }
    // In solo, use the lease's current right without taking authoring.
    let right = if req.ctx.acts_as_holder(req.browser) {
        AnswerRight::Holder
    } else if req.ctx.authoring().holder().is_none() {
        AnswerRight::FreeAuthoring
    } else {
        AnswerRight::NotAllowed
    };
    if right == AnswerRight::NotAllowed {
        return Err(ApiResponse::error(
            403,
            "not_allowed",
            "another browser holds authoring",
        ));
    }
    Ok(right)
}

/// The body's ids, at most 64, each a well-formed summary id.
fn well_formed_ids(req: &ApiRequest<'_>) -> Result<Vec<String>, ApiResponse> {
    let body: Ids = req.json()?;
    if body.ids.len() > 64 {
        return Err(ApiResponse::error(
            400,
            "too_many_ids",
            "at most 64 summary ids are allowed",
        ));
    }
    if let Some(id) = body.ids.iter().find(|id| validate_id(id).is_err()) {
        return Err(ApiResponse::error(
            400,
            "bad_id",
            &format!("invalid summary id: {}", safe(id)),
        ));
    }
    Ok(body.ids)
}

/// [`well_formed_ids`], each also an expected summary id.
fn expected_request_ids(req: &ApiRequest<'_>) -> Result<Vec<String>, ApiResponse> {
    let ids = well_formed_ids(req)?;
    let expected = expected_ids(&req.ctx.project());
    if let Some(id) = ids.iter().find(|id| !expected.contains(id)) {
        return Err(ApiResponse::error(
            400,
            "unknown_id",
            &format!("unknown summary id: {}", safe(id)),
        ));
    }
    Ok(ids)
}

fn target_of(ctx: &PlanContext, id: &str) -> Option<Target> {
    let project = ctx.project();
    if let Some(feature) = id
        .strip_prefix("overview/")
        .and_then(|id| id.strip_suffix("/product"))
    {
        project
            .tree
            .get(&vision_path(feature, &project.tree.docs_root))?;
        return Some(Target::Feature(feature.to_owned()));
    }
    source_of(&project, id)
        .as_deref()
        .map(|path| Target::of_doc(path, &project.tree.docs_root))
}

fn require_edits(req: &ApiRequest<'_>, ids: &[String]) -> Result<(), ApiResponse> {
    let Some(person) = req.person.as_deref() else {
        return Ok(());
    };
    let access = req.ctx.access();
    for id in ids {
        let target =
            target_of(req.ctx, id).ok_or_else(|| denied_response(&AccessDenied::NotFound))?;
        access
            .require(person, &target, Action::EditDocuments, false)
            .map_err(|denied| denied_response(&denied))?;
    }
    Ok(())
}

fn writable_ids(
    req: &ApiRequest<'_>,
    solo_ids: fn(&ApiRequest<'_>) -> Result<Vec<String>, ApiResponse>,
) -> Result<(Arc<Rebuilds>, Vec<String>), ApiResponse> {
    if req.person.is_some() {
        let ids = well_formed_ids(req)?;
        require_edits(req, &ids)?;
        Ok((writable(req)?.0, ids))
    } else {
        Ok((writable(req)?.0, solo_ids(req)?))
    }
}

fn panel_response(req: &ApiRequest<'_>, rebuilds: &Rebuilds, status: u16) -> ApiResponse {
    let panel = rebuilds.panel();
    let Some(person) = req.person.as_deref() else {
        return ApiResponse::json(status, &panel);
    };
    let visible = req.ctx.access().visible(person);
    let message = PlanMessage::SummaryPanel(Box::new(panel));
    match filter_for(req.ctx, &visible, person, &message) {
        Some(PlanMessage::SummaryPanel(panel)) => ApiResponse::json(status, &panel),
        _ => ApiResponse::error(500, "internal", "summary panel is unavailable"),
    }
}

fn panel(req: &ApiRequest<'_>) -> ApiResponse {
    match state(req) {
        Ok(rebuilds) => panel_response(req, &rebuilds, 200),
        Err(response) => response,
    }
}

fn rebuild(req: &ApiRequest<'_>) -> ApiResponse {
    let (rebuilds, ids) = match writable_ids(req, expected_request_ids) {
        Ok(allowed) => allowed,
        Err(response) => return response,
    };
    rebuilds.enqueue(ids, Trigger::Button);
    panel_response(req, &rebuilds, 202)
}

fn auto(req: &ApiRequest<'_>) -> ApiResponse {
    let (rebuilds, right) = match writable(req) {
        Ok(allowed) => allowed,
        Err(response) => return response,
    };
    if right != AnswerRight::Holder {
        return ApiResponse::error(
            403,
            "not_allowed",
            "only the authoring holder changes this setting",
        );
    }
    let body: Auto = match req.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    // Keep concurrent saves and their scheduler updates in the same order.
    static AUTO_UPDATE: Mutex<()> = Mutex::new(());
    let _update = AUTO_UPDATE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Err(error) = save_auto(req.ctx.root(), body.enabled) {
        let reason = safe(&format!("{error:#}"));
        line(&format!("summaries: could not save {AUTO_KEY}: {reason}"));
        return ApiResponse::error(500, "config_write", "could not save the summaries setting");
    }
    rebuilds.set_auto(body.enabled);
    ApiResponse::json(200, &rebuilds.panel())
}

fn save_auto(root: &Path, enabled: bool) -> anyhow::Result<()> {
    let spec = user_config::keys::spec(AUTO_KEY)?;
    let scope = if user_config::source_of(root, spec) == Some(ConfigScope::Project)
        || root.join(PROJECT_CONFIG).exists()
    {
        ConfigScope::Project
    } else {
        ConfigScope::User
    };
    user_config::set_scoped(root, scope, spec, &ConfigValue::Bool(enabled))
}

fn release(req: &ApiRequest<'_>) -> ApiResponse {
    // Solo may also release claims on summaries whose documents have been removed.
    let (rebuilds, ids) = match writable_ids(req, well_formed_ids) {
        Ok(allowed) => allowed,
        Err(response) => return response,
    };
    match rebuilds.release_terminal_claims(&ids) {
        Ok(()) => panel_response(req, &rebuilds, 200),
        Err(ReleaseRefused::NotTerminal(id)) => ApiResponse::error(
            409,
            "not_terminal",
            &format!("no terminal claim for {}", safe(&id)),
        ),
        Err(ReleaseRefused::Failed(why)) => {
            // The chain can name the absolute runtime directory; it goes to the terminal only.
            line(&format!(
                "summaries: cannot release the terminal claims: {}",
                safe(&why)
            ));
            ApiResponse::error(500, "internal", "the claims could not be released")
        }
    }
}

fn answer(req: &ApiRequest<'_>) -> ApiResponse {
    let (rebuilds, right, body) = match answer_request(req) {
        Ok(allowed) => allowed,
        Err(response) => return response,
    };
    match rebuilds.answer(&body.question, body.rebuild, right) {
        Ok(()) => panel_response(req, &rebuilds, 200),
        Err(AnswerRefused::NotAllowed) => {
            ApiResponse::error(403, "not_allowed", "another browser holds authoring")
        }
        Err(AnswerRefused::NoSuchQuestion) => no_such_question(),
    }
}

fn answer_request(
    req: &ApiRequest<'_>,
) -> Result<(Arc<Rebuilds>, AnswerRight, Answer), ApiResponse> {
    let rebuilds = state(req)?;
    let panel = rebuilds.panel();
    if req.person.is_some() {
        let body: Answer = req.json()?;
        let question = panel
            .question
            .as_ref()
            .filter(|question| question.id == body.question)
            .ok_or_else(no_such_question)?;
        require_edits(req, &question.ids)?;
        let right = write_right(req, panel.read_only.as_deref())?;
        return Ok((rebuilds, right, body));
    }
    let right = write_right(req, panel.read_only.as_deref())?;
    Ok((rebuilds, right, req.json()?))
}

fn no_such_question() -> ApiResponse {
    ApiResponse::error(404, "no_such_question", "no such question is open")
}

#[cfg(test)]
#[test]
fn test_summary_writes_require_permission_for_every_id() {
    use crate::plan_server::hosted::access::FeatureRole;
    use crate::plan_server::tests::support::{json_body, post_as, serve_hosted_with, skip, status};

    if skip("test_summary_writes_require_permission_for_every_id") {
        return;
    }
    let server = serve_hosted_with("ada", &[("bo", FeatureRole::Editor)]);
    let lower = serde_json::json!({"feature": "beta", "who": "bo", "role": "viewer"});
    let post = |path, body: &serde_json::Value, person| {
        post_as(&server, person, path, "application/json", &body.to_string())
    };
    let lowered = post("/api/roles/set", &lower, "ada");
    let mixed = serde_json::json!({"ids": ["overview/alpha/product", "overview/beta/product"]});
    let unknown = serde_json::json!({"ids": ["overview/unknown/product"]});
    let responses = ["/api/summaries/rebuild", "/api/summaries/release"]
        .map(|path| (path, post(path, &mixed, "bo"), post(path, &unknown, "ada")));
    server.stop().expect("stop hosted planner");
    assert_eq!(status(&lowered), 200, "{lowered}");
    for (path, denied, absent) in responses {
        assert_eq!(status(&denied), 403, "{path}: {denied}");
        assert_eq!(json_body(&denied)["error"], "forbidden_role");
        assert_eq!(status(&absent), 404, "{path}: {absent}");
        assert_eq!(json_body(&absent)["error"], "not_found");
    }
}

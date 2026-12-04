//! The two read-only routes of the draft store.

use super::{get_matching, stored, views, written, Draft};
use crate::plan_server::hosted::access::RouteAccess;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};
use crate::plan_server::wire::kickoff::{KickoffDraftDetail, KickoffDraftList};

const PATH: &str = "/api/kickoffs";
const DETAIL_PREFIX: &str = "/api/kickoffs/";

/// The listing and one draft's detail.
pub fn routes() -> Vec<RouteSpec> {
    let route = |path: &'static str, handler: fn(&ApiRequest<'_>) -> ApiResponse| RouteSpec {
        method: Method::Get,
        path,
        body: BodyKind::None,
        role: Role::Viewer,
        access: RouteAccess::Handler,
        handler,
    };
    // A path ending in `/` is a prefix, which makes the second route the one-draft lookup.
    vec![route(PATH, listing), route(DETAIL_PREFIX, detail)]
}

/// `GET /api/kickoffs`: the unfinished kickoffs, newest first.
fn listing(req: &ApiRequest<'_>) -> ApiResponse {
    let state = req.ctx.services().chat_state();
    let mut drafts = stored(req.ctx, state);
    drafts.retain(|draft| visible_to(req, draft));
    ApiResponse::json(
        200,
        &KickoffDraftList {
            drafts: views(req.ctx, &drafts),
        },
    )
}

/// `GET /api/kickoffs/<session>`: one draft with its shape and the user's messages.
fn detail(req: &ApiRequest<'_>) -> ApiResponse {
    let state = req.ctx.services().chat_state();
    let session = req
        .head
        .path
        .strip_prefix(DETAIL_PREFIX)
        .unwrap_or_default();
    let Some(draft) = get_matching(req.ctx, state, session, |draft| visible_to(req, draft)) else {
        return ApiResponse::error(404, "not_found", "no such kickoff draft");
    };
    let view = views(req.ctx, std::slice::from_ref(&draft)).remove(0);
    let (written, committed) = draft
        .target
        .as_deref()
        .and_then(|target| written(req.ctx.root(), target).ok())
        .map_or((Vec::new(), false), |found| (found.paths, found.committed));
    ApiResponse::json(
        200,
        &KickoffDraftDetail {
            draft: view,
            shape: draft.shape,
            messages: draft.messages,
            written,
            committed,
        },
    )
}

fn visible_to(req: &ApiRequest<'_>, draft: &Draft) -> bool {
    !req.ctx.is_hosted()
        || req
            .person
            .as_ref()
            .is_some_and(|person| draft.starter.as_ref() == Some(&person.id))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use serde_json::{json, Value};

    use super::*;
    use crate::plan_server::chat::drafts::{create, Files, Seed};
    use crate::plan_server::chat::{session_access, ChatState};
    use crate::plan_server::context::{BindInfo, PlanContext};
    use crate::plan_server::context_hosted::Hosted;
    use crate::plan_server::hosted::config::HostedConfig;
    use crate::plan_server::hosted::identity::{IdentityGate, Person, PersonId};
    use crate::plan_server::ids::{BrowserId, PublicId};
    use crate::plan_server::records::Records;
    use crate::plan_session::scope::KickoffSize;
    use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};
    use crate::web_server::http::parse_head;

    const SESSION: &str = "11111111-1111-4111-8111-111111111111";
    const LEGACY: &str = "22222222-2222-4222-8222-222222222222";
    const UNKNOWN: &str = "33333333-3333-4333-8333-333333333333";

    fn hosted_context(root: &Path) -> Arc<PlanContext> {
        let config = HostedConfig::for_tests(root.to_owned());
        let runtime = runtime_paths_under(root, root).unwrap();
        create_runtime_dir(&runtime).unwrap();
        let records = Records::open(&runtime.dir, &[]).unwrap();
        let bind = BindInfo::hosted(config.listen, &config);
        let ctx =
            PlanContext::unloaded(root.to_owned(), runtime, bind, Default::default()).unwrap();
        let hosted = Hosted {
            gate: IdentityGate::new(&config, None),
            config: Arc::new(config),
            records: Arc::new(records),
            leases: Default::default(),
        };
        assert!(ctx.hosted.set(hosted).is_ok());
        Arc::new(ctx)
    }

    fn request(ctx: &Arc<PlanContext>, actor: &str, path: &str) -> ApiResponse {
        let raw = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n");
        let head = parse_head(raw.as_bytes()).unwrap().unwrap();
        let route_path = if path.starts_with(DETAIL_PREFIX) {
            DETAIL_PREFIX
        } else {
            path
        };
        let route = routes()
            .into_iter()
            .find(|route| route.path == route_path)
            .unwrap();
        (route.handler)(&ApiRequest {
            ctx,
            person: Some(Arc::new(Person {
                id: PersonId(actor.into()),
                display_name: actor.into(),
                email: None,
                avatar: None,
                groups: vec![],
            })),
            sign_out_url: None,
            head: &head,
            browser: &BrowserId::mint().unwrap(),
            public_id: &PublicId::mint(),
            query: Default::default(),
            body: vec![],
        })
    }

    #[test]
    fn test_kickoff_reads_use_the_persisted_starter() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = hosted_context(dir.path());
        let state = ChatState::default();
        let starter = PersonId("ada".into());
        state.started_by(SESSION, starter.clone());
        let seed = || Seed {
            size: KickoffSize::Plan,
            messages: vec!["a private kickoff".into()],
            attachments: vec![],
            shape: None,
            target: None,
        };
        create(&ctx, &state, SESSION, seed()).unwrap();
        create(&ctx, &state, LEGACY, seed()).unwrap();
        let legacy_bytes = std::fs::read(Files::new(&ctx).path(LEGACY)).unwrap();
        let legacy_file: Value = serde_json::from_slice(&legacy_bytes).unwrap();
        assert!(legacy_file.get("starter").is_none());
        // The context's ChatState has no in-memory starter for either draft.
        let access = session_access(&ctx, Some(SESSION)).unwrap();
        assert_eq!(access.starter, Some(starter));
        assert!(session_access(&ctx, Some(LEGACY)).is_none());

        let path = format!("{DETAIL_PREFIX}{SESSION}");
        let own = request(&ctx, "ada", &path);
        assert_eq!(own.status, 200);
        let detail: Value = serde_json::from_slice(&own.body).unwrap();
        assert_eq!(detail["messages"], json!(["a private kickoff"]));

        let unknown = request(&ctx, "bo", &format!("{DETAIL_PREFIX}{UNKNOWN}"));
        assert_eq!(unknown.status, 404);
        assert_eq!(request(&ctx, "bo", &path), unknown);
        let legacy = format!("{DETAIL_PREFIX}{LEGACY}");
        assert_eq!(request(&ctx, "ada", &legacy), unknown);

        let listed = request(&ctx, "ada", PATH);
        assert_eq!(listed.status, 200);
        let body: Value = serde_json::from_slice(&listed.body).unwrap();
        assert_eq!(body["drafts"].as_array().unwrap().len(), 1);
        assert_eq!(body["drafts"][0]["session"], SESSION);
        assert_eq!(
            request(&ctx, "bo", PATH),
            ApiResponse::json(200, &json!({"drafts": []}))
        );
    }
}

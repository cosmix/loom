//! Read-only access to the guidance rendered for a session.

use serde::{Deserialize, Serialize};

use crate::plan_server::commands::check_session_read;
use crate::plan_server::hosted::access::{denied_response, AccessDenied, RouteAccess};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};

/// The rendered brief and launch settings shown by the session's Brief link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionBriefView {
    pub session_id: String,
    pub label: String,
    pub brief: String,
    pub model: String,
    pub effort: String,
    pub display_name: String,
}

pub fn route() -> RouteSpec {
    RouteSpec {
        method: Method::Get,
        path: "/api/session/brief",
        body: BodyKind::None,
        role: Role::Viewer,
        access: RouteAccess::Handler,
        handler: brief,
    }
}

fn brief(req: &ApiRequest<'_>) -> ApiResponse {
    let session = req.query.get("session");
    if let Err(response) = check_session_read(req, session) {
        return response;
    }
    let Some(session_id) = session else {
        return ApiResponse::error(404, "unknown_session", "unknown session");
    };
    let Some(guidance) = req.ctx.services().guidance() else {
        return ApiResponse::error(500, "internal", "session guidance is unavailable");
    };
    // Session ids are exact map keys, never filesystem paths.
    match guidance.view(session_id) {
        Some(view) => ApiResponse::json(200, &view),
        None if req.ctx.is_hosted() => denied_response(&AccessDenied::NotFound),
        None => ApiResponse::error(404, "unknown_session", "unknown session"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn session_brief_fixture_matches_serde_output() {
        let fixture = include_str!("../../../../web/src/plan/api/fixtures/session-brief.json");
        let expected: Value = serde_json::from_str(fixture).unwrap();
        let model: SessionBriefView = serde_json::from_value(expected.clone()).unwrap();

        assert_eq!(serde_json::to_value(&model).unwrap(), expected);
        assert_eq!(
            format!("{}\n", serde_json::to_string_pretty(&model).unwrap()),
            fixture
        );
    }
}

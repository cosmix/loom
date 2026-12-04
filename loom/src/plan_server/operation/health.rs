use crate::plan_server::loading::LoadState;
use crate::plan_server::request::ApiResponse;
use crate::plan_server::PlanContext;
use crate::web_server::http::RequestHead;

/// Hosted platform probes run before admission and never wait for the project to load.
pub(crate) fn answer(ctx: &PlanContext, head: &RequestHead) -> Option<ApiResponse> {
    if !ctx.is_hosted() || head.method != "GET" {
        return None;
    }
    let (status, body) = match head.path.as_str() {
        "/healthz" => (200, "ok"),
        "/readyz" if ctx.is_stopping() => (503, "stopping"),
        "/readyz" => match ctx.loading().state() {
            LoadState::Ready => (200, "ready"),
            LoadState::Loading | LoadState::Failed(_) => (503, "not ready"),
        },
        _ => return None,
    };
    Some(ApiResponse::text(status, "text/plain", body))
}

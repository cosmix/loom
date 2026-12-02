//! The two read-only routes of the draft store.

use super::{get, list, views, written, DETAIL_PREFIX};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::kickoff::{KickoffDraftDetail, KickoffDraftList};

/// `GET /api/kickoffs`: the unfinished kickoffs, newest first.
pub(super) fn listing(req: &ApiRequest<'_>) -> ApiResponse {
    let state = req.ctx.services().chat_state();
    ApiResponse::json(
        200,
        &KickoffDraftList {
            drafts: list(req.ctx, state),
        },
    )
}

/// `GET /api/kickoffs/<session>`: one draft with its shape and the user's messages.
pub(super) fn detail(req: &ApiRequest<'_>) -> ApiResponse {
    let state = req.ctx.services().chat_state();
    let session = req
        .head
        .path
        .strip_prefix(DETAIL_PREFIX)
        .unwrap_or_default();
    let Some(draft) = get(req.ctx, state, session) else {
        return ApiResponse::error(404, "not_found", "no such kickoff draft");
    };
    let view = views(req.ctx, std::slice::from_ref(&draft)).remove(0);
    // A target the grant check refuses lists nothing: the detail is still the draft's.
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

//! `POST /api/attachments`: a raw file body stored under a content-derived id.
//!
//! The gate has already refused a wrong `Content-Type` (415) and an oversized `Content-Length`
//! (413) before reading the body. The handler checks the bytes against the declared type (422),
//! cleans the display name, stores the file and answers `{id, name, media_type, bytes}`. A chat
//! command later names the file by that id and the server resolves it (`resolve_for`; hosted,
//! only for the person who uploaded it); the client never sends a path and never receives one.

mod check;
mod store;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_store;

use std::sync::Arc;

use super::chat::{running_ids, SessionAccess};
use super::collab::rooms::room_for_session;
use super::context::PlanContext;
use super::gate::media_type;
use super::hosted::access::{denied_response, AccessDenied, Action, FeatureRole, RouteAccess};
use super::hosted::identity::Person;
use super::hosted::identity::PersonId;
use super::hosted::membership::creation;
use super::request::{ApiRequest, ApiResponse};
use super::routes::{BodyKind, Method, Role, RouteSpec};
use crate::plan_session::attachments::stored::MEDIA_TYPES;
use crate::plan_session::attachments::{
    resolve, resolve_file, Attachment, AttachmentError, AttachmentInput,
};
use crate::planning::project::Project;
use crate::planning::runtime::create_runtime_dir;
use store::{resolve_owned, StoreError};

pub(crate) use store::touch;

/// The route's path.
const PATH: &str = "/api/attachments";

/// Largest upload.
const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024;

/// The upload route. The holder uploads, and so does any browser when nobody holds authoring,
/// since a fresh New work page attaches before its first message takes authoring.
pub fn routes() -> Vec<RouteSpec> {
    vec![RouteSpec {
        method: Method::Post,
        path: PATH,
        body: BodyKind::Bytes {
            max: MAX_UPLOAD_BYTES,
            types: &MEDIA_TYPES,
        },
        role: Role::HolderOrTake,
        access: RouteAccess::Handler,
        handler: upload,
    }]
}

/// Remove the files older than 30 days, once per server start.
pub fn install(ctx: &Arc<PlanContext>) {
    let swept = store::sweep(&ctx.runtime().attachments, store::now());
    tracing::info!(
        "attachments: removed {} expired files ({} could not be removed)",
        swept.removed,
        swept.failed
    );
}

fn upload(req: &ApiRequest<'_>) -> ApiResponse {
    let uploader = if req.ctx.is_hosted() {
        match check_upload_access(req) {
            Ok(person) => Some(&person.id),
            Err(why) => return denied_response(&why),
        }
    } else {
        None
    };
    let media = media_type(req.head.content_type.as_deref());
    if let Err(reason) = check::content(&media, &req.body) {
        return ApiResponse::error(422, "unprocessable", reason);
    }
    let name = check::display_name(req.query.get("name"));
    // `run` creates the runtime directory at startup; a server started without it (tests) has none.
    let runtime = req.ctx.runtime();
    let stored = create_runtime_dir(runtime)
        .map_err(StoreError::Io)
        .and_then(|()| {
            store::put(
                &runtime.dir,
                &name,
                &media,
                &req.body,
                uploader,
                store::now(),
            )
        });
    match stored {
        Ok(meta) => ApiResponse::json(200, &meta),
        Err(StoreError::Full) => ApiResponse::error(
            507,
            "store_full",
            "the attachment store is full (256 MiB); wait for older files to expire",
        ),
        Err(StoreError::Io(error)) => {
            tracing::warn!("cannot store an attachment: {error:#}");
            ApiResponse::error(500, "internal", "the file could not be stored")
        }
    }
}

/// Resolve one attachment a client named, for `person`. Hosted, a stored file resolves only for
/// the person who uploaded it: anyone else, or no person, gets the `UnknownFile` an id that was
/// never stored gets, so a foreign id's existence does not leak. Solo uploads have no uploader
/// and resolve for the one user. `project` is the caller's guard, never taken again here.
pub(super) fn resolve_for(
    ctx: &PlanContext,
    project: &Project,
    input: AttachmentInput,
    person: Option<&PersonId>,
) -> Result<Attachment, AttachmentError> {
    let files = &ctx.runtime().attachments;
    match input {
        AttachmentInput::Document(document) => resolve(project, document),
        AttachmentInput::File(file) if !ctx.is_hosted() => resolve_file(files, file),
        AttachmentInput::File(file) => match person {
            Some(person) => resolve_owned(files, file, person),
            None => Err(AttachmentError::UnknownFile(file.id)),
        },
    }
}

fn only_room_sessions(ctx: &PlanContext) -> bool {
    running_ids(ctx)
        .iter()
        .all(|id| room_for_session(ctx, id).is_some())
}

fn check_upload_access<'a>(req: &'a ApiRequest<'_>) -> Result<&'a Person, AccessDenied> {
    let person = req.person.as_deref().ok_or(AccessDenied::NotFound)?;
    // A running session the person may address grants the upload. A refusal stands, except when
    // every running session is a room's (a room session is never selected without a chat id, so
    // its refusal only means no such session): the role checks below then decide, so an editor
    // uploads while Claude is in a room.
    match SessionAccess::running(req.ctx, person, Some((Action::AddressClaude, false))) {
        Ok(Some(_)) => return Ok(person),
        Err(why) if !only_room_sessions(req.ctx) => return Err(why),
        _ => {}
    }
    if creation::may_create(req.ctx, person) {
        return Ok(person);
    }
    let features = req.ctx.project().tree.feature_names();
    let access = req.ctx.access();
    let editor = features.iter().any(|name| {
        access
            .role_of(person, name)
            .is_some_and(|role| role >= FeatureRole::Editor)
    });
    editor.then_some(person).ok_or(AccessDenied::RoleTooLow {
        needed: FeatureRole::Editor,
    })
}

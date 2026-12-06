use std::path::Path;

use super::super::restore::{check_unlocked, too_large, RestoreRefusal};
use super::super::{scope_of, BlockRef, Scope, Side};
use super::{
    check_owned, checked_doc, internal, no_feature, owned_param, version_id, versions, visible,
};
use crate::plan_server::files::doc;
use crate::plan_server::files::validate::{is_plan_file, validate_plan};
use crate::plan_server::hosted::access::{denied_response, Action, Target};
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::records::people;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::history::{
    RestoreBlock, RestorePreview, RestoreReply, RestoreRequest, RunningTurn,
};
use crate::plan_server::wire::hosted::PersonView;

pub(super) fn preview(req: &ApiRequest<'_>) -> Result<RestorePreview, ApiResponse> {
    let store = versions(req.ctx).ok_or_else(no_feature)?;
    let live = req.ctx.services().live().ok_or_else(no_feature)?;
    let hosted = req.ctx.hosted().ok_or_else(no_feature)?;
    let (path, _) = checked_doc(req, &visible(req)?)?;
    let docs_root = req.ctx.docs_root_or_respond()?;
    let rel = docs_root.path().join(&path);
    let id = match owned_param(&store, &path, req, "version")? {
        Some(id) => Some(id),
        None => store.latest(&path).map_err(internal)?,
    };
    let has_errors = if let Some(id) = id.filter(|_| is_plan_file(&rel, &docs_root)) {
        check_owned(&store, &path, &id)?;
        let text = store.text_at(&path, &id).map_err(refusal)?;
        !validate_plan(req.ctx.root(), &rel, &text).valid
    } else {
        false
    };
    let viewers = live.docs.viewers(&path);
    let open_by = people::get_many(&hosted.records, &viewers)
        .map_err(internal)?
        .iter()
        .map(PersonView::from)
        .collect();
    let running_turn = store
        .running_turn(&path)
        .map(|(chat, turn)| RunningTurn { chat, turn });
    let locked = !doc::editable(&req.ctx.project(), &rel);
    Ok(RestorePreview {
        open_by,
        running_turn,
        has_errors,
        locked,
    })
}

pub(super) fn restore(req: &ApiRequest<'_>) -> Result<RestoreReply, ApiResponse> {
    if !req.ctx.is_hosted() {
        return Err(no_feature());
    }
    let RestoreRequest {
        path,
        version,
        with_errors,
        block,
    } = req.json()?;
    let docs_root = req.ctx.docs_root_or_respond()?;
    let rel = doc::checked_path(Some(&path), &docs_root)?;
    let path = Path::new(&path);
    let person = req.person.as_deref().ok_or_else(no_feature)?;
    require_restore(req, person, &rel, path)?;
    check_unlocked(&req.ctx.project(), &rel).map_err(refusal)?;
    let store = versions(req.ctx).ok_or_else(no_feature)?;
    let live = req.ctx.services().live().ok_or_else(no_feature)?;
    let from = version_id(&version)?;
    let block = block.map(block_ref).transpose()?;
    let validate = |text: &str| {
        if !with_errors
            && is_plan_file(&rel, &docs_root)
            && !validate_plan(req.ctx.root(), &rel, text).valid
        {
            return Err(RestoreRefusal::InvalidPlan.into());
        }
        Ok(())
    };
    let id = store
        .restore_validated(&live.docs, &person.id, path, from, block, validate)
        .map_err(refusal)?;
    Ok(RestoreReply { version: id.0 })
}

fn require_restore(
    req: &ApiRequest<'_>,
    person: &Person,
    rel: &Path,
    path: &Path,
) -> Result<(), ApiResponse> {
    let access = req.ctx.access();
    let require = |target| {
        access
            .require(person, &target, Action::RestoreVersion, false)
            .map_err(|why| denied_response(&why))
    };
    let target = Target::of_doc(rel, &req.ctx.docs_root_or_respond()?);
    require(target.clone())?;
    let scope = scope_of(&req.ctx.project(), path);
    if let Some(Scope::Feature(feature)) = scope {
        let scoped = Target::Feature(feature);
        if scoped != target {
            require(scoped)?;
        }
    }
    Ok(())
}

fn block_ref(block: RestoreBlock) -> Result<(BlockRef, Option<String>), ApiResponse> {
    let to = if block.to == "current" {
        Side::Current
    } else {
        Side::Version(version_id(&block.to)?)
    };
    let [before_start, before_end] = block.before;
    let [after_start, after_end] = block.after;
    Ok((
        BlockRef {
            to,
            before: before_start..before_end,
            after: after_start..after_end,
        },
        block.expected,
    ))
}

fn refusal(error: anyhow::Error) -> ApiResponse {
    use RestoreRefusal::*;
    let (status, code) = match error.downcast_ref::<RestoreRefusal>() {
        Some(BadPath(_) | NoBlock) => (400, "bad_request"),
        Some(NoVersion) => (404, "not_found"),
        Some(Locked(_)) => (409, "locked"),
        Some(PassageChanged | DocumentChanged) => (409, "conflict"),
        Some(TooLarge) => (413, "too_large"),
        Some(InvalidPlan) => (422, "invalid_plan"),
        None if too_large(&error) => return refusal(TooLarge.into()),
        None => return internal(error),
    };
    ApiResponse::error(status, code, &error.to_string())
}

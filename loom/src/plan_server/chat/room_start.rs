//! Prepare a room's authoring session before the worker hands its opening to the bridge.
use std::sync::Arc;

use anyhow::{ensure, Context, Result};

use super::{guidance::validate_feature, lock, team, write_grant, SessionAccess};
use crate::plan_server::{collab::rooms::records::ChatRecord, context::PlanContext};
use crate::plan_session::bridge::{LaunchGuidance, StartRequest};
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::model::Origin;

pub(super) fn request(
    ctx: &Arc<PlanContext>,
    room: &ChatRecord,
    opening: String,
) -> Result<StartRequest> {
    ctx.refuse_claude().map_err(anyhow::Error::msg)?;
    let (ctx, room) = (ctx.clone(), room.clone());
    let offer = room.offer.as_deref();
    let extra_env = team::extra_env(offer, Some(&room.feature)).map_err(anyhow::Error::msg)?;
    Ok(StartRequest {
        kind: SessionKind::Authoring,
        feature: Some(room.feature.clone()),
        plan: room.plan.clone(),
        opening_origin: offer.is_some().then_some(Origin::Offer),
        offer: offer.map(str::to_owned),
        extra_env,
        guidance: Box::new(move |dir| prepare(&ctx, dir, room, &opening)),
    })
}

fn prepare(
    ctx: &PlanContext,
    dir: &SessionDir,
    room: ChatRecord,
    opening: &str,
) -> Result<LaunchGuidance> {
    {
        let project = ctx.project();
        validate_feature(&project, Some(&room.feature))?;
        if let Some(plan) = &room.plan {
            ensure!(
                project.tree.plan(plan).and_then(|p| p.feature.as_ref()) == Some(&room.feature),
                "No feature here."
            );
        }
    }
    let state = ctx.services().chat_state();
    let provider = state
        .guidance
        .get()
        .context("Authoring guidance unavailable.")?;
    let offer = room.offer.as_deref();
    let feature = Some(room.feature.as_str());
    let guidance = provider.authoring(ctx, dir, offer, Some(opening), feature)?;
    team::prepare_scope(ctx, dir, offer, feature, None)?;
    let id = dir
        .path()
        .file_name()
        .and_then(|id| id.to_str())
        .context("missing room session id")?;
    let access = SessionAccess {
        feature: Some(room.feature),
        plan: room.plan,
        starter: Some(room.started_by.clone()),
        room: Some(room.id),
    };
    lock(&state.session_access).insert(id.into(), access);
    write_grant::write_initial(ctx, dir, Some(&room.started_by))?;
    Ok(guidance)
}

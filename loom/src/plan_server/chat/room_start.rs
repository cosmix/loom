//! Prepare a room's authoring session before the worker hands its opening to the bridge.
use std::sync::Arc;

use anyhow::{ensure, Context, Result};

use super::dispatch::offer_and_origin;
use super::{guidance::validate_feature, lock, team, write_grant, ChatState, SessionAccess};
use crate::plan_server::{collab::rooms::records::ChatRecord, context::PlanContext};
use crate::plan_session::attachments::parse_unwrapped;
use crate::plan_session::bridge::{LaunchGuidance, StartRequest};
use crate::plan_session::kind::{SessionDir, SessionKind};

pub(super) fn request(
    ctx: &Arc<PlanContext>,
    room: &ChatRecord,
    opening: String,
) -> Result<StartRequest> {
    ctx.refuse_claude().map_err(anyhow::Error::msg)?;
    let (ctx, mut room) = (ctx.clone(), room.clone());
    let attachments = parse_unwrapped(&opening).1;
    let (offer, opening_origin) = offer_and_origin(room.offer.take(), &attachments);
    // The guidance and the scope read the offer from the room this launch holds.
    room.offer = offer;
    let offer = room.offer.as_deref();
    let extra_env = team::extra_env(offer, Some(&room.feature)).map_err(anyhow::Error::msg)?;
    Ok(StartRequest {
        kind: SessionKind::Authoring,
        feature: Some(room.feature.clone()),
        plan: room.plan.clone(),
        opening_origin,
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
    let id = dir
        .path()
        .file_name()
        .and_then(|id| id.to_str())
        .context("missing room session id")?;
    // Recorded before the guidance runs: the session is live already, and must read as a room's.
    let access = SessionAccess {
        feature: Some(room.feature.clone()),
        plan: room.plan.clone(),
        starter: Some(room.started_by.clone()),
        room: Some(room.id.clone()),
    };
    state.retain_room(id, access);
    let provider = state
        .guidance
        .get()
        .context("Authoring guidance unavailable.")?;
    let offer = room.offer.as_deref();
    let feature = Some(room.feature.as_str());
    let guidance = provider.authoring(ctx, dir, offer, Some(opening), feature)?;
    team::prepare_scope(ctx, dir, offer, feature, None)?;
    write_grant::write_initial(ctx, dir, Some(&room.started_by))?;
    Ok(guidance)
}

impl ChatState {
    /// Keep the ownership of a room's session.
    fn retain_room(&self, session: &str, access: SessionAccess) {
        lock(&self.session_access).insert(session.into(), access);
    }

    /// A room's session as a launch records it, for access tests outside the chat.
    #[cfg(test)]
    pub(in crate::plan_server) fn retain_test_room(&self, session: &str, room: &str) {
        let access = SessionAccess {
            room: Some(room.into()),
            ..SessionAccess::default()
        };
        self.retain_room(session, access);
    }
}

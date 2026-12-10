//! Browser chat commands: the holder rules and the message checks, then the bridge.
//!
//! Runs on the connection's own thread. Every command is answered with a `result` frame to
//! that connection only; texts an interrupt or an end take off the queue go back to it as
//! `queue_returned` (px-state-23).

mod outside;
mod route;

use std::sync::Arc;

pub(super) use outside::refuse_second_outside;
pub(super) use route::Control;
use route::Route;

use super::guidance::validate_plan;
use super::message::{checked, checked_against, Message};
use super::release::give_back;
use super::{controls, draft_cmd, draft_continue, kickoff_cmd, ChatState};
use crate::plan_server::authoring::{Refusal, Take};
use crate::plan_server::collab::rooms;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::ids::ConnCtx;
use crate::plan_server::wire::chat::{ChatCommand, ChatFrame, CommandResult};
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_session::attachments::{Attachment, AttachmentInput};
use crate::plan_session::bridge::{Bridge, LaunchGuidance, StartRequest};
use crate::plan_session::commands::CommandTable;
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::model::Origin;
use crate::plan_session::scope::KickoffGrant;

pub(super) const UNAVAILABLE: &str = "the chat is not available";
pub(super) const NO_CHAT: &str = "no chat is running";
const NO_MESSAGE: &str = "a chat starts with your first message";
pub(super) const CLOSING: &str = "the chat is closing";
/// A room takes posts and controls that name its chat, never its session.
pub(super) const ROOM_COMPOSER: &str = "Use the room's composer.";
const NO_SESSION: &str = "This message names no session.";

/// The queued texts to hand back to the connection, or the error it is shown.
pub(super) type Outcome = Result<Vec<String>, String>;

/// What a new chat belongs to: a feature, a standalone plan's slug, or the whole project.
#[derive(Default)]
pub(super) struct ChatOwner {
    feature: Option<String>,
    plan: Option<String>,
    /// The grant a continued kickoff holds from its first turn, for a draft whose document exists.
    pub(super) resume: Option<KickoffGrant>,
    /// Reserve this resumed feature in guidance, once the new session id is known.
    pub(super) reserve_feature: bool,
}

impl ChatOwner {
    fn of(feature: Option<String>, plan: Option<String>) -> Self {
        Self {
            feature,
            plan,
            ..Self::default()
        }
    }
}

/// Handle one chat command from `conn`.
pub fn dispatch(ctx: &Arc<PlanContext>, conn: &ConnCtx, cmd: ChatCommand) {
    let id = cmd.client_id();
    let outcome = match route::route(cmd) {
        Ok(Route::Room(cmd)) => return room(ctx, conn, id, cmd),
        Ok(Route::Session(session, control)) => {
            controls::session_control(ctx, conn, &session, control)
        }
        Ok(Route::Other(cmd)) => run(ctx, conn, cmd),
        Err(error) => Err(error),
    };
    answer(ctx, conn, id, outcome);
}

/// A post that succeeds is answered by its room frame; every other command, and a refused
/// post, by a result.
fn room(ctx: &PlanContext, conn: &ConnCtx, id: Option<String>, cmd: ChatCommand) {
    let needs_result = id.is_some() && !matches!(cmd, ChatCommand::Post { .. });
    let result = rooms::handle(ctx, conn, cmd);
    if needs_result || result.is_err() {
        answer(ctx, conn, id, result.map(|_| Vec::new()));
    }
}

pub(crate) fn refuse(ctx: &PlanContext, conn: &ConnCtx, cmd: &ChatCommand, error: String) {
    answer(ctx, conn, cmd.client_id(), Err(error));
}

fn run(ctx: &Arc<PlanContext>, conn: &ConnCtx, cmd: ChatCommand) -> Outcome {
    match cmd {
        ChatCommand::Start {
            offer,
            feature,
            plan,
            text,
            attachments,
            ..
        } => {
            let owner = ChatOwner::of(feature, plan);
            start(ctx, conn, offer, text, attachments, owner)
        }
        ChatCommand::Send {
            session,
            text,
            attachments,
            ..
        } => {
            let session = session.ok_or(NO_SESSION)?;
            send(ctx, conn, &session, &text, attachments)
        }
        ChatCommand::ConfirmKickoff {
            session,
            size,
            name,
            ..
        } => {
            let session = session.ok_or(NO_CHAT)?;
            kickoff_cmd::confirm(ctx, conn, &session, size, &name)
        }
        ChatCommand::SetAsideKickoff { session, now, .. } => {
            draft_cmd::set_aside(ctx, conn, &session, now)
        }
        ChatCommand::ContinueKickoff { session, .. } => draft_continue::resume(ctx, conn, &session),
        ChatCommand::DiscardKickoff {
            session,
            delete_files,
            ..
        } => draft_cmd::discard(ctx, conn, &session, delete_files),
        // `route` sends every other command to a room or a session.
        _ => Err(UNAVAILABLE.into()),
    }
}

fn answer(ctx: &PlanContext, conn: &ConnCtx, client_id: Option<String>, outcome: Outcome) {
    let (returned, error) = match outcome {
        Ok(texts) => (texts, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    let result = CommandResult {
        client_id,
        ok: error.is_none(),
        error,
    };
    let hub = ctx.hub();
    hub.send_to_conn(
        conn.id,
        &PlanMessage::Chat(Box::new(ChatFrame::Result(result))),
    );
    if !returned.is_empty() {
        let frame = ChatFrame::QueueReturned {
            texts: returned,
            cause: None,
        };
        hub.send_to_conn(conn.id, &PlanMessage::Chat(Box::new(frame)));
    }
}

fn start(
    ctx: &Arc<PlanContext>,
    conn: &ConnCtx,
    offer: Option<String>,
    text: Option<String>,
    inputs: Vec<AttachmentInput>,
    owner: ChatOwner,
) -> Outcome {
    // A restarting hosted planner says so whatever the frame holds.
    ctx.refuse_claude().map_err(str::to_owned)?;
    if in_a_feature(ctx, &owner) {
        return Err(ROOM_COMPOSER.into());
    }
    let typed = text.as_deref().is_some_and(|text| !text.trim().is_empty()) || !inputs.is_empty();
    if offer.is_none() && !typed {
        return Err(NO_MESSAGE.to_owned());
    }
    draft_cmd::writable(ctx)?;
    let text = text.unwrap_or_default();
    let draft = draft_cmd::StartDraft::of(offer.as_deref(), &text, &inputs);
    // No session exists yet: its command list is still loading (B-D2).
    let loading = CommandTable::loading();
    let message = typed
        .then(|| checked_against(ctx, sender(conn), &text, inputs, &loading))
        .transpose()?;
    let bridge = bridge(ctx)?;
    let state = ctx.services().chat_state();
    let _starting = state.starting();
    refuse_second_outside(ctx, &bridge)?;
    let took = take_authoring(ctx, conn)?;
    let started = launch(ctx, conn, &bridge, state, offer, message, owner);
    match &started {
        Ok(id) => draft.record(ctx, state, id),
        Err(_) => give_back(ctx, conn, &bridge, took),
    }
    started.map(|_| Vec::new())
}

/// Whether a start names a feature, or a plan that belongs to one: those chats are rooms.
fn in_a_feature(ctx: &PlanContext, owner: &ChatOwner) -> bool {
    let planned = |slug: &str| {
        let project = ctx.project();
        let plan = project.tree.plan(slug);
        plan.is_some_and(|plan| plan.feature.is_some())
    };
    owner.feature.is_some() || owner.plan.as_deref().is_some_and(planned)
}

/// The person a command's attachments resolve for; hosted, files resolve only for their uploader.
pub(super) fn sender(conn: &ConnCtx) -> Option<&PersonId> {
    conn.person.as_deref().map(|person| &person.id)
}

/// A message to the live session it names; it starts none.
fn send(
    ctx: &PlanContext,
    conn: &ConnCtx,
    session: &str,
    text: &str,
    inputs: Vec<AttachmentInput>,
) -> Outcome {
    controls::refuse_room(ctx, session)?;
    refuse_new_work(ctx)?;
    // The author types into a run's own step while the run refuses every other message.
    if !pressure_step(ctx, session) {
        ctx.refuse_claude().map_err(str::to_owned)?;
    }
    controls::live_session(ctx, session)?;
    let bridge = bridge(ctx)?;
    let message = checked(ctx, sender(conn), Some(session), text, inputs)?;
    // The session is live, so authoring taken here stays with it: nothing to give back.
    take_authoring(ctx, conn)?;
    let sent = bridge.send(session, message.formatted, message.attachments);
    if sent.is_ok() {
        draft_cmd::on_send(ctx, ctx.services().chat_state(), session, text);
    }
    sent.map(|_| Vec::new()).map_err(|error| error.to_string())
}

fn pressure_step(ctx: &PlanContext, session: &str) -> bool {
    ctx.services().bridge().is_some_and(|bridge| {
        let mut sessions = bridge.sessions().into_iter();
        sessions.any(|(id, kind, _)| id == session && matches!(kind, SessionKind::Pressure { .. }))
    })
}

/// Start an authoring chat, the provider writing its guidance into the session directory;
/// the new session's id. The write grant is refreshed once the session runs, since a role change
/// committed while the guidance ran found no running chat to update.
pub(super) fn launch(
    ctx: &Arc<PlanContext>,
    conn: &ConnCtx,
    bridge: &Bridge,
    state: &Arc<ChatState>,
    offer: Option<String>,
    message: Option<Message>,
    ChatOwner {
        feature,
        plan,
        resume,
        reserve_feature,
    }: ChatOwner,
) -> Result<String, String> {
    let provider = state.guidance.get().ok_or_else(|| UNAVAILABLE.to_owned())?;
    let attachments = message.as_ref().map_or(&[][..], |m| &m.attachments);
    let (offer, opening_origin) = offer_and_origin(offer, attachments);
    let extra_env = super::team::extra_env(offer.as_deref(), feature.as_deref())?;
    let first_message = message.map(|message| message.formatted);
    let (guide_ctx, guide_offer) = (Arc::clone(ctx), offer.clone());
    let state = Arc::clone(state);
    let person = conn.person.clone();
    let (session_feature, session_plan) = (feature.clone(), plan.clone());
    let guidance = Box::new(move |dir: &SessionDir| -> anyhow::Result<LaunchGuidance> {
        let (offer, first) = (guide_offer.as_deref(), first_message.as_deref());
        validate_plan(&guide_ctx.project(), feature.as_deref(), plan.as_deref())?;
        let guidance = provider.authoring(&guide_ctx, dir, offer, first, feature.as_deref())?;
        super::team::prepare_scope(&guide_ctx, dir, offer, feature.as_deref(), resume.as_ref())?;
        super::write_grant::write_initial(&guide_ctx, dir, person.as_deref().map(|p| &p.id))?;
        if let Some(grant) = resume.as_ref().filter(|_| reserve_feature) {
            reserve_continued_feature(&guide_ctx, dir, person.as_deref(), grant)?;
        }
        state.record_start(dir, person.as_deref(), feature, plan);
        Ok(guidance)
    });
    let id = bridge
        .start_session(StartRequest {
            kind: SessionKind::Authoring,
            guidance,
            // None for the user's own first message; `start` refuses neither.
            opening_origin,
            offer,
            feature: session_feature,
            plan: session_plan,
            extra_env,
        })
        .map_err(|error| error.to_string())?;
    super::write_grant::refresh(ctx);
    Ok(id)
}

/// The offer a new chat keeps: none beside a findings chip, which decides the chat.
pub(in crate::plan_server) fn offer_beside_chip<T>(offer: Option<T>, chip: bool) -> Option<T> {
    offer.filter(|_| !chip)
}

/// A first message with a findings chip starts the findings chat whatever offer came with it
/// (see the guidance provider), so no offer reaches the session, and the generated opening
/// shows as an offer's does.
pub(super) fn offer_and_origin(
    offer: Option<String>,
    attachments: &[Attachment],
) -> (Option<String>, Option<Origin>) {
    let findings = attachments
        .iter()
        .any(|attachment| attachment.findings.is_some());
    let offer = offer_beside_chip(offer, findings);
    let origin = (findings || offer.is_some()).then_some(Origin::Offer);
    (offer, origin)
}

fn reserve_continued_feature(
    ctx: &PlanContext,
    dir: &SessionDir,
    person: Option<&Person>,
    grant: &KickoffGrant,
) -> anyhow::Result<()> {
    use anyhow::Context;
    let id = dir
        .path()
        .file_name()
        .and_then(|id| id.to_str())
        .context("missing kickoff id")?;
    let person = person.context("missing kickoff creator")?;
    kickoff_cmd::reserve_creation(ctx, person, &grant.name, id).map_err(anyhow::Error::msg)
}

pub(super) fn refuse_new_work(ctx: &PlanContext) -> Result<(), String> {
    match ctx.is_stopping() {
        true => Err(ctx.refusal_message(&Refusal::Stopping)),
        false => Ok(()),
    }
}

/// Take authoring when free; true when this call took it.
pub(super) fn take_authoring(ctx: &PlanContext, conn: &ConnCtx) -> Result<bool, String> {
    if ctx.is_hosted() {
        ctx.refuse_claude().map_err(str::to_owned)?;
        return Ok(false);
    }
    let held = ctx.authoring().is_holder(&conn.browser);
    ctx.require_authoring(&conn.browser, Take::TakeIfFree)
        .map_err(|refusal| ctx.refusal_message(&refusal))?;
    Ok(!held)
}

pub(super) fn bridge(ctx: &PlanContext) -> Result<Arc<Bridge>, String> {
    ctx.services()
        .bridge()
        .ok_or_else(|| UNAVAILABLE.to_owned())
}

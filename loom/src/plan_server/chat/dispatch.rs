//! Browser chat commands: the holder rules and the message checks, then the bridge.
//!
//! Runs on the connection's own thread. Every command is answered with a `result` frame to
//! that connection only; texts an interrupt or an end take off the queue go back to it as
//! `queue_returned` (px-state-23).

use std::sync::Arc;

use super::guidance::{validate_feature, validate_plan};
use super::message::{checked, checked_against, Message};
use super::release::give_back;
use super::{controls, draft_cmd, draft_continue, kickoff_cmd, ChatState};
use crate::plan_server::authoring::{Refusal, Take};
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
    if ctx.is_hosted() && room_command(&cmd) {
        let needs_result = id.is_some() && !matches!(cmd, ChatCommand::Post { .. });
        let result = crate::plan_server::collab::rooms::handle(ctx, conn, cmd);
        if needs_result || result.is_err() {
            answer(ctx, conn, id, result.map(|_| Vec::new()));
        }
        return;
    }
    let outcome = run(ctx, conn, cmd);
    answer(ctx, conn, id, outcome);
}

fn room_command(cmd: &ChatCommand) -> bool {
    use ChatCommand::*;
    matches!(
        cmd,
        Open { .. }
            | Close { .. }
            | Typing { .. }
            | List { .. }
            | Post { .. }
            | Reclaim { .. }
            | Withdraw { chat: Some(_), .. }
            | Interrupt { chat: Some(_), .. }
            | End { chat: Some(_), .. }
            | Permission { chat: Some(_), .. }
            | AllowSessionFetches { chat: Some(_), .. }
    )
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
        ChatCommand::Send { .. } if ctx.is_hosted() => {
            ctx.refuse_claude().map_err(str::to_owned)?;
            Err("Use the room's composer.".into())
        }
        ChatCommand::Send {
            text, attachments, ..
        } => send(ctx, conn, &text, attachments),
        ChatCommand::ConfirmKickoff { size, name, .. } => {
            kickoff_cmd::confirm(ctx, conn, size, &name)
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
        other => controls::session_control(ctx, conn, other),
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
    if ctx.is_hosted()
        && (owner.feature.is_some()
            || owner
                .plan
                .as_deref()
                .and_then(|slug| {
                    ctx.project()
                        .tree
                        .plan(slug)
                        .and_then(|p| p.feature.clone())
                })
                .is_some())
    {
        return Err("Use the room's composer.".into());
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
    let took = take_authoring(ctx, conn)?;
    let started = launch(ctx, conn, &bridge, state, offer, message, owner);
    match &started {
        Ok(id) => draft.record(ctx, state, id),
        Err(_) => give_back(ctx, conn, &bridge, took),
    }
    started.map(|_| Vec::new())
}

/// The person a command's attachments resolve for; hosted, files resolve only for their uploader.
pub(super) fn sender(conn: &ConnCtx) -> Option<&PersonId> {
    conn.person.as_deref().map(|person| &person.id)
}

/// A send to the running chat, or the first message of a new one.
fn send(
    ctx: &Arc<PlanContext>,
    conn: &ConnCtx,
    text: &str,
    inputs: Vec<AttachmentInput>,
) -> Outcome {
    refuse_new_work(ctx)?;
    let bridge = bridge(ctx)?;
    let session = bridge.chat_session_id();
    let message = checked(ctx, sender(conn), session.as_deref(), text, inputs)?;
    let state = ctx.services().chat_state();
    // Only a send that may start the chat waits behind a start; under the lock the second
    // look sees the chat that start opened. A chat that ends after the first look refuses
    // the send, as one ending during the send does.
    let running = bridge.chat_session_id();
    let _starting = running.is_none().then(|| state.starting());
    let took = take_authoring(ctx, conn)?;
    match running.or_else(|| bridge.chat_session_id()) {
        Some(id) => {
            let sent = bridge.send(&id, message.formatted, message.attachments);
            if sent.is_ok() {
                draft_cmd::on_send(ctx, state, &id, text);
            }
            sent.map(|_| Vec::new()).map_err(|error| error.to_string())
        }
        None => {
            let owner = retained_owner(ctx, &bridge);
            let started = launch(ctx, conn, &bridge, state, None, Some(message), owner);
            if started.is_err() {
                give_back(ctx, conn, &bridge, took);
            }
            started.map(|_| Vec::new())
        }
    }
}

/// A send's fallback start replaces a chat that ended just before it, so it stays where that chat
/// was. A kickoff can name a feature it has not written yet: such an owner is dropped, since
/// refusing the message over it would lose what the user typed.
fn retained_owner(ctx: &PlanContext, bridge: &Bridge) -> ChatOwner {
    let (feature, plan) = bridge.last_chat_owner();
    let project = ctx.project();
    ChatOwner {
        feature: feature.filter(|name| validate_feature(&project, Some(name)).is_ok()),
        plan: plan.filter(|name| validate_plan(&project, None, Some(name)).is_ok()),
        ..ChatOwner::default()
    }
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
    let (state, browser) = (Arc::clone(state), conn.public_id.clone());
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
        state.record_start(dir, browser, person.as_deref(), feature, plan);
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
    remember_holder(ctx, conn);
    Ok(!held)
}

pub(super) fn remember_holder(ctx: &PlanContext, conn: &ConnCtx) {
    ctx.services().chat_state().remember_holder(&conn.browser);
}

pub(super) fn bridge(ctx: &PlanContext) -> Result<Arc<Bridge>, String> {
    ctx.services()
        .bridge()
        .ok_or_else(|| UNAVAILABLE.to_owned())
}

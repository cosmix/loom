//! Browser chat commands: the holder rules and the message checks, then the bridge.
//!
//! Runs on the connection's own thread. Every command is answered with a `result` frame to
//! that connection only; texts an interrupt or an end take off the queue go back to it as
//! `queue_returned` (px-state-23).

use std::sync::Arc;

use super::guidance::{validate_feature, validate_plan};
use super::message::{checked, checked_against, Message};
use super::release::give_back;
use super::{draft_cmd, draft_continue, fetch_cmd, kickoff_cmd, ChatState};
use crate::plan_server::authoring::{Refusal, Take};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::ids::{ConnCtx, PublicId};
use crate::plan_server::wire::chat::{ChatCommand, ChatFrame, CommandResult};
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_session::attachments::AttachmentInput;
use crate::plan_session::bridge::{
    Bridge, BridgeError, EndCause, EndMode, LaunchGuidance, StartRequest,
};
use crate::plan_session::commands::CommandTable;
use crate::plan_session::input::sanitize;
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::model::Origin;
use crate::plan_session::scope::KickoffGrant;

const UNAVAILABLE: &str = "the chat is not available";
pub(super) const NO_CHAT: &str = "no chat is running";
const NO_TURN: &str = "no turn is running";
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
    let id = client_id(&cmd);
    let outcome = run(ctx, conn, cmd);
    answer(ctx, conn, id, outcome);
}

pub(crate) fn refuse(ctx: &PlanContext, conn: &ConnCtx, cmd: &ChatCommand, error: String) {
    answer(ctx, conn, client_id(cmd), Err(error));
}

fn client_id(cmd: &ChatCommand) -> Option<String> {
    match cmd {
        ChatCommand::Start { client_id, .. }
        | ChatCommand::Send { client_id, .. }
        | ChatCommand::ConfirmKickoff { client_id, .. }
        | ChatCommand::SetAsideKickoff { client_id, .. }
        | ChatCommand::ContinueKickoff { client_id, .. }
        | ChatCommand::DiscardKickoff { client_id, .. }
        | ChatCommand::Withdraw { client_id, .. }
        | ChatCommand::Permission { client_id, .. }
        | ChatCommand::AllowSessionFetches { client_id, .. }
        | ChatCommand::AllowFetchHost { client_id, .. }
        | ChatCommand::AskFetchesAgain { client_id }
        | ChatCommand::Interrupt { client_id }
        | ChatCommand::End { client_id } => client_id.clone(),
    }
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
        ChatCommand::Withdraw { queue_id, .. } => on_chat(ctx, conn, CLOSING, |bridge, id| {
            bridge.withdraw(id, &queue_id).map(|()| Vec::new())
        }),
        ChatCommand::Permission {
            request_id,
            allow,
            note,
            ..
        } => permission(ctx, conn, &request_id, allow, note),
        ChatCommand::AllowSessionFetches { request_id, .. } => {
            fetch_cmd::allow_session(ctx, conn, &request_id)
        }
        ChatCommand::AllowFetchHost { request_id, .. } => {
            fetch_cmd::allow_host(ctx, conn, &request_id)
        }
        ChatCommand::AskFetchesAgain { .. } => fetch_cmd::ask_again(ctx, conn),
        ChatCommand::Interrupt { .. } => interrupt(ctx, conn),
        ChatCommand::End { .. } => end(ctx, conn),
    }
}

fn interrupt(ctx: &Arc<PlanContext>, conn: &ConnCtx) -> Outcome {
    on_chat(ctx, conn, NO_TURN, |bridge, id| bridge.interrupt(id))
}

fn end(ctx: &Arc<PlanContext>, conn: &ConnCtx) -> Outcome {
    on_chat(ctx, conn, CLOSING, |bridge, id| {
        bridge.end(id, EndMode::FinalWrite, EndCause::Holder)
    })
}

fn permission(
    ctx: &Arc<PlanContext>,
    conn: &ConnCtx,
    request_id: &str,
    allow: bool,
    note: Option<String>,
) -> Outcome {
    on_chat(ctx, conn, CLOSING, |bridge, id| {
        let note = note.map(|note| sanitize(&note));
        bridge.answer_permission(id, request_id, allow, note)?;
        Ok(Vec::new())
    })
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
    ctx.refuse_if_stopping().map_err(str::to_owned)?;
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
        .then(|| checked_against(ctx, &text, inputs, &loading))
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

/// A send to the running chat, or the first message of a new one.
fn send(
    ctx: &Arc<PlanContext>,
    conn: &ConnCtx,
    text: &str,
    inputs: Vec<AttachmentInput>,
) -> Outcome {
    refuse_new_work(ctx)?;
    let message = checked(ctx, text, inputs)?;
    let bridge = bridge(ctx)?;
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
    let Some(provider) = state.guidance.get() else {
        return Err(UNAVAILABLE.to_owned());
    };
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
        record_start(&state, dir, browser, person.as_deref());
        Ok(guidance)
    });
    let id = bridge
        .start_session(StartRequest {
            kind: SessionKind::Authoring,
            guidance,
            // An offer, or the user's own first message (no origin); `start` refuses neither.
            opening_origin: offer.is_some().then_some(Origin::Offer),
            offer,
            feature: session_feature,
            plan: session_plan,
            extra_env,
        })
        .map_err(|error| error.to_string())?;
    super::write_grant::refresh(ctx);
    Ok(id)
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

/// Record both identities before launch so even a failed session has a known starter.
fn record_start(state: &ChatState, dir: &SessionDir, browser: PublicId, person: Option<&Person>) {
    if let Some(id) = dir.path().file_name() {
        let id = id.to_string_lossy();
        if let Some(person) = person {
            state.started_by(&id, person.id.clone());
        }
        state.started(id.into_owned(), browser);
    }
}

/// A holder-only command on the running chat; `not_running` replaces the bridge's
/// `NotRunning` text, which only fits a closing chat.
pub(super) fn on_chat(
    ctx: &PlanContext,
    conn: &ConnCtx,
    not_running: &str,
    command: impl FnOnce(&Bridge, &str) -> Result<Vec<String>, BridgeError>,
) -> Outcome {
    ctx.require_authoring(&conn.browser, Take::HolderOnly)
        .map_err(|refusal| ctx.refusal_message(&refusal))?;
    remember_holder(ctx, conn);
    let bridge = bridge(ctx)?;
    let id = bridge.chat_session_id().ok_or_else(|| NO_CHAT.to_owned())?;
    command(&bridge, &id).map_err(|error| match error {
        BridgeError::NotRunning => not_running.to_owned(),
        other => other.to_string(),
    })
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

//! Authorize a hosted WebSocket command before its handler sees it.

use std::path::Path;

use super::{denied_text, AccessDenied, Action, FeatureRole, Target, NOT_FOUND_MESSAGE};
use crate::plan_server::chat;
use crate::plan_server::collab::rooms::room_for_session;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::hosted::membership::creation;
use crate::plan_server::ids::{ConnCtx, ConnId};
use crate::plan_server::wire::chat::ChatCommand;
use crate::plan_server::wire::live::LiveCommand;
use crate::plan_server::wire::live_presence::PresenceCommand;
use crate::plan_server::wire::live_writing::WritingCommand;
use crate::plan_server::wire::message::ClientMessage;
use crate::plan_server::wire::paths::to_doc_rel;
use crate::plan_server::wire::review::ReviewCommand;
use crate::plan_session::scope::KickoffSize;
use crate::planning::paths::check_relpath_syntax;

type Check = Result<(), String>;

pub fn check_command(ctx: &PlanContext, conn: &ConnCtx, msg: &ClientMessage) -> Result<(), String> {
    let Some(person) = conn.person.as_deref() else {
        return match msg {
            ClientMessage::LivePresence(_) => Ok(()),
            _ => Err(NOT_FOUND_MESSAGE.into()),
        };
    };
    let root = ctx.docs_root().map_err(|error| format!("{error:#}"))?;
    match msg {
        ClientMessage::SetName { .. } | ClientMessage::Reading { path: None } => Ok(()),
        ClientMessage::Reading { path: Some(path) } => {
            let path = to_doc_rel(path, &root)
                .and_then(|rel| check_relpath_syntax(rel, &root).ok())
                .ok_or(NOT_FOUND_MESSAGE)?;
            ctx.access()
                .visible(person)
                .doc(&path)
                .then_some(())
                .ok_or_else(missing)
        }
        ClientMessage::Live(LiveCommand::Open { path }) => {
            let rel = check_relpath_syntax(path, &root).map_err(|_| missing())?;
            require(
                ctx,
                person,
                &Target::of_doc(&rel, &root),
                Action::ReadDocuments,
                false,
            )
        }
        ClientMessage::Live(LiveCommand::Close { .. }) => Ok(()),
        ClientMessage::LiveWriting(WritingCommand::WriteNow { path }) => {
            let rel = check_relpath_syntax(path, &root).map_err(|_| missing())?;
            require(
                ctx,
                person,
                &Target::of_doc(&rel, &root),
                Action::EditDocuments,
                false,
            )
        }
        ClientMessage::Review(
            ReviewCommand::Suggest { .. } | ReviewCommand::SuggestionAnswer { .. },
        ) => Err("Not available on a hosted planner.".into()),
        ClientMessage::Chat(cmd) => check_chat(ctx, person, cmd),
        ClientMessage::LivePresence(cmd) => check_presence(ctx, conn.id, person, cmd),
    }
}

fn check_presence(
    ctx: &PlanContext,
    conn: ConnId,
    person: &Person,
    cmd: &PresenceCommand,
) -> Check {
    let feature = match cmd {
        PresenceCommand::Here { feature, .. } => Some(feature.clone()),
        PresenceCommand::Leave
        | PresenceCommand::Anchor { .. }
        | PresenceCommand::SharePointer { .. }
        | PresenceCommand::Follow { .. } => ctx
            .services()
            .live()
            .and_then(|live| live.presence.get()?.feature_of(conn)),
    };
    if let Some(feature) = feature {
        require(
            ctx,
            person,
            &Target::Feature(feature),
            Action::SeePresence,
            false,
        )?;
    }
    Ok(())
}

fn check_chat(ctx: &PlanContext, person: &Person, cmd: &ChatCommand) -> Check {
    use ChatCommand::*;
    let room = |id: &str, action, own| require_room(ctx, person, id, action, own);
    let control = |chat: &Option<String>, session: &Option<String>, in_room, alone| {
        check_control(ctx, person, (chat, session), in_room, alone)
    };
    if matches!(cmd, Start { .. } | Send { .. }) {
        ctx.refuse_claude().map_err(str::to_owned)?;
    }
    match cmd {
        Open { chat } | Close { chat } | Typing { chat } => room(chat, Action::JoinChat, false),
        List { feature } => require_feature(ctx, person, feature, Action::JoinChat),
        ChatCommand::Post { chat, feature, .. } => match chat {
            Some(chat) => room(chat, Action::PostToPeople, false),
            None => require_feature(ctx, person, feature, Action::PostToPeople),
        },
        Reclaim { chat, .. } => room(chat, Action::AddressClaude, true),
        Withdraw { chat, session, .. } => control(chat, session, OWN_MESSAGE, OWN_MESSAGE),
        End { chat, session, .. } => control(chat, session, END, END),
        // The host list is the operator's whatever the command names.
        AllowFetchHost {
            chat: None,
            session: None,
            ..
        } => Err("Chosen by whoever runs this planner.".into()),
        Interrupt { chat, session, .. } => control(chat, session, WATCH, STOP),
        Permission { chat, session, .. }
        | AllowSessionFetches { chat, session, .. }
        | AllowFetchHost { chat, session, .. }
        | AskFetchesAgain { chat, session, .. } => control(chat, session, ROOM_PROMPT, OWN_PROMPT),
        Send { session, .. } => session
            .as_deref()
            .map_or(Ok(()), |id| check_send(ctx, person, id)),
        Start {
            feature,
            plan,
            offer,
            ..
        } => check_start(ctx, person, feature, plan, offer),
        ConfirmKickoff { .. }
        | ContinueKickoff { .. }
        | SetAsideKickoff { .. }
        | DiscardKickoff { .. } => check_kickoff(ctx, person, cmd),
    }
}

/// The check of a command on a kickoff; any other command is refused.
fn check_kickoff(ctx: &PlanContext, person: &Person, cmd: &ChatCommand) -> Check {
    use ChatCommand::*;
    let claude = |check: Check| check.and_then(|()| ctx.refuse_claude().map_err(str::to_owned));
    match cmd {
        ConfirmKickoff { session, .. } => claude(
            session
                .as_deref()
                .map_or(Ok(()), |id| check_confirm(ctx, person, id)),
        ),
        ContinueKickoff { session, .. } => claude(check_continue(ctx, person, session)),
        SetAsideKickoff { session, .. } => starter(person, chat::starter_of(ctx, session).as_ref()),
        DiscardKickoff {
            session,
            delete_files,
            ..
        } => check_discard(ctx, person, session, *delete_files),
        _ => Err(missing()),
    }
}

/// What a control asks of the person: the action, and whether it is on their own resource.
type Rule = (Action, bool);
const OWN_MESSAGE: Rule = (Action::AddressClaude, true);
const END: Rule = (Action::EndChat, false);
const WATCH: Rule = (Action::JoinChat, false);
const STOP: Rule = (Action::StopTurn, false);
const ROOM_PROMPT: Rule = (Action::AddressClaude, false);
const OWN_PROMPT: Rule = (Action::AnswerOwnPrompt, true);

/// A control of a room follows `in_room`, one of a session that is no room `alone`. One that
/// names neither finds nothing; the dispatcher refuses one that names both.
fn check_control(
    ctx: &PlanContext,
    person: &Person,
    named: (&Option<String>, &Option<String>),
    in_room: Rule,
    alone: Rule,
) -> Check {
    match named {
        (Some(chat), None) => require_room(ctx, person, chat, in_room.0, in_room.1),
        (None, Some(id)) => require_session(ctx, person, id, alone.0, alone.1),
        (None, None) => Err(missing()),
        (Some(_), Some(_)) => Ok(()),
    }
}

fn require_room(ctx: &PlanContext, person: &Person, id: &str, action: Action, own: bool) -> Check {
    let feature = chat::scope::room_feature(ctx, id);
    ctx.access()
        .require_for_id(person, feature.as_deref(), action, own)
        .map_err(|why| denied_text(&why).into())
}

fn require_feature(ctx: &PlanContext, person: &Person, feature: &str, action: Action) -> Check {
    require(ctx, person, &Target::Feature(feature.into()), action, false)
}

fn require_session(
    ctx: &PlanContext,
    person: &Person,
    id: &str,
    action: Action,
    own: bool,
) -> Check {
    chat::session_access(ctx, Some(id))
        .ok_or_else(missing)?
        .require(ctx, person, action, own)
        .map_err(|why| denied_text(&why).into())
}

fn check_send(ctx: &PlanContext, person: &Person, session: &str) -> Check {
    if room_for_session(ctx, session).is_some() {
        return Err("Use the room's composer.".into());
    }
    require_session(ctx, person, session, Action::AddressClaude, false)
}

/// Only the kickoff's starter confirms it.
fn check_confirm(ctx: &PlanContext, person: &Person, session: &str) -> Check {
    let access = chat::session_access(ctx, Some(session)).ok_or_else(missing)?;
    starter(person, access.starter.as_ref())?;
    require_creation(ctx, person)
}

fn check_start(
    ctx: &PlanContext,
    person: &Person,
    feature: &Option<String>,
    plan: &Option<String>,
    offer: &Option<String>,
) -> Check {
    if let Some(target) = target(ctx, feature.as_deref(), plan.as_deref())? {
        require(ctx, person, &target, Action::StartChat, false)?;
        return if matches!(target, Target::Feature(_)) {
            Err("Use the room's composer.".into())
        } else {
            Ok(())
        };
    }
    // `kickoff-small` grants nothing until `ConfirmKickoff`, which checks the level then.
    match offer.as_deref() {
        Some("kickoff") | None => require_creation(ctx, person),
        Some("kickoff-small") => Ok(()),
        Some(_) => Err(role_too_low()),
    }
}

fn check_continue(ctx: &PlanContext, person: &Person, session: &str) -> Check {
    starter(person, chat::starter_of(ctx, session).as_ref())?;
    let (size, target) = chat::draft_target(ctx, session)?;
    if let Some(path) = target {
        let path = Path::new(&path);
        if ctx.root().join(path).try_exists().map_err(|_| missing())? {
            let root = ctx.docs_root().map_err(|error| format!("{error:#}"))?;
            let target = Target::of_doc(path, &root);
            return require(ctx, person, &target, Action::AddressClaude, false);
        }
    } else if size == KickoffSize::Plan {
        return Ok(());
    }
    require_creation(ctx, person)
}

fn check_discard(ctx: &PlanContext, person: &Person, session: &str, delete_files: bool) -> Check {
    starter(person, chat::starter_of(ctx, session).as_ref())?;
    if delete_files {
        let (_, path) = chat::draft_target(ctx, session)?;
        let root = ctx.docs_root().map_err(|error| format!("{error:#}"))?;
        let target = path
            .as_deref()
            .map(|path| Target::of_doc(Path::new(path), &root));
        if let Some(target @ Target::Feature(_)) = target {
            return require(ctx, person, &target, Action::EditDocuments, false);
        }
    }
    Ok(())
}

fn target(
    ctx: &PlanContext,
    feature: Option<&str>,
    plan: Option<&str>,
) -> Result<Option<Target>, String> {
    if let Some(feature) = feature {
        return Ok(Some(Target::Feature(feature.to_owned())));
    }
    let Some(plan) = plan else { return Ok(None) };
    let project = ctx.project();
    let entry = project.tree.plan(plan).ok_or(NOT_FOUND_MESSAGE)?;
    Ok(Some(
        entry
            .feature
            .clone()
            .map_or(Target::Standalone, Target::Feature),
    ))
}

fn require(
    ctx: &PlanContext,
    person: &Person,
    target: &Target,
    action: Action,
    own: bool,
) -> Check {
    ctx.access()
        .require(person, target, action, own)
        .map_err(|why| denied_text(&why).into())
}

fn require_creation(ctx: &PlanContext, person: &Person) -> Check {
    creation::may_create(ctx, person)
        .then_some(())
        .ok_or_else(role_too_low)
}

fn starter(person: &Person, id: Option<&PersonId>) -> Check {
    (id == Some(&person.id)).then_some(()).ok_or_else(missing)
}

fn missing() -> String {
    denied_text(&AccessDenied::NotFound).into()
}

fn role_too_low() -> String {
    denied_text(&AccessDenied::RoleTooLow {
        needed: FeatureRole::Editor,
    })
    .into()
}

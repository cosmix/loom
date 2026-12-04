//! Authorize a hosted WebSocket command before its handler sees it.

use std::path::Path;

use super::{denied_text, AccessDenied, Action, FeatureRole, Target, NOT_FOUND_MESSAGE};
use crate::plan_server::chat::{self, SessionAccess};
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
    match msg {
        ClientMessage::SetName { .. } | ClientMessage::Reading { path: None } => Ok(()),
        ClientMessage::Reading { path: Some(path) } => {
            let path = to_doc_rel(path)
                .and_then(|rel| check_relpath_syntax(rel).ok())
                .ok_or(NOT_FOUND_MESSAGE)?;
            ctx.access()
                .visible(person)
                .doc(&path)
                .then_some(())
                .ok_or_else(missing)
        }
        ClientMessage::Live(LiveCommand::Open { path }) => {
            let rel = check_relpath_syntax(path).map_err(|_| missing())?;
            require(
                ctx,
                person,
                &Target::of_doc(&rel),
                Action::ReadDocuments,
                false,
            )
        }
        ClientMessage::Live(LiveCommand::Close { .. }) => Ok(()),
        ClientMessage::LiveWriting(WritingCommand::WriteNow { path }) => {
            let rel = check_relpath_syntax(path).map_err(|_| missing())?;
            require(
                ctx,
                person,
                &Target::of_doc(&rel),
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
    let running = |action, own| match running_session(ctx)? {
        Some(session) => check_session(ctx, person, &session, action, own),
        None => Ok(()),
    };
    match cmd {
        Start {
            feature,
            plan,
            offer,
            ..
        } => {
            check_start(
                ctx,
                person,
                feature.as_deref(),
                plan.as_deref(),
                offer.as_deref(),
            )?;
        }
        Send { .. } => check_send(ctx, person)?,
        ConfirmKickoff { .. } => {
            check_confirm(ctx, person)?;
        }
        ContinueKickoff { session, .. } => check_continue(ctx, person, session)?,
        SetAsideKickoff { session, .. } => {
            return starter(person, chat::starter_of(ctx, session).as_ref())
        }
        DiscardKickoff {
            session,
            delete_files,
            ..
        } => {
            return check_discard(ctx, person, session, *delete_files);
        }
        Withdraw { .. } => return running(Action::AddressClaude, true),
        Permission { .. }
        | AllowSessionFetches { .. }
        | AllowFetchHost { .. }
        | AskFetchesAgain { .. } => {
            return running(Action::AnswerOwnPrompt, true);
        }
        Interrupt { .. } => return running(Action::StopTurn, false),
        End { .. } => return running(Action::EndChat, false),
    }
    ctx.refuse_claude().map_err(str::to_owned)
}

fn running_session(ctx: &PlanContext) -> Result<Option<SessionAccess>, String> {
    SessionAccess::running(ctx).map_err(|why| denied_text(&why).into())
}

fn check_confirm(ctx: &PlanContext, person: &Person) -> Check {
    if let Some(session) = running_session(ctx)? {
        starter(person, session.starter.as_ref())?;
        require_creation(ctx, person)?;
    }
    Ok(())
}

fn check_start(
    ctx: &PlanContext,
    person: &Person,
    feature: Option<&str>,
    plan: Option<&str>,
    offer: Option<&str>,
) -> Check {
    if let Some(target) = target(ctx, feature, plan)? {
        return require(ctx, person, &target, Action::StartChat, false);
    }
    // `kickoff-small` grants nothing until `ConfirmKickoff`, which checks the level then.
    match offer {
        Some("kickoff") | None => require_creation(ctx, person),
        Some("kickoff-small") => Ok(()),
        Some(_) => Err(role_too_low()),
    }
}

fn check_send(ctx: &PlanContext, person: &Person) -> Check {
    if let Some(session) = running_session(ctx)? {
        return check_session(ctx, person, &session, Action::AddressClaude, false);
    }
    // With no session to resume, a send starts a new untargeted chat, as `Start` does.
    let previous = ctx
        .services()
        .bridge()
        .and_then(|bridge| bridge.chat_snapshot(false).previous);
    let Some(ended) = previous else {
        return require_creation(ctx, person);
    };
    let view = ended.session;
    let session = SessionAccess {
        starter: chat::session_access(ctx, Some(&view.id)).and_then(|s| s.starter),
        feature: view.feature,
        plan: view.plan,
    };
    check_session(ctx, person, &session, Action::StartChat, false)
}

fn check_session(
    ctx: &PlanContext,
    person: &Person,
    session: &SessionAccess,
    action: Action,
    own: bool,
) -> Check {
    session
        .require(ctx, person, action, own)
        .map_err(|why| denied_text(&why).into())
}

fn check_continue(ctx: &PlanContext, person: &Person, session: &str) -> Check {
    starter(person, chat::starter_of(ctx, session).as_ref())?;
    let (size, target) = chat::draft_target(ctx, session)?;
    if let Some(path) = target {
        let path = Path::new(&path);
        if ctx.root().join(path).try_exists().map_err(|_| missing())? {
            let target = Target::of_doc(path);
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
        let target = path.as_deref().map(Path::new).map(Target::of_doc);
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

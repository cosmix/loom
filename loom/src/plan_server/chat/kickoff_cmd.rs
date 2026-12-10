//! Holder confirmation of the kickoff's one creation grant.

use super::controls::live_session;
use super::dispatch::{bridge, Outcome};
use super::drafts;
use super::message::checked;
use super::{draft_cmd, lock};
use crate::fs::docs_root::DocsRoot;
use crate::plan_server::authoring::Take;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::hosted::membership::creation::{self, CANNOT_CREATE, NAME_TAKEN};
use crate::plan_server::ids::ConnCtx;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_session::bridge::Bridge;
use crate::plan_session::kind::SessionDir;
use crate::plan_session::scope::{self, ArmRefusal, ArmedTarget, KickoffSize, SessionScope};

pub(super) fn confirm(
    ctx: &PlanContext,
    conn: &ConnCtx,
    id: &str,
    size: KickoffSize,
    name: &str,
) -> Outcome {
    draft_cmd::writable(ctx)?;
    ctx.refuse_claude().map_err(str::to_owned)?;
    let bridge = bridge(ctx)?;
    let state = ctx.services().chat_state();
    // Scope arming is a read/replace operation: serialize competing confirmations.
    let _starting = state.starting();
    ctx.require_authoring(&conn.browser, Take::HolderOnly)
        .map_err(|refusal| ctx.refusal_message(&refusal))?;
    live_session(ctx, id)?;
    let creator = if ctx.is_hosted() && size == KickoffSize::Feature {
        let person = conn.person.as_deref().ok_or(CANNOT_CREATE)?;
        check_creation(ctx, person, Some(name))?;
        Some(person)
    } else {
        None
    };
    let docs_root = ctx.docs_root().map_err(|error| format!("{error:#}"))?;
    let held = scope::kickoff_target(size, name, &docs_root).document;
    if drafts::holder_of(ctx, state, &held.to_string_lossy(), id).is_some() {
        return Err(format!(
            "Another unfinished kickoff already holds {}. Continue or delete it from the draft shelf first.",
            held.display()
        ));
    }
    let dir = SessionDir::new(ctx.runtime().sessions.join(id));
    let target = arm_and_send(ctx, &bridge, &dir, id, size, name, creator)?;
    record_owner(&bridge, id, size, name);
    let document = target.document.to_string_lossy();
    let view = lock(&state.kickoff).confirm(id, &document);
    if let Some(view) = view {
        ctx.hub().broadcast(&PlanMessage::Kickoff(Box::new(view)));
    }
    draft_cmd::on_confirm(ctx, state, id, &document);
    Ok(Vec::new())
}

pub(super) fn check_creation(
    ctx: &PlanContext,
    person: &Person,
    name: Option<&str>,
) -> Result<(), String> {
    if !creation::may_create(ctx, person) {
        return Err(CANNOT_CREATE.to_owned());
    }
    if let Some(name) = name {
        creation::check_name(ctx, name).map_err(|error| error.to_string())?;
        if creation::pending_of(ctx, name).is_some_and(|owner| owner != person.id) {
            return Err(NAME_TAKEN.to_owned());
        }
    }
    Ok(())
}

pub(super) fn reserve_creation(
    ctx: &PlanContext,
    person: &Person,
    name: &str,
    id: &str,
) -> Result<(), String> {
    creation::reserve_for_kickoff(ctx, person, name, id).map_err(|error| {
        let reason = error.root_cause().to_string();
        if reason == NAME_TAKEN || reason == CANNOT_CREATE {
            return reason;
        }
        tracing::warn!(session = %id, "reserve a feature name: {error:#}");
        "The feature name could not be reserved. Try again.".to_owned()
    })
}

fn arm_and_send(
    ctx: &PlanContext,
    bridge: &Bridge,
    dir: &SessionDir,
    id: &str,
    size: KickoffSize,
    name: &str,
    creator: Option<&Person>,
) -> Result<ArmedTarget, String> {
    let docs_root = ctx.docs_root().map_err(|error| format!("{error:#}"))?;
    let message = checked(
        ctx,
        creator.map(|person| &person.id),
        Some(id),
        &confirmation(size, name, &docs_root),
        Vec::new(),
    )?;
    let previous = scope::load(dir, &docs_root)
        .map_err(|error| ArmRefusal::Unreadable(format!("{error:#}")).to_string())?;
    if let Some(person) = creator {
        // A second confirmation must leave the session's original reservation alone.
        if matches!(&previous, SessionScope::Kickoff(kickoff) if kickoff.grant.is_some()) {
            return Err(ArmRefusal::AlreadyConfirmed.to_string());
        }
        reserve_creation(ctx, person, name, id)?;
    }
    let target = scope::arm_kickoff(dir, ctx.root(), size, name).map_err(|refusal| {
        if creator.is_some() {
            drop_reservation(ctx, id);
            if matches!(refusal, ArmRefusal::Exists(_)) {
                return NAME_TAKEN.to_owned();
            }
        }
        refusal.to_string()
    })?;
    if let Err(error) = bridge.send(id, message.formatted, message.attachments) {
        if creator.is_some() {
            drop_reservation(ctx, id);
        }
        rollback_scope(dir, id, &previous);
        return Err(error.to_string());
    }
    Ok(target)
}

fn rollback_scope(dir: &SessionDir, id: &str, previous: &SessionScope) {
    if let Err(rollback) = scope::write(dir, previous) {
        tracing::error!(session = %id, %rollback, "cannot roll back kickoff confirmation");
    }
}

pub(super) fn drop_reservation(ctx: &PlanContext, id: &str) {
    if let Err(error) = creation::drop_kickoff(ctx, id) {
        tracing::warn!(session = %id, "drop a rolled-back feature reservation: {error:#}");
    }
}

/// The confirmed name owns the session from here on, so it shows on that feature's or plan's
/// screens and nowhere else. The grant is armed and sent by now: a session gone in between has
/// nothing left to show.
pub(super) fn record_owner(bridge: &Bridge, id: &str, size: KickoffSize, name: &str) {
    let name = Some(name.to_owned());
    let (feature, plan) = match size {
        KickoffSize::Feature => (name, None),
        KickoffSize::Plan => (None, name),
    };
    if let Err(error) = bridge.set_owner(id, feature, plan) {
        tracing::warn!(session = %id, %error, "cannot record the kickoff's owner");
    }
}

pub(super) fn confirmation(size: KickoffSize, name: &str, root: &DocsRoot) -> String {
    let target = scope::kickoff_target(size, name, root);
    let size = match size {
        KickoffSize::Feature => "feature",
        KickoffSize::Plan => "standalone plan",
    };
    let mut text = format!(
        "The user confirmed the {size} \"{name}\" and asked you to write it now. You may now create {}",
        target.document.display()
    );
    if let Some(bundle) = &target.bundle {
        text.push_str(&format!(" and files inside {}/", bundle.display()));
    }
    text
}

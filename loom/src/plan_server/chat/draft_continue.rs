//! `continue_kickoff`: a new kickoff that carries an unfinished draft, resuming the confirmed
//! document when the draft already wrote one.

use std::path::Path;
use std::sync::Arc;

use super::dispatch::{
    bridge, launch, refuse_second_outside, sender, take_authoring, ChatOwner, Outcome,
};
use super::draft_cmd::{known_draft, writable, SIZE_MISMATCH};
use super::drafts::{self, Draft, Seed};
use super::kickoff_cmd::{check_creation, confirmation, drop_reservation, record_owner};
use super::lock;
use super::message::checked;
use super::release::give_back;
use super::ChatState;
use crate::fs::docs_root::DocsRoot;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::hosted::membership::creation::CANNOT_CREATE;
use crate::plan_server::ids::ConnCtx;
use crate::plan_server::uploads;
use crate::plan_server::wire::kickoff::KickoffView;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_session::attachments::{format_message, AttachmentInput};
use crate::plan_session::bridge::{Bridge, EndCause, EndMode};
use crate::plan_session::scope::{KickoffGrant, KickoffSize};
use crate::planning::guidance::{continuation_message, DraftContinuation};

/// `continue_kickoff`: start a new kickoff that carries the draft of `session`.
pub(super) fn resume(ctx: &Arc<PlanContext>, conn: &ConnCtx, session: &str) -> Outcome {
    writable(ctx)?;
    let bridge = bridge(ctx)?;
    let state = ctx.services().chat_state();
    // Read under the start lock, as a discard does: whichever runs second sees the other's work.
    let _starting = state.starting();
    let draft = known_draft(ctx, state, session)?;
    ctx.refuse_claude().map_err(str::to_owned)?;
    refuse_second_outside(ctx, &bridge)?;
    let took = take_authoring(ctx, conn)?;
    let started = continue_draft(ctx, conn, &bridge, state, &draft);
    if started.is_err() {
        give_back(ctx, conn, &bridge, took);
    }
    started.map(|_| Vec::new())
}

/// Start the continuation, write its draft, then retire the old one. The old file is touched
/// only after the new session started and its draft is in place.
fn continue_draft(
    ctx: &Arc<PlanContext>,
    conn: &ConnCtx,
    bridge: &Bridge,
    state: &Arc<ChatState>,
    draft: &Draft,
) -> Result<String, String> {
    let (inputs, unavailable, attachment_bytes) = available(ctx, sender(conn), &draft.attachments);
    let offer = match draft.size {
        KickoffSize::Feature => "kickoff",
        KickoffSize::Plan => "kickoff-small",
    };
    let (resumed, needs_creation) = check_resume(ctx, conn, draft)?;
    let grant = resumed.as_ref().map(|r| &r.grant);
    let target = grant.and(draft.target.as_deref());
    let docs_root = ctx.docs_root().map_err(|error| format!("{error:#}"))?;
    let text = opening(
        draft,
        resumed.as_ref(),
        (needs_creation, &docs_root),
        &unavailable,
        attachment_bytes,
    );
    // The new session does not exist yet: its command list is still loading.
    let message = checked(ctx, sender(conn), None, &text, inputs.clone())?;
    let mut owner = ChatOwner::default();
    owner.resume = grant.cloned();
    owner.reserve_feature = needs_creation;
    let offer = Some(offer.into());
    let id = launch(ctx, conn, bridge, state, offer, Some(message), owner)?;
    let seed = Seed {
        messages: draft.messages.clone(),
        attachments: inputs,
        shape: draft.shape.clone(),
        size: draft.size,
        target: target.map(str::to_owned),
    };
    let reserved = needs_creation && grant.is_some();
    save_or_end(ctx, bridge, state, &id, seed, reserved)?;
    retire_draft(ctx, bridge, state, &id, draft, grant);
    Ok(id)
}

fn retire_draft(
    ctx: &PlanContext,
    bridge: &Bridge,
    state: &ChatState,
    id: &str,
    draft: &Draft,
    grant: Option<&KickoffGrant>,
) {
    if let Some(grant) = grant {
        record_owner(bridge, id, grant.size, &grant.name);
    }
    announce_seeded(ctx, state, id, draft, grant.and(draft.target.as_deref()));
    drafts::remove(ctx, state, &draft.session);
}

fn check_resume(
    ctx: &PlanContext,
    conn: &ConnCtx,
    draft: &Draft,
) -> Result<(Option<Resumed>, bool), String> {
    let hosted_feature = ctx.is_hosted() && draft.size == KickoffSize::Feature;
    let resumed = resumed(ctx.root(), draft, hosted_feature)?;
    let needs_creation = hosted_feature && !resumed.as_ref().is_some_and(|r| r.document);
    if needs_creation {
        let person = conn.person.as_deref().ok_or(CANNOT_CREATE)?;
        let name = resumed.as_ref().map(|r| r.grant.name.as_str());
        check_creation(ctx, person, name)?;
    }
    Ok((resumed, needs_creation))
}

fn save_or_end(
    ctx: &PlanContext,
    bridge: &Bridge,
    state: &ChatState,
    id: &str,
    seed: Seed,
    reserved: bool,
) -> Result<(), String> {
    if let Err(error) = drafts::create(ctx, state, id, seed) {
        if reserved {
            drop_reservation(ctx, id);
        }
        // A running session with no draft is lost at the next restart.
        if let Err(end) = bridge.end(id, EndMode::Teardown, EndCause::Caller) {
            tracing::warn!(session = %id, %end, "the continuation could not be ended");
        }
        return Err(error);
    }
    Ok(())
}

/// What a continuation takes over from a draft that wrote something.
struct Resumed {
    grant: KickoffGrant,
    /// Whether the confirmed document itself exists, not only its bundle.
    document: bool,
}

/// Resume a grant when it has files to finish, or when a hosted feature still needs its vision.
/// A target of another size than the draft's cannot carry a grant.
fn resumed(root: &Path, draft: &Draft, hosted_feature: bool) -> Result<Option<Resumed>, String> {
    let Some(target) = draft.target.as_deref() else {
        return Ok(None);
    };
    let written = match drafts::written(root, target) {
        Ok(written) => written,
        Err(error) if hosted_feature => return Err(error),
        Err(_) => return Ok(None),
    };
    if written.grant.size != draft.size {
        return Err(SIZE_MISMATCH.to_owned());
    }
    if written.paths.is_empty() && !hosted_feature {
        return Ok(None);
    }
    let document = written.paths.iter().any(|path| path == target);
    Ok(Some(Resumed {
        grant: written.grant,
        document,
    }))
}

fn opening(
    draft: &Draft,
    resumed: Option<&Resumed>,
    (needs_creation, docs_root): (bool, &DocsRoot),
    unavailable: &[String],
    reserved: usize,
) -> String {
    let existing = draft
        .target
        .as_deref()
        .filter(|_| resumed.is_some_and(|r| r.document));
    if let Some(resumed) = resumed.filter(|_| needs_creation) {
        let confirm = confirmation(resumed.grant.size, &resumed.grant.name, docs_root);
        let context = continuation(draft, None, unavailable, reserved + confirm.len() + 2);
        return format!("{confirm}\n\n{context}");
    }
    continuation(draft, existing, unavailable, reserved)
}

/// Seed the tracker with the draft's shape so Taking shape starts filled, and tell the browsers.
/// A resumed draft's view also carries its target, so Write asks for the document under the
/// resumed grant instead of confirming the kickoff again.
fn announce_seeded(
    ctx: &PlanContext,
    state: &ChatState,
    id: &str,
    draft: &Draft,
    target: Option<&str>,
) {
    let Some(shape) = draft.shape.clone() else {
        return;
    };
    let view = {
        let mut tracker = lock(&state.kickoff);
        let seeded = tracker.seed(id, draft.size, shape);
        target
            .and_then(|target| tracker.confirm(id, target))
            .unwrap_or(seeded)
    };
    announce(ctx, view);
}

fn announce(ctx: &PlanContext, view: KickoffView) {
    ctx.hub().broadcast(&PlanMessage::Kickoff(Box::new(view)));
}

fn continuation(
    draft: &Draft,
    target: Option<&str>,
    unavailable: &[String],
    reserved: usize,
) -> String {
    let shape = draft.shape.as_ref();
    let none: &[String] = &[];
    continuation_message(&DraftContinuation {
        name: draft.name(),
        target,
        problem: shape.map_or("", |shape| shape.problem.as_str()),
        decisions: shape.map_or(none, |shape| shape.decisions.as_slice()),
        questions: shape.map_or(none, |shape| shape.questions.as_slice()),
        messages: &draft.messages,
        unavailable,
        reserved,
    })
}

/// The inputs that still resolve, the names of those that do not (a stored file that was
/// swept, a document that was removed: one missing attachment must not refuse the rest), and the
/// bytes the attachment block of the resolved ones adds to a message. Hosted, a file resolves only
/// for the person continuing who uploaded it.
fn available(
    ctx: &PlanContext,
    person: Option<&PersonId>,
    inputs: &[AttachmentInput],
) -> (Vec<AttachmentInput>, Vec<String>, usize) {
    let project = ctx.project();
    let (mut kept, mut missing, mut resolved) = (Vec::new(), Vec::new(), Vec::new());
    for input in inputs {
        match uploads::resolve_for(ctx, &project, input.clone(), person) {
            Ok(attachment) => {
                kept.push(input.clone());
                resolved.push(attachment);
            }
            Err(_) => missing.push(match input {
                AttachmentInput::File(file) => file.name.clone(),
                AttachmentInput::Findings(findings) => findings.label.clone(),
                AttachmentInput::Document(document) => document.path.clone(),
            }),
        }
    }
    (kept, missing, format_message("", &resolved).len())
}

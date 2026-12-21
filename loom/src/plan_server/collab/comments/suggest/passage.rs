use std::ops::Range;
use std::path::Path;

use anyhow::{ensure, Context, Result};
use rusqlite::{Connection, Transaction};
use uuid::Uuid;

use super::super::{
    records::{self, AnchorPlacement, AnchorRow, SuggestionRow, SuggestionState::Pending},
    threads,
    views::current_text,
};
use super::{decide_accept, AcceptConfirm, AcceptDecision, Outcome};
use crate::plan_server::collab::doc_key::live_path_stored;
use crate::plan_server::context::PlanContext;
use crate::plan_server::files::validate::{is_plan_file, validate_plan};
use crate::plan_server::hosted::access::{permits, Action, FeatureRole, Target};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::{docs::disk_io, versions::VersionId};
use crate::plan_server::records::Records;

pub(super) fn single_anchor(conn: &Connection, thread: &str) -> Result<AnchorRow> {
    let anchors = records::anchors_of(conn, thread)?;
    ensure!(anchors.len() == 1, "A suggestion needs one passage.");
    let anchor = anchors.into_iter().next().context("Missing passage.")?;
    let owner = Target::of_stored_doc(Path::new(&anchor.doc_path));
    ensure!(
        match owner {
            Target::Feature(feature) => feature == anchor.feature,
            Target::Standalone => anchor.feature.is_empty(),
            Target::ProjectWide => false,
        },
        "Document does not belong to this thread."
    );
    Ok(anchor)
}

/// The follower pins an unversioned anchor to the version whose text its offsets index,
/// changing only `anchor_version`. The pin names the passage already read, so an acceptance
/// that read the anchor before the pin still holds; any other change means the passage moved.
pub(super) fn same_passage(now: &AnchorRow, read: &AnchorRow) -> bool {
    now == read
        || (read.anchor_version.is_none()
            && now.anchor_version.is_some()
            && *read
                == AnchorRow {
                    anchor_version: None,
                    ..now.clone()
                })
}

/// For replies, capture the current selected passage before entering the comment transaction.
pub fn against_text(ctx: &PlanContext, thread: &str) -> Result<String> {
    let db = Records::of(ctx).context("Comments require hosted mode.")?;
    let anchor = db.read(|conn| single_anchor(conn, thread))?;
    let text = current_text(ctx, &anchor.doc_path)?.context("Passage removed.")?;
    let range = passage_range(ctx, &anchor, &text)?.context("Passage removed.")?;
    Ok(text[range].to_owned())
}

/// The route supplies the verified selection for a new thread, or against_text for a reply.
pub fn attach(
    tx: &Transaction<'_>,
    comment: &str,
    role: FeatureRole,
    against_text: &str,
    replacement: &str,
) -> Result<()> {
    ensure!(
        permits(role, Action::AttachSuggestion, false),
        "Cannot attach a suggestion."
    );
    let (parent, _) = threads::comment_parent(tx, comment)?;
    let anchor = single_anchor(tx, &parent.id)?;
    ensure!(anchor.feature == parent.feature, "No feature here.");
    ensure!(
        anchor.placement == AnchorPlacement::Anchored && !against_text.is_empty(),
        "Passage removed."
    );
    records::insert_suggestion(
        tx,
        &SuggestionRow {
            id: Uuid::new_v4().to_string(),
            comment: comment.into(),
            thread: parent.id,
            feature: parent.feature,
            against_text: against_text.into(),
            replacement: disk_io::normalize(replacement),
            state: Pending,
            answered_by: None,
            answered_at: None,
            version: None,
        },
    )
}

pub(super) fn path(anchor: &AnchorRow) -> Result<&Path> {
    live_path_stored(Path::new(&anchor.doc_path)).context("Invalid suggestion document path.")
}

pub(super) fn passage_range(
    ctx: &PlanContext,
    anchor: &AnchorRow,
    text: &str,
) -> Result<Option<Range<usize>>> {
    use crate::plan_server::live::text::position::{map_range, MappedRange};
    if anchor.placement != AnchorPlacement::Anchored {
        return Ok(None);
    }
    let mut range = anchor.anchor_start..anchor.anchor_end;
    if let Some(version) = &anchor.anchor_version {
        let live = ctx
            .services()
            .live()
            .context("Live documents unavailable.")?;
        let versions = live.versions.get().context("Versions unavailable.")?;
        let old = versions.text_at(path(anchor)?, &VersionId(version.clone()))?;
        if old.get(range.clone()).is_none() {
            return Ok(None);
        }
        if old != text {
            range = match map_range(&old, text, range) {
                MappedRange::Moved(r) | MappedRange::Kept(r) => r,
                MappedRange::Removed => return Ok(None),
            };
        }
    }
    Ok((!range.is_empty() && text.get(range.clone()).is_some()).then_some(range))
}

pub(super) fn changed(now: &str, then: &str) -> Outcome {
    Outcome::ConfirmChanged {
        now: now.into(),
        then: then.into(),
    }
}

pub(super) fn passage_check(
    now: &str,
    then: &str,
    seen: Option<&str>,
    confirm: Option<AcceptConfirm>,
    previous_consent: bool,
) -> Option<Outcome> {
    if confirm.is_some() && seen != Some(now) {
        return Some(changed(now, then));
    }
    let consent = confirm == Some(AcceptConfirm::Changed) || previous_consent;
    match decide_accept(Some(now), then, consent) {
        AcceptDecision::Confirm { now, then } => Some(Outcome::ConfirmChanged { now, then }),
        AcceptDecision::Apply => None,
        AcceptDecision::Removed => Some(Outcome::Removed),
    }
}

pub(super) struct Edit {
    pub(super) anchor: AnchorRow,
    pub(super) suggester: PersonId,
    pub(super) range: Range<usize>,
    pub(super) text: String,
}

pub(super) fn require_unlocked(ctx: &PlanContext, anchor: &AnchorRow) -> Result<()> {
    ensure!(
        ctx.project()
            .locked
            .lock_reason(Path::new(&anchor.doc_path))
            .is_none(),
        "This plan is locked."
    );
    Ok(())
}

pub(super) fn read_edit(
    ctx: &PlanContext,
    db: &Records,
    row: &SuggestionRow,
) -> Result<Option<Edit>> {
    let (anchor, suggester) = db.read(|conn| {
        let (parent, author) = threads::comment_parent(conn, &row.comment)?;
        ensure!(
            parent.id == row.thread && parent.feature == row.feature,
            "No feature here."
        );
        let anchor = single_anchor(conn, &parent.id)?;
        ensure!(anchor.feature == parent.feature, "No feature here.");
        anyhow::Ok((anchor, author))
    })?;
    require_unlocked(ctx, &anchor)?;
    let Some(text) = current_text(ctx, &anchor.doc_path)? else {
        return Ok(None);
    };
    let Some(range) = passage_range(ctx, &anchor, &text)? else {
        return Ok(None);
    };
    Ok(Some(Edit {
        anchor,
        suggester,
        range,
        text,
    }))
}

pub(super) fn check(
    ctx: &PlanContext,
    db: &Records,
    person: &PersonId,
    row: &SuggestionRow,
    edit: &Edit,
    seen: Option<&str>,
    confirm: Option<AcceptConfirm>,
) -> Result<Option<Outcome>> {
    let now = &edit.text[edit.range.clone()];
    let previous_consent = confirm == Some(AcceptConfirm::Invalid)
        && now != row.against_text
        && db.write(|tx| records::changed_consent(tx, &row.id, person, now, false))?;
    if let Some(outcome) = passage_check(now, &row.against_text, seen, confirm, previous_consent) {
        return Ok(Some(outcome));
    }
    let rel = Path::new(&edit.anchor.doc_path);
    if is_plan_file(rel, &ctx.docs_root()?) && confirm != Some(AcceptConfirm::Invalid) {
        let mut proposed = edit.text.clone();
        proposed.replace_range(edit.range.clone(), &row.replacement);
        let validation = validate_plan(ctx.root(), rel, &proposed);
        if !validation.valid {
            if confirm == Some(AcceptConfirm::Changed) {
                db.write(|tx| records::changed_consent(tx, &row.id, person, now, true))?;
            }
            return Ok(Some(Outcome::ConfirmInvalid {
                now: now.into(),
                errors: validation.errors.into_iter().map(|e| e.message).collect(),
            }));
        }
    }
    Ok(None)
}

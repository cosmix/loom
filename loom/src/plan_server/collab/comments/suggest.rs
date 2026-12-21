//! An acceptance reserves the suggestion in SQLite, then edits the live document outside SQLite.
use std::sync::Arc;

use anyhow::{ensure, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};

use super::records::{self, AnchorPlacement, AnchorRow, SuggestionRow, SuggestionState::*};
use super::{publish_thread, views::current_text};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{denied_text, Action, Target};
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::live::{author::Author, versions::VersionId, Live};
use crate::plan_server::records::Records;

mod passage;
pub use passage::{against_text, attach};
use passage::{changed, check, path, read_edit, same_passage, single_anchor, Edit};

#[derive(Debug, PartialEq, Eq)]
pub enum AcceptDecision {
    Apply,
    Confirm { now: String, then: String },
    Removed,
}

pub fn decide_accept(
    current_passage: Option<&str>,
    against_text: &str,
    confirm: bool,
) -> AcceptDecision {
    match current_passage {
        None => AcceptDecision::Removed,
        Some(now) if now != against_text && !confirm => AcceptDecision::Confirm {
            now: now.into(),
            then: against_text.into(),
        },
        Some(_) => AcceptDecision::Apply,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcceptConfirm {
    Changed,
    Invalid,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    Applied,
    ConfirmChanged { now: String, then: String },
    ConfirmInvalid { now: String, errors: Vec<String> },
    Removed,
    Answered,
}

fn load(ctx: &PlanContext, person: &Person, id: &str) -> Result<(Arc<Records>, SuggestionRow)> {
    let db = Records::of(ctx).context("Comments require hosted mode.")?;
    let row = db
        .read(|conn| records::suggestion(conn, id))?
        .context("No feature here.")?;
    let target = if row.feature.is_empty() {
        Target::Standalone
    } else {
        Target::Feature(row.feature.clone())
    };
    let access = ctx.access();
    ensure!(access.visible(person).target(&target), "No feature here.");
    access
        .require(person, &target, Action::DecideSuggestion, false)
        .map_err(|why| anyhow::anyhow!(denied_text(&why)))?;
    Ok((db, row))
}

pub fn reject(ctx: &PlanContext, person: &Person, id: &str) -> Result<String> {
    let (db, row) = load(ctx, person, id)?;
    db.write(|tx| {
        // Stamped under the records lock, so stamp order equals commit order for inbox marks.
        let now = Utc::now().to_rfc3339();
        ensure!(
            records::answer_suggestion(
                tx,
                id,
                Pending,
                Rejected,
                Some(&person.id),
                Some(&now),
                None
            )?,
            "Suggestion already answered."
        );
        records::touch(tx, &row.thread, &now)
    })?;
    publish_thread(ctx, &row.thread, Some(&person.id));
    Ok(row.thread)
}

pub fn accept(
    ctx: &PlanContext,
    person: &Person,
    id: &str,
    seen: Option<&str>,
    confirm: Option<AcceptConfirm>,
) -> Result<Outcome> {
    let (db, row) = load(ctx, person, id)?;
    if row.state != Pending {
        return Ok(Outcome::Answered);
    }
    let Some(edit) = read_edit(ctx, &db, &row)? else {
        return pending_reply(&db, id, Outcome::Removed);
    };
    if let Some(reply) = check(ctx, &db, &person.id, &row, &edit, seen, confirm)? {
        return pending_reply(&db, id, reply);
    }
    let live = ctx
        .services()
        .live()
        .context("Live documents unavailable.")?;
    let claimed = claim(&db, &live, &edit, id, &person.id)?;
    match claimed {
        None => return raced(ctx, &db, &row),
        Some(false) => return Ok(Outcome::Answered),
        Some(true) => {}
    }
    let result = replace(ctx, &live, &row, &edit, &person.id);
    match result {
        Ok(Some(_)) => {
            finish(ctx, &db, &live, &row, &edit.anchor, &person.id)?;
            Ok(Outcome::Applied)
        }
        Ok(None) => {
            release(&db, id)?;
            raced(ctx, &db, &row)
        }
        Err(error) => {
            release(&db, id)?;
            Err(error.context("Apply suggested edit."))
        }
    }
}

// Keep the pre-edit version during the claim to recover an edit that changed passage length.
fn claim(
    db: &Records,
    live: &Live,
    edit: &Edit,
    id: &str,
    person: &PersonId,
) -> Result<Option<bool>> {
    let versions = live.versions.get().context("Versions unavailable.")?;
    let baseline = versions.pin_current(path(&edit.anchor)?, Author::Person(person.clone()))?;
    db.write(|tx| {
        if !same_passage(&single_anchor(tx, &edit.anchor.thread)?, &edit.anchor) {
            return anyhow::Ok(None);
        }
        records::answer_suggestion(
            tx,
            id,
            Pending,
            Accepting,
            Some(person),
            Some(&Utc::now().to_rfc3339()),
            Some(&baseline.0),
        )
        .map(Some)
    })
}

fn replace(
    ctx: &PlanContext,
    live: &Live,
    row: &SuggestionRow,
    edit: &Edit,
    person: &PersonId,
) -> Result<Option<crate::plan_server::live::docs::EditBatch>> {
    let author = Author::Suggestion {
        suggester: edit.suggester.clone(),
        accepted_by: person.clone(),
        thread: row.thread.clone(),
    };
    passage::require_unlocked(ctx, &edit.anchor)?;
    // The range was read outside the entry lock; replace_from follows edits made since.
    live.docs.replace_from(
        path(&edit.anchor)?,
        author,
        &edit.text,
        edit.range.clone(),
        &edit.text[edit.range.clone()],
        &row.replacement,
    )
}

fn raced(ctx: &PlanContext, db: &Records, row: &SuggestionRow) -> Result<Outcome> {
    if db
        .read(|conn| records::suggestion(conn, &row.id))?
        .is_none_or(|s| s.state != Pending)
    {
        return Ok(Outcome::Answered);
    }
    let edit = read_edit(ctx, db, row)?;
    let current = edit.as_ref().map(|e| &e.text[e.range.clone()]);
    Ok(match decide_accept(current, &row.against_text, false) {
        AcceptDecision::Removed => Outcome::Removed,
        AcceptDecision::Confirm { now, then } => Outcome::ConfirmChanged { now, then },
        // The text changed away and back after our check; this press did not apply it.
        AcceptDecision::Apply => changed(&row.against_text, &row.against_text),
    })
}

fn pending_reply(db: &Records, id: &str, outcome: Outcome) -> Result<Outcome> {
    let pending = db
        .read(|conn| records::suggestion(conn, id))?
        .is_some_and(|s| s.state == Pending);
    Ok(if pending { outcome } else { Outcome::Answered })
}

fn release(db: &Records, id: &str) -> Result<()> {
    db.write(|tx| records::answer_suggestion(tx, id, Accepting, Pending, None, None, None))?;
    Ok(())
}

fn finish(
    ctx: &PlanContext,
    db: &Records,
    live: &Live,
    row: &SuggestionRow,
    anchor: &AnchorRow,
    person: &PersonId,
) -> Result<()> {
    let version = live
        .versions
        .get()
        .context("Versions unavailable.")?
        .pin_current(path(anchor)?, Author::Person(person.clone()))?;
    db.write(|tx| {
        // The decision shows in the inbox from this commit, so it is stamped here, under the
        // records lock, and not at the claim, which may predate a restart.
        let now = &Utc::now().to_rfc3339();
        ensure!(
            records::answer_suggestion(
                tx,
                &row.id,
                Accepting,
                Accepted,
                Some(person),
                Some(now),
                Some(&version.0)
            )?,
            "Suggestion already answered."
        );
        records::set_state(tx, &row.thread, records::ThreadState::Resolved, person, now)?;
        records::touch(tx, &row.thread, now)
    })?;
    publish_thread(ctx, &row.thread, Some(person));
    Ok(())
}

// Only recover claims preceding installation of this worker.
pub(super) fn interrupted(ctx: &PlanContext, started: &str) -> Result<Vec<String>> {
    Records::of(ctx)
        .context("Missing comment records.")?
        .read(|c| records::accepting_ids(c, started))
}

pub(super) fn settle(ctx: &PlanContext, live: &Live, id: &str) -> Result<()> {
    let db = Records::of(ctx).context("Missing comment records.")?;
    let Some(row) = db.read(|c| records::suggestion(c, id))? else {
        return Ok(());
    };
    if row.state != Accepting {
        return Ok(());
    }
    let anchor = db.read(|c| single_anchor(c, &row.thread))?;
    if replacement_survived(ctx, live, &row, &anchor)? {
        let by = row
            .answered_by
            .as_ref()
            .context("Interrupted claim lacks an accepter.")?;
        finish(ctx, &db, live, &row, &anchor, by)
    } else {
        release(&db, id)?;
        publish_thread(ctx, &row.thread, None);
        Ok(())
    }
}

fn replacement_survived(
    ctx: &PlanContext,
    live: &Live,
    row: &SuggestionRow,
    anchor: &AnchorRow,
) -> Result<bool> {
    if anchor.placement == AnchorPlacement::DocumentRemoved {
        return Ok(false);
    }
    let Some(text) = current_text(ctx, &anchor.doc_path)? else {
        return Ok(false);
    };
    let extent = anchor.anchor_start..anchor.anchor_end;
    if anchor.placement == AnchorPlacement::Anchored
        && text.get(extent.clone()) == Some(&row.replacement)
    {
        return Ok(true);
    }
    let Some(id) = &row.version else {
        return Ok(false);
    };
    let versions = live.versions.get().context("Versions unavailable.")?;
    let before = versions.text_at(path(anchor)?, &VersionId(id.clone()))?;
    // The durable coordinates may still refer to the version before the claim's baseline.
    let range = if anchor.placement == AnchorPlacement::Anchored
        && anchor.anchor_version.is_some()
        && anchor.anchor_version.as_ref() != Some(id)
    {
        let Some(range) = passage::passage_range(ctx, anchor, &before)? else {
            return Ok(false);
        };
        range
    } else {
        extent
    };
    Ok(holds(
        range,
        anchor.placement,
        &text,
        &before,
        &row.replacement,
    ))
}

fn holds(
    range: std::ops::Range<usize>,
    placement: AnchorPlacement,
    text: &str,
    before: &str,
    replacement: &str,
) -> bool {
    // When the follower has not seen the edit, its old extent need not fit the new passage.
    if before.get(range.clone()).is_none() || before == text {
        return false;
    }
    let mut after = before.to_owned();
    after.replace_range(range.clone(), replacement);
    if after == text {
        return true;
    }
    if replacement.is_empty() && placement == AnchorPlacement::PassageRemoved {
        return true;
    }
    use crate::plan_server::live::text::position::{map_range_hunks, MappedRange};
    let edits = crate::plan_server::live::text::diff::hunks(before, text);
    match map_range_hunks(&edits, range) {
        MappedRange::Moved(r) | MappedRange::Kept(r) => text.get(r) == Some(replacement),
        MappedRange::Removed => replacement.is_empty(),
    }
}

#[cfg(test)]
#[path = "suggest_tests.rs"]
mod tests;

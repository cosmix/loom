//! Prompt ownership follows the asker's room presence, including the disconnect grace.
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Transaction};

use super::{
    prompts,
    records::*,
    room,
    worker::{now, Worker},
};
use crate::plan_server::{
    collab::events::{CollabEvent, CollabEvents, CollabKind},
    context::PlanContext,
    hosted::identity::{Person, PersonId},
    ids::ConnId,
    records::{people, Records},
    web_fetch,
    wire::{
        chat::{PromptView, RoomFrame},
        hosted::PersonView,
    },
};
use crate::plan_session::{
    bridge::BridgeError,
    model::{DenyReason, Item, PermissionStatus},
};

pub(super) fn profile(store: &Records, id: &PersonId) -> Result<PersonView> {
    Ok(people::get(store, id)?
        .as_ref()
        .map(PersonView::from)
        .unwrap_or_else(|| PersonView {
            id: id.0.clone(),
            display_name: super::local::unrecorded_name(&id.0, people::UNNAMED),
            email: None,
            avatar: None,
        }))
}

fn emit(ctx: &PlanContext, row: &PromptRow, open: bool) {
    let (chat, request, asker) = (row.chat.clone(), row.id.clone(), row.asker.clone());
    let kind = if open {
        CollabKind::PromptOpened {
            chat,
            request,
            asker,
        }
    } else {
        CollabKind::PromptClosed {
            chat,
            request,
            asker,
        }
    };
    CollabEvents::of(ctx).emit(
        ctx,
        CollabEvent {
            feature: row.feature.clone(),
            actor: row.answered_by.clone(),
            kind,
        },
    );
}

pub(super) fn publish(
    ctx: &PlanContext,
    store: &Records,
    row: &PromptRow,
    open: bool,
) -> Result<()> {
    let view = PromptView {
        chat: row.chat.clone(),
        request_id: row.id.clone(),
        turn: row.turn.clone(),
        asker: profile(store, &row.asker)?,
        card: serde_json::from_str(&row.card_json)?,
        answer: row.answer,
        answered_by: row
            .answered_by
            .as_ref()
            .map(|id| profile(store, id))
            .transpose()?,
        note: row.note.clone(),
    };
    room::broadcast(ctx, &row.chat, RoomFrame::Prompt(view));
    emit(ctx, row, open);
    Ok(())
}

pub(super) fn raise(ctx: &PlanContext, store: &Records) -> Result<()> {
    for row in store.read(open_prompts)? {
        if row.raised_at.is_some() || asker_present(ctx, &row.chat, &row.asker) {
            continue;
        }
        let changed = store.write(|tx| -> Result<_> { Ok(tx.execute(
            "UPDATE chat_prompts SET raised_at=?2 WHERE id=?1 AND answer IS NULL AND raised_at IS NULL",
            [&row.id, &now()])?) })?;
        if changed != 0 {
            emit(ctx, &row, true);
        }
    }
    Ok(())
}

fn resolution(status: PermissionStatus, reason: Option<DenyReason>) -> Option<PromptAnswer> {
    match (status, reason) {
        (PermissionStatus::Pending, _) => None,
        (PermissionStatus::Allowed, _) => Some(PromptAnswer::Allowed),
        (_, Some(DenyReason::Timeout)) => Some(PromptAnswer::Timeout),
        (_, Some(DenyReason::Interrupt)) => Some(PromptAnswer::Stopped),
        (_, Some(DenyReason::SessionEnded | DenyReason::ServerStopping)) => {
            Some(PromptAnswer::Withdrawn)
        }
        _ => Some(PromptAnswer::Denied),
    }
}

fn register_card(
    tx: &Transaction<'_>,
    chat_id: &str,
    key: &str,
    request_id: &str,
    tool: &str,
    card: &str,
) -> Result<bool> {
    let Some(turn) = turns(tx, chat_id)?
        .into_iter()
        .find(|t| t.turn_key.as_deref() == Some(key))
    else {
        return Ok(false);
    };
    let room = chat(tx, chat_id)?.context("Room missing")?;
    insert_prompt(
        tx,
        &NewPrompt {
            id: request_id.into(),
            chat: room.id,
            feature: room.feature,
            turn: turn.id,
            asker: turn.asker,
            tool: tool.into(),
            card_json: card.into(),
            opened_at: now(),
        },
    )?;
    Ok(true)
}

fn update_card(
    tx: &Transaction<'_>,
    chat_id: &str,
    request_id: &str,
    card: String,
) -> Result<Option<PromptRow>> {
    let Some(mut row) = open_prompts(tx)?
        .into_iter()
        .find(|r| r.id == request_id && r.chat == chat_id)
    else {
        tx.execute(
            "UPDATE chat_prompts SET card_json=?3 WHERE id=?1 AND chat=?2",
            params![request_id, chat_id, card],
        )?;
        return Ok(None);
    };
    row.card_json = card;
    tx.execute(
        "UPDATE chat_prompts SET card_json=?2 WHERE id=?1",
        [&row.id, &row.card_json],
    )?;
    Ok(Some(row))
}

fn asker_present(ctx: &PlanContext, chat: &str, asker: &PersonId) -> bool {
    room::people(ctx, chat).iter().any(|p| p.id == asker.0)
}

pub(super) fn card(
    worker: &Worker,
    ctx: &PlanContext,
    chat_id: &str,
    session: &str,
    turn_id: &str,
    item: &Item,
) -> Result<()> {
    let Item::Permission {
        request_id,
        tool,
        status,
        deny_reason,
        ..
    } = item
    else {
        return Ok(());
    };
    let key = format!("{session}/{turn_id}");
    let card = serde_json::to_string(item)?;
    let result = worker.store.write(|tx| -> Result<_> {
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM chat_prompts WHERE id=?1)",
            [request_id],
            |r| r.get(0),
        )?;
        if !exists && !register_card(tx, chat_id, &key, request_id, tool, &card)? {
            return Ok(None);
        }
        let Some(mut row) = update_card(tx, chat_id, request_id, card)? else {
            return Ok(None);
        };
        row.answer = resolution(*status, *deny_reason);
        if let Some(answer) = row.answer {
            prompts::record_answer(tx, request_id, answer, None, None, &now())?;
        } else if exists {
            return Ok(None);
        } else if !asker_present(ctx, chat_id, &row.asker) {
            tx.execute(
                "UPDATE chat_prompts SET raised_at=?2 WHERE id=?1 AND raised_at IS NULL",
                [&row.id, &now()],
            )?;
        }
        Ok(Some(row))
    })?;
    if let Some(row) = result {
        publish(ctx, &worker.store, &row, row.answer.is_none())?;
    }
    Ok(())
}

pub(super) fn close_turn(tx: &Transaction<'_>, turn: &TurnRow, at: &str) -> Result<Vec<PromptRow>> {
    let mut closed = Vec::new();
    for mut row in open_prompts(tx)?.into_iter().filter(|r| r.turn == turn.id) {
        let answer = if turn.stopped_by.is_some() {
            PromptAnswer::Stopped
        } else {
            PromptAnswer::TurnEnded
        };
        if prompts::record_answer(tx, &row.id, answer, None, None, at)? {
            row.answer = Some(answer);
            closed.push(row);
        }
    }
    Ok(closed)
}

/// How far an allowed prompt reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Grant {
    Once,
    /// The session's later fetches too.
    SessionFetches,
    /// The card's host goes on the allowlist (a solo planner's "Always allow").
    Host,
}

pub(super) struct Answer {
    pub id: String,
    pub allow: bool,
    pub grant: Grant,
    pub note: Option<String>,
}

impl Worker {
    pub(super) fn answer(
        &self,
        ctx: &PlanContext,
        conn: ConnId,
        by: &Person,
        room: &ChatRecord,
        answer: Answer,
    ) -> Result<()> {
        let role = ctx
            .access()
            .role_of(by, &room.feature)
            .context("No feature here.")?;
        let session = room.session.as_deref().context("already answered")?;
        let value = if answer.allow {
            PromptAnswer::Allowed
        } else {
            PromptAnswer::Denied
        };
        let row = self.store.write(|tx| -> Result<_> {
            let mut row = open_prompts(tx)?
                .into_iter()
                .find(|r| r.id == answer.id && r.chat == room.id)
                .context("already answered")?;
            ensure!(
                room::can_answer(ctx, conn, by, &row, role),
                "You cannot answer this prompt."
            );
            ensure!(
                answer.grant == Grant::Once || row.tool == "WebFetch",
                "Only a web fetch can be allowed this way."
            );
            ensure!(
                prompts::record_answer(
                    tx,
                    &row.id,
                    value,
                    Some(&by.id),
                    answer.note.as_deref(),
                    &now()
                )?,
                "already answered"
            );
            row.answer = Some(value);
            row.answered_by = Some(by.id.clone());
            row.note = answer.note.clone();
            Ok(row)
        })?;
        self.send_answer(ctx, session, &row.id, answer)?;
        publish(ctx, &self.store, &row, false)
    }

    fn send_answer(
        &self,
        ctx: &PlanContext,
        session: &str,
        request_id: &str,
        answer: Answer,
    ) -> Result<()> {
        let result = match answer.grant {
            Grant::SessionFetches => self.bridge.grant_fetches(session, request_id),
            Grant::Host => self.allow_host(ctx, session, request_id),
            Grant::Once => {
                self.bridge
                    .answer_permission(session, request_id, answer.allow, answer.note)
            }
        };
        if let Err(error) = result {
            // The bridge may have timed out the card while this request was in the channel.
            // Let its queued resolution supply the actual outcome.
            self.store.write(|tx| -> Result<_> {
                tx.execute("UPDATE chat_prompts SET answer=NULL, answered_at=NULL, answered_by=NULL, note=NULL WHERE id=?1",
                    [request_id])?;
                Ok(())
            })?;
            return Err(error.into());
        }
        Ok(())
    }

    /// The host the server reads from the card's URL goes on the allowlist, then every open
    /// fetch card the rules now cover is answered, this one included.
    fn allow_host(
        &self,
        ctx: &PlanContext,
        session: &str,
        request_id: &str,
    ) -> Result<(), BridgeError> {
        let host = self.bridge.fetch_host(session, request_id)?;
        web_fetch::settings(ctx)
            .allow_host(&host)
            .map_err(BridgeError::Refused)?;
        self.bridge.answer_fetches(session)
    }
}

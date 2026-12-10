//! Claim one durable message, then call the bridge with the database unlocked.
use anyhow::{Context, Result};
use rusqlite::{params, OptionalExtension, Transaction};
use std::sync::{mpsc, Arc, PoisonError};

use super::{
    opening::{with_opening_offer, OpeningBudget},
    oplog, presence,
    queue_head::{reserve, Head},
    records::*,
    room,
    worker::{now, Worker},
};
use crate::plan_server::context::PlanContext;
use crate::plan_session::{
    bridge::SendOutcome,
    model::{Item, NoticeKind, SessionState},
};
use crate::planning::guidance::StartError;

pub(super) fn turn_outcome(row: &TurnRow, failed: bool) -> TurnOutcome {
    if row.stopped_by.is_some() {
        TurnOutcome::Stopped
    } else if failed {
        TurnOutcome::Failed
    } else {
        TurnOutcome::Finished
    }
}

fn has_api_error(items: Option<&[Item]>) -> bool {
    items.is_some_and(|items| {
        items.iter().any(|item| {
            matches!(
                item,
                Item::Notice {
                    kind: NoticeKind::ApiError,
                    ..
                }
            )
        })
    })
}

/// An API error notice that joined the ended turn `key` after its Stop: the turn fails as it
/// would have had the notice been read before the Stop (`turn_outcome`).
fn fail_ended_turn(tx: &Transaction<'_>, chat: &str, key: &str, items_json: &str) -> Result<()> {
    let ended = turns(tx, chat)?
        .into_iter()
        .find(|t| t.turn_key.as_deref() == Some(key) && t.outcome == TurnOutcome::Finished);
    let Some(row) = ended else {
        return Ok(());
    };
    let outcome = turn_outcome(&row, true);
    if outcome != row.outcome {
        let (ended_at, stopped_by) = (row.ended_at.as_deref(), row.stopped_by.as_ref());
        update_turn(tx, &row.id, outcome, ended_at, stopped_by, items_json)?;
    }
    Ok(())
}

impl Worker {
    pub(super) fn deliver(&self, ctx: &Arc<PlanContext>, id: &str) -> Result<()> {
        ctx.refuse_if_stopping().map_err(anyhow::Error::msg)?;
        self.require_claude(ctx, id)?;
        let room = self
            .store
            .read(|db| chat(db, id))?
            .context("No feature here.")?;
        if let Some(session) = &room.session {
            if !self
                .bridge
                .sessions()
                .iter()
                .any(|(s, _, state)| s == session && *state == SessionState::Idle)
            {
                return Ok(());
            }
        }
        let opening = OpeningBudget::for_chat(ctx, &room)?;
        let (head, returned) = self.store.write(|tx| reserve(tx, id, &opening))?;
        if !returned.is_empty() {
            super::queue::returned(ctx, id, returned);
            let _ = room::changed(ctx, id);
        }
        let Some(mut head) = head else {
            return Ok(());
        };
        // Launch with the offer reserved in the paste budget. The room keeps its stored offer.
        head.chat.offer = opening.offer;
        self.send_reserved(ctx, head)
    }

    /// A new solo chat that may not launch waits as Idle with its message queued, as one whose
    /// launch the bridge refused does.
    fn require_claude(&self, ctx: &PlanContext, id: &str) -> Result<()> {
        let Err(why) = ctx.refuse_claude() else {
            return Ok(());
        };
        if !ctx.is_hosted() {
            self.store.write(|tx| -> Result<_> {
                tx.execute(
                    "UPDATE chats SET state='idle'
                     WHERE id=?1 AND session IS NULL AND state='starting'",
                    [id],
                )?;
                Ok(())
            })?;
            let _ = room::changed(ctx, id);
        }
        Err(anyhow::Error::msg(why))
    }

    fn send_reserved(&self, ctx: &Arc<PlanContext>, head: Head) -> Result<()> {
        let id = &head.chat.id;
        #[cfg(test)]
        if let Some(hook) = &self.before_send {
            hook();
        }
        let (session, item) = match self.send(ctx, &head) {
            Ok(link) => link,
            Err(error) => {
                if let Some(session) = &head.chat.session {
                    self.attribute(session, id, None);
                }
                // A room whose first launch failed has no session; it waits for the next
                // addressed message as Idle instead of showing Starting forever.
                let launch_failed =
                    head.chat.session.is_none() && head.chat.state == ChatState::Starting;
                self.store.write(|tx| -> Result<_> {
                    set_message_state(tx, id, &head.message.id, MessageState::Queued)?;
                    if launch_failed {
                        set_chat_state(tx, id, ChatState::Idle)?;
                    }
                    Ok(())
                })?;
                room::publish_queue(ctx, id);
                if launch_failed {
                    let _ = room::changed(ctx, id);
                }
                return Err(error);
            }
        };
        self.store.write(|tx| -> Result<_> {
            set_chat_session(tx, id, Some(&session))?;
            tx.execute(
                "UPDATE chat_messages SET bridge_session=?2, bridge_item=?3 WHERE id=?1",
                params![head.message.id, session, item],
            )
            .context("link room delivery")?;
            Ok(())
        })?;
        room::message_state(ctx, id, &head.message.id, MessageState::WaitingForClaude);
        Ok(())
    }

    fn send(&self, ctx: &Arc<PlanContext>, head: &Head) -> Result<(String, Option<String>)> {
        if let Some(session) = &head.chat.session {
            self.attribute(session, &head.chat.id, Some(head.message.author.clone()));
            let outcome = self
                .bridge
                .send(session, head.text.clone(), head.attachments.clone())?;
            let item = match outcome {
                SendOutcome::Queued { queue_id } => queue_id,
                SendOutcome::Delivering { item_id } => item_id,
            };
            return Ok((session.clone(), Some(item)));
        }
        let session = with_opening_offer(head.chat.state, head.chat.offer.as_deref(), |offer| {
            let room = ChatRecord {
                offer: offer.map(str::to_owned),
                ..head.chat.clone()
            };
            self.launch(ctx, &room, head)
        })?;
        Ok((session, None))
    }

    fn launch(&self, ctx: &Arc<PlanContext>, room: &ChatRecord, head: &Head) -> Result<String> {
        // The opening receives its item id at paste time. Install attribution before the
        // driver can observe a ready session and run its pins.
        let mut req = (self.start)(ctx, room, head.text.clone())?;
        let guidance = req.guidance;
        let map = self.attribution.clone();
        let owner = (head.chat.id.clone(), Some(head.message.author.clone()));
        // The bridge formats guidance failures as text. Keep the typed offer refusal
        // if the checklist changed since this opening was budgeted.
        let (send_error, start_error) = mpsc::sync_channel(1);
        req.guidance = Box::new(move |dir| {
            let launch = guidance(dir).inspect_err(|error| {
                if let Some(reason @ StartError::NotOffered(_)) = error.downcast_ref::<StartError>()
                {
                    let _ = send_error.send(reason.clone());
                }
            })?;
            let session = dir
                .path()
                .file_name()
                .and_then(|name| name.to_str())
                .context("missing session id")?;
            map.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(session.into(), owner);
            Ok(launch)
        });
        self.bridge.start_session(req).map_err(|error| {
            start_error
                .try_recv()
                .map_or_else(|_| error.into(), anyhow::Error::from)
        })
    }

    pub(super) fn waiting(
        &self,
        ctx: &PlanContext,
        chat: &str,
        session: &str,
        state: MessageState,
    ) -> Result<()> {
        let id: Option<String> = self.store.write(|tx| -> Result<_> {
            Ok(tx.query_row(
            "UPDATE chat_messages SET state=?3 WHERE chat=?1 AND bridge_session=?2 AND turn IS NULL
             AND state IN ('delivered','waiting_for_claude') RETURNING id",
            [chat, session, state.as_str()], |r| r.get(0)).optional()?)
        })?;
        if let Some(id) = id {
            room::message_state(ctx, chat, &id, state);
        }
        Ok(())
    }

    /// A self-started turn has no message to link on TurnStarted. Give its first
    /// permission card a durable owner, and retain its items when it ends.
    pub(super) fn ensure_turn(
        &self,
        ctx: &PlanContext,
        chat: &str,
        session: &str,
        turn: &str,
    ) -> Result<()> {
        let exists: bool = self.store.read(|db| {
            db.query_row(
                "SELECT EXISTS(SELECT 1 FROM chat_turns WHERE chat=?1 AND turn_key=?2)",
                params![chat, format!("{session}/{turn}")],
                |row| row.get(0),
            )
        })?;
        if !exists {
            self.started(ctx, chat, session, turn, None)?;
        }
        Ok(())
    }

    pub(super) fn started(
        &self,
        ctx: &PlanContext,
        chat_id: &str,
        session: &str,
        turn: &str,
        item: Option<&str>,
    ) -> Result<()> {
        let key = format!("{session}/{turn}");
        let snapshot = self.bridge.chat_snapshot_of(session);
        let live = snapshot
            .as_ref()
            .and_then(|s| s.turns.iter().find(|t| t.id == turn));
        let turn = self.store.write(|tx| {
            super::local_delivery::record_turn(tx, chat_id, session, key, item, live)
        })?;
        oplog::started(ctx, &turn);
        if !turn.message.is_empty() {
            room::message_state(ctx, chat_id, &turn.message, MessageState::Delivered);
        }
        room::refresh_snapshot(ctx, chat_id)?;
        // A delivered message is now said, so the list's last line may change.
        room::changed(ctx, chat_id)
    }

    fn items(&self, session: &str, turn: &str) -> Option<Vec<Item>> {
        self.bridge
            .chat_snapshot_of(session)?
            .turns
            .into_iter()
            .find(|t| t.id == turn)
            .map(|t| t.items)
    }

    /// Store the turn's live items; returns the chat of an ended turn they changed.
    pub(super) fn write_items(&self, session: &str, turn: &str) -> Result<Option<String>> {
        let Some(items) = self.items(session, turn) else {
            return Ok(None);
        };
        let json = serde_json::to_string(&items)?;
        let key = format!("{session}/{turn}");
        let failed = has_api_error(Some(&items));
        self.store.write(|tx| -> Result<_> {
            let chat = set_turn_items(tx, &key, &json)?;
            match chat.as_deref() {
                Some(chat) if failed => fail_ended_turn(tx, chat, &key, &json)?,
                _ => {}
            }
            Ok(chat)
        })
    }

    /// `write_items`, then publish a room whose ended turn gained records read after its Stop:
    /// its stored reply and the chat's last activity changed.
    pub(super) fn store_items(&self, ctx: &PlanContext, session: &str, turn: &str) -> Result<()> {
        let Some(chat) = self.write_items(session, turn)? else {
            return Ok(());
        };
        let published = room::refresh_snapshot(ctx, &chat).and_then(|()| room::changed(ctx, &chat));
        if let Err(error) = published {
            tracing::warn!(%error, %chat, "could not publish a turn's late items");
        }
        Ok(())
    }

    pub(super) fn state(
        &self,
        ctx: &Arc<PlanContext>,
        chat: &str,
        state: SessionState,
    ) -> Result<()> {
        let value = match state {
            SessionState::Starting => ChatState::Starting,
            SessionState::Idle => ChatState::Idle,
            SessionState::Working => ChatState::Working,
            SessionState::Permission => ChatState::NeedsAnswer,
            SessionState::Ending => ChatState::WrappingUp,
            _ => return Ok(()),
        };
        self.store.write(|tx| -> Result<_> {
            tx.execute(
                "UPDATE chats SET state=?2 WHERE id=?1 AND state NOT IN ('ended','wrapping_up')",
                [chat, value.as_str()],
            )?;
            Ok(())
        })?;
        room::changed(ctx, chat)?;
        if state == SessionState::Idle && !ctx.is_stopping() {
            self.deliver(ctx, chat)?;
        }
        Ok(())
    }

    pub(super) fn ended(
        &self,
        ctx: &Arc<PlanContext>,
        chat: &str,
        session: &str,
        turn: &str,
    ) -> Result<()> {
        let key = format!("{session}/{turn}");
        let at = now();
        let items = self.items(session, turn);
        let failed = has_api_error(items.as_deref());
        let record = self.store.write(|tx| -> Result<_> {
            let Some(row) = turns(tx, chat)?
                .into_iter()
                .find(|t| t.turn_key.as_ref() == Some(&key) && t.outcome == TurnOutcome::Running)
            else {
                return Ok(None);
            };
            let outcome = turn_outcome(&row, failed);
            let json = items.as_ref().map(serde_json::to_string).transpose()?;
            update_turn(
                tx,
                &row.id,
                outcome,
                Some(&at),
                row.stopped_by.as_ref(),
                json.as_ref().unwrap_or(&row.items_json),
            )?;
            let prompts = presence::close_turn(tx, &row, &at)?;
            Ok(Some((row, outcome, prompts)))
        })?;
        if let Some((turn, outcome, prompts)) = record {
            oplog::ended(ctx, &turn, &at, outcome);
            if !turn.message.is_empty() {
                self.attribute(session, chat, None);
            }
            for prompt in prompts {
                presence::publish(ctx, &self.store, &prompt, false)?;
            }
            room::refresh_snapshot(ctx, chat)?;
        }
        if !ctx.is_stopping() {
            self.deliver(ctx, chat)?;
        }
        Ok(())
    }
}

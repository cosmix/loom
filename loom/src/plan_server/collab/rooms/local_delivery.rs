//! Link room messages to pasted items, delivery outcomes and confirmed turns.
use anyhow::{Context, Result};
use rusqlite::{params, OptionalExtension, Transaction};
use std::sync::{Arc, PoisonError};

use super::{
    queue,
    records::{self, MessageState, NewTurn, TurnOutcome},
    room,
    worker::{now, Worker},
};
use crate::plan_server::{context::PlanContext, hosted::identity::PersonId};
use crate::plan_session::{
    commands::CommandClass,
    input::slash_line,
    model::{Delivery, Item, Origin, Turn},
};

pub(super) struct SentItem {
    id: String,
    message: String,
    local: bool,
}

impl Worker {
    /// The bridge assigns an opening its generated user item id at paste time. A split
    /// guidance/typed opening confirms the last of those items. Ordinary sends retain q- ids.
    pub(super) fn delivery_item(
        &mut self,
        ctx: &Arc<PlanContext>,
        chat: &str,
        session: &str,
        item: &Item,
    ) -> Result<()> {
        let Item::User {
            id,
            text,
            delivery,
            origin,
            ..
        } = item
        else {
            return Ok(());
        };
        if *origin == Some(Origin::Closing) {
            return Ok(());
        }
        if *delivery == Delivery::Sent {
            self.link_sent_item(session, chat, id, text)?;
            return Ok(());
        }
        let settles = self.sent_items.get(session).is_some_and(|sent| {
            &sent.id == id
                && (*delivery == Delivery::Undelivered
                    || (sent.local && *delivery == Delivery::Delivered))
        });
        if settles {
            if let Some(sent) = self.sent_items.remove(session) {
                self.finish_item(ctx, chat, session, &sent.message, *delivery)?;
            }
        }
        Ok(())
    }

    fn finish_item(
        &self,
        ctx: &Arc<PlanContext>,
        chat: &str,
        session: &str,
        message: &str,
        delivery: Delivery,
    ) -> Result<()> {
        if delivery == Delivery::Undelivered {
            let returned = self.store.write(|tx| -> Result<_> {
                let row = records::queued(tx, chat)?
                    .into_iter()
                    .find(|r| r.id == message);
                row.map(|r| queue::reclaim(tx, chat, message, &r.author, &now()))
                    .transpose()
            })?;
            let Some(text) = returned else {
                return Ok(());
            };
            queue::returned(ctx, chat, vec![text]);
            let _ = room::changed(ctx, chat);
        } else {
            let changed = self.store.write(|tx| {
                tx.execute(
                    "UPDATE chat_messages SET state='delivered', bridge_session=NULL
                    WHERE id=?1 AND bridge_session=?2 AND turn IS NULL
                    AND state IN ('waiting_for_claude','delivered')",
                    [message, session],
                )
            })?;
            if changed == 0 {
                return Ok(());
            }
            room::message_state(ctx, chat, message, MessageState::Delivered);
        }
        self.attribute(session, chat, None);
        if !ctx.is_stopping() {
            self.deliver(ctx, chat)?;
        }
        Ok(())
    }

    fn link_sent_item(&mut self, session: &str, chat: &str, id: &str, text: &str) -> Result<()> {
        let message: Option<String> = self.store.write(|tx| {
            tx.query_row(
                "UPDATE chat_messages SET bridge_item=CASE WHEN bridge_item IS NULL
                OR bridge_item LIKE 's-%' THEN ?3 ELSE bridge_item END
                WHERE chat=?1 AND bridge_session=?2 AND turn IS NULL
                AND state IN ('waiting_for_claude','delivered') RETURNING id",
                [chat, session, id],
                |r| r.get(0),
            )
            .optional()
        })?;
        let Some(message) = message else {
            return Ok(());
        };
        let local = slash_line(text).is_some_and(|(name, _)| {
            self.bridge.command_cell(session).is_some_and(|table| {
                table
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .lookup(name)
                    .is_some_and(|entry| entry.class == CommandClass::RunWithHandling)
            })
        });
        self.sent_items.insert(
            session.into(),
            SentItem {
                id: id.into(),
                message,
                local,
            },
        );
        Ok(())
    }
}

pub(super) fn record_turn(
    tx: &Transaction<'_>,
    chat_id: &str,
    session: &str,
    key: String,
    item: Option<&str>,
    live: Option<&Turn>,
) -> Result<NewTurn> {
    let room = records::chat(tx, chat_id)?.context("Room missing")?;
    // A timed-out head keeps its bridge link until a late submit, Stop or session end.
    let confirmed = tx.query_row(
        "SELECT id, author FROM chat_messages WHERE chat=?1 AND bridge_session=?2
         AND bridge_item=?3 AND turn IS NULL AND state IN ('waiting_for_claude','delivered','returned')",
        params![chat_id, session, item],
        |row| Ok((row.get(0)?, PersonId(row.get(1)?))),
    ).optional().context("find confirmed room delivery")?;
    // The records and wire require a string message id. An empty id leaves
    // a self-started turn unlinked, with the room starter owning its cards.
    let (message, asker) = confirmed.unwrap_or_else(|| (String::new(), room.started_by));
    let turn = NewTurn {
        id: uuid::Uuid::new_v4().to_string(),
        chat: room.id,
        feature: room.feature,
        message,
        asker,
        turn_key: Some(key),
        outcome: TurnOutcome::Running,
        started_at: live.map(|t| t.started_at.clone()).unwrap_or_else(now),
        items_json: serde_json::to_string(live.map_or(&[][..], |t| t.items.as_slice()))?,
    };
    records::insert_turn(tx, &turn)?;
    if !turn.message.is_empty() {
        tx.execute(
            "UPDATE chat_messages SET state='delivered', turn=?2 WHERE id=?1",
            params![turn.message, turn.id],
        )?;
        tx.execute(
            "DELETE FROM chat_returned WHERE chat=?1 AND message=?2",
            params![turn.chat, turn.message],
        )?;
    }
    Ok(turn)
}

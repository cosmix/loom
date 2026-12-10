//! Durable queue transitions. The room worker cancels any waiting bridge item first.

use anyhow::{Context, Result};
use rusqlite::Transaction;

use super::{
    local,
    records::{self, MessageRow, MessageState, ReturnedRow},
    room,
    worker::{now, Worker},
};
use crate::plan_server::{
    context::PlanContext,
    hosted::{
        access::Action,
        identity::{Person, PersonId},
    },
    wire::chat::RoomFrame,
};
use crate::plan_session::bridge::BridgeError;

pub use crate::plan_server::wire::chat::ReturnedText;

pub fn return_on_stop(tx: &Transaction<'_>, chat: &str, now: &str) -> Result<Vec<ReturnedText>> {
    let owner = records::chat(tx, chat)?.context("No feature here.")?;
    let texts = records::queued(tx, chat)?
        .into_iter()
        .map(|row| return_text(tx, &owner.feature, row, now))
        .collect::<Result<Vec<_>>>()?;
    tx.execute(
        "UPDATE chat_messages SET bridge_session=NULL
         WHERE chat=?1 AND state='returned' AND bridge_session IS NOT NULL",
        [chat],
    )
    .context("retire stopped room deliveries")?;
    Ok(texts)
}

pub(super) fn return_text(
    tx: &Transaction<'_>,
    feature: &str,
    row: MessageRow,
    now: &str,
) -> Result<ReturnedText> {
    records::set_message_state(tx, &row.chat, &row.id, MessageState::Returned)?;
    let returned = ReturnedRow {
        chat: row.chat,
        feature: feature.into(),
        person: row.author,
        message: row.id,
        text: row.text,
        at: now.into(),
    };
    records::insert_returned(tx, &returned)?;
    Ok(ReturnedText::from(returned))
}

impl From<ReturnedRow> for ReturnedText {
    fn from(row: ReturnedRow) -> Self {
        Self {
            person: row.person,
            message: row.message,
            text: row.text,
        }
    }
}

fn own_message(tx: &Transaction<'_>, chat: &str, id: &str, by: &PersonId) -> Result<MessageRow> {
    records::queued(tx, chat)?
        .into_iter()
        .find(|row| row.id == id && row.author == *by)
        .context("This is not one of your queued messages.")
}

pub fn withdraw(tx: &Transaction<'_>, chat: &str, id: &str, by: &PersonId) -> Result<()> {
    own_message(tx, chat, id, by)?;
    records::set_message_state(tx, chat, id, MessageState::Withdrawn)
}

pub fn reclaim(
    tx: &Transaction<'_>,
    chat: &str,
    id: &str,
    by: &PersonId,
    now: &str,
) -> Result<ReturnedText> {
    let owner = records::chat(tx, chat)?.context("No feature here.")?;
    return_text(tx, &owner.feature, own_message(tx, chat, id, by)?, now)
}

pub(super) fn returned(ctx: &PlanContext, chat: &str, texts: Vec<ReturnedText>) {
    let mut recipients = std::collections::BTreeMap::new();
    for text in texts {
        room::broadcast(
            ctx,
            chat,
            RoomFrame::MessageState {
                chat: chat.into(),
                id: text.message.clone(),
                state: MessageState::Returned,
            },
        );
        recipients
            .entry(text.person.clone())
            .or_insert_with(Vec::new)
            .push(text);
    }
    for (author, texts) in recipients {
        let frame = room::frame(RoomFrame::Returned {
            chat: chat.into(),
            texts,
        });
        local::send_to_author(ctx, &author, &frame);
    }
    room::publish_queue(ctx, chat);
}

impl Worker {
    fn cancel(&self, row: &MessageRow, stop: bool) -> Result<bool> {
        let Some(session) = &row.bridge_session else {
            return Ok(false);
        };
        if let Some(item) = &row.bridge_item {
            match self.bridge.withdraw(session, item) {
                Ok(()) => {}
                Err(BridgeError::Refused(_)) if stop => {}
                Err(error) => return Err(error.into()),
            }
        } else if self.bridge.withdraw_opening(session)? {
            self.forget(session);
            return Ok(true);
        } else {
            anyhow::ensure!(stop, "The opening is already being delivered.");
        }
        if stop {
            match self.bridge.interrupt(session) {
                Ok(_) => {}
                Err(BridgeError::NotRunning) => {}
                Err(error) => return Err(error.into()),
            }
        }
        self.attribute(session, &row.chat, None);
        Ok(false)
    }

    pub(super) fn remove(
        &self,
        ctx: &std::sync::Arc<PlanContext>,
        by: &Person,
        chat: &records::ChatRecord,
        id: &str,
        take_back: bool,
    ) -> Result<()> {
        ctx.access()
            .require_for_id(by, Some(&chat.feature), Action::AddressClaude, true)
            .map_err(|why| {
                anyhow::anyhow!(crate::plan_server::hosted::access::denied_text(&why))
            })?;
        let row = self
            .store
            .read(|db| records::queued(db, &chat.id))?
            .into_iter()
            .find(|r| r.id == id && r.author == by.id)
            .context("This is not one of your queued messages.")?;
        let detached = self.cancel(&row, false)?;
        let text = self.store.write(|tx| -> Result<_> {
            if detached {
                records::set_chat_session(tx, &chat.id, None)?;
                records::set_chat_state(tx, &chat.id, records::ChatState::Idle)?;
            }
            if take_back {
                Ok(Some(reclaim(tx, &chat.id, id, &by.id, &now())?))
            } else {
                withdraw(tx, &chat.id, id, &by.id)?;
                Ok(None)
            }
        })?;
        if let Some(text) = text {
            returned(ctx, &chat.id, vec![text]);
        } else {
            room::message_state(ctx, &chat.id, id, MessageState::Withdrawn);
        }
        room::changed(ctx, &chat.id)?;
        if chat.session.is_some() {
            self.deliver(ctx, &chat.id)?;
        }
        Ok(())
    }

    pub(super) fn stop(
        &self,
        ctx: &PlanContext,
        by: &Person,
        chat: &records::ChatRecord,
    ) -> Result<()> {
        anyhow::ensure!(
            !matches!(
                chat.state,
                records::ChatState::WrappingUp | records::ChatState::Ended
            ),
            "This chat is ending"
        );
        let queue = self.store.read(|db| records::queued(db, &chat.id))?;
        anyhow::ensure!(
            chat.session.is_some() || !queue.is_empty(),
            "No turn to stop."
        );
        let mut detached = false;
        if let Some(waiting) = queue.iter().find(|r| r.bridge_session.is_some()) {
            detached = self.cancel(waiting, true)?;
        } else if let Some(session) = &chat.session {
            self.bridge.interrupt(session)?;
        }
        let texts = self.store.write(|tx| -> Result<_> {
            if detached { records::set_chat_session(tx, &chat.id, None)?; }
            tx.execute("UPDATE chat_turns SET stopped_by=COALESCE(stopped_by,?2) WHERE chat=?1 AND outcome='running'",
                [&chat.id, &by.id.0])?;
            records::set_chat_state(tx, &chat.id, records::ChatState::Stopped)?;
            return_on_stop(tx, &chat.id, &now())
        })?;
        let count = u32::try_from(texts.len())?;
        returned(ctx, &chat.id, texts);
        room::broadcast(
            ctx,
            &chat.id,
            RoomFrame::Stopped {
                chat: chat.id.clone(),
                by: by.into(),
                returned: count,
            },
        );
        room::changed(ctx, &chat.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::records::Records;
    use records::{insert_chat, insert_message, NewChat, NewMessage};

    fn seed(tx: &Transaction<'_>, by: &PersonId) -> Result<MessageRow> {
        let chat = insert_chat(
            tx,
            &NewChat {
                id: "room".into(),
                feature: "alpha".into(),
                plan: None,
                name: "Chat".into(),
                offer: None,
                started_by: by.clone(),
                started_at: "now".into(),
                start_client_id: None,
            },
        )?;
        insert_message(
            tx,
            &NewMessage {
                chat,
                feature: "alpha".into(),
                author: by.clone(),
                client_id: "one".into(),
                text: "my request".into(),
                attachments_json: "[]".into(),
                to_claude: true,
                mentions_json: "[]".into(),
                note: None,
                state: MessageState::Queued,
                at: "now".into(),
            },
        )
    }

    #[test]
    fn test_reclaim_and_withdraw_require_own_queued_message() -> Result<()> {
        let dir = tempfile::TempDir::new()?;
        let store = Records::open(dir.path(), &[records::SCHEMA])?;
        let by = PersonId("author".into());
        let other = PersonId("other".into());
        let row = store.write(|tx| seed(tx, &by))?;
        assert!(store
            .write(|tx| withdraw(tx, &row.chat, &row.id, &other))
            .is_err());
        assert!(store
            .write(|tx| reclaim(tx, &row.chat, &row.id, &other, "later"))
            .is_err());
        let returned = store.write(|tx| reclaim(tx, &row.chat, &row.id, &by, "later"))?;
        assert_eq!(returned.text, row.text);
        assert!(store
            .write(|tx| withdraw(tx, &row.chat, &row.id, &by))
            .is_err());
        assert!(store
            .write(|tx| return_on_stop(tx, &row.chat, "later"))?
            .is_empty());
        assert_eq!(
            store
                .write(|tx| records::take_returned(tx, &row.chat, &by))?
                .len(),
            1
        );
        Ok(())
    }
}

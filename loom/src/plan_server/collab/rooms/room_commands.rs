//! Commands that start, control or end a durable room.
use std::sync::Arc;

use anyhow::{bail, ensure, Context, Result};

use super::{
    post::Post,
    presence::{Answer, Grant},
    records::{self, ChatRecord, ChatState, NewChat},
    room::{broadcast, changed, in_room, require},
    worker::{now, Worker},
};
use crate::plan_server::{
    context::PlanContext,
    hosted::{
        access::{denied_text, Action, Target},
        identity::Person,
    },
    ids::ConnId,
    wire::chat::{ChatCommand, RoomFrame},
};
use crate::plan_session::bridge::{BridgeError, EndCause, EndMode};
use crate::planning::guidance::{opening::display_name, AuthoringStart};

/// Also in `refusal::REFUSALS`.
pub(super) const HOST_IS_THE_OPERATORS: &str = "Chosen by whoever runs this planner.";

fn fetch_answer(request_id: String, grant: Grant) -> Answer {
    Answer {
        id: request_id,
        allow: true,
        note: None,
        grant,
    }
}

fn control_chat(cmd: &ChatCommand) -> Result<&str> {
    use ChatCommand::*;
    match cmd {
        Reclaim { chat, .. }
        | Withdraw {
            chat: Some(chat), ..
        }
        | Interrupt {
            chat: Some(chat), ..
        }
        | End {
            chat: Some(chat), ..
        }
        | Permission {
            chat: Some(chat), ..
        }
        | AllowSessionFetches {
            chat: Some(chat), ..
        }
        | AllowFetchHost {
            chat: Some(chat), ..
        }
        | AskFetchesAgain {
            chat: Some(chat), ..
        } => Ok(chat),
        _ => bail!("Unknown room command."),
    }
}

impl Worker {
    pub(super) fn control(
        &self,
        ctx: &Arc<PlanContext>,
        conn: ConnId,
        by: &Person,
        cmd: ChatCommand,
    ) -> Result<()> {
        use ChatCommand::*;
        let chat = control_chat(&cmd)?;
        ctx.refuse_if_stopping().map_err(anyhow::Error::msg)?;
        let room = self
            .store
            .read(|db| records::chat(db, chat))?
            .context("No feature here.")?;
        let answer = match cmd {
            Reclaim { message, .. } => return self.remove(ctx, by, &room, &message, true),
            Withdraw { queue_id, .. } => return self.remove(ctx, by, &room, &queue_id, false),
            Interrupt { .. } => {
                require(ctx, by, &room.feature, Action::StopTurn)?;
                ensure!(in_room(ctx, conn, &room.id), "Open the room first.");
                return self.stop(ctx, by, &room);
            }
            End { .. } => return self.end_room(ctx, by, &room),
            Permission {
                request_id,
                allow,
                note,
                ..
            } => Answer {
                id: request_id,
                allow,
                note: note.map(|text| crate::plan_session::input::sanitize(&text)),
                grant: Grant::Once,
            },
            AllowSessionFetches { request_id, .. } => {
                fetch_answer(request_id, Grant::SessionFetches)
            }
            AllowFetchHost { request_id, .. } => {
                ensure!(!ctx.is_hosted(), HOST_IS_THE_OPERATORS);
                fetch_answer(request_id, Grant::Host)
            }
            AskFetchesAgain { .. } => return self.ask_again(ctx, by, &room),
            _ => bail!("Unknown room command."),
        };
        if answer.allow {
            ctx.refuse_claude().map_err(anyhow::Error::msg)?;
        }
        self.answer(ctx, conn, by, &room, answer)
    }

    pub(super) fn publish_end(&self, ctx: &PlanContext, chat: &str) -> Result<()> {
        let row = self
            .store
            .read(|db| records::chat(db, chat))?
            .context("Room missing")?;
        if let Some(cause) = row.end_cause.filter(|_| row.state == ChatState::Ended) {
            let by = row
                .ended_by
                .as_ref()
                .map(|id| super::presence::profile(&self.store, id))
                .transpose()?;
            broadcast(
                ctx,
                chat,
                RoomFrame::Ended {
                    chat: chat.into(),
                    by,
                    cause,
                },
            );
        }
        changed(ctx, chat)
    }

    /// "Ask again": the session's fetch grant ends.
    fn ask_again(&self, ctx: &PlanContext, by: &Person, room: &ChatRecord) -> Result<()> {
        ctx.access()
            .require_for_id(by, Some(&room.feature), Action::AnswerOwnPrompt, true)
            .map_err(|why| anyhow::anyhow!(denied_text(&why)))?;
        let session = room.session.as_deref().ok_or(BridgeError::NoSession)?;
        Ok(self.bridge.revoke_fetches(session)?)
    }

    fn end_room(&self, ctx: &PlanContext, by: &Person, room: &ChatRecord) -> Result<()> {
        require(ctx, by, &room.feature, Action::EndChat)?;
        ensure!(
            !matches!(room.state, ChatState::Ended | ChatState::WrappingUp),
            "This chat is ending"
        );
        let at = now();
        if let Some(session) = &room.session {
            self.bridge
                .end(session, EndMode::FinalWrite, EndCause::Holder)?;
        }
        let texts = self.store.write(|tx| -> Result<_> {
            if room.session.is_some() {
                tx.execute(
                    "UPDATE chats SET state='wrapping_up', ended_by=?2 WHERE id=?1",
                    [&room.id, &by.id.0],
                )?;
            } else {
                records::end_chat(tx, &room.id, Some(&by.id), &at, "holder")?;
            }
            super::queue::return_on_stop(tx, &room.id, &at)
        })?;
        super::queue::returned(ctx, &room.id, texts);
        self.publish_end(ctx, &room.id)
    }
}

impl Post {
    pub(super) fn start(&self, ctx: &PlanContext, person: &Person, now: &str) -> Result<NewChat> {
        let project = ctx.project();
        if let Some(plan) = &self.plan {
            ensure!(
                project.tree.plan(plan).and_then(|p| p.feature.as_ref()) == Some(&self.feature),
                "No feature here."
            );
        }
        let start = self
            .offer
            .as_deref()
            .map(|offer| AuthoringStart::from_offer_id(offer, &project, Some(&self.feature)))
            .transpose()?;
        match &start {
            Some(AuthoringStart::Kickoff { .. }) => bail!("Use the kickoff composer."),
            Some(
                AuthoringStart::Refine { target, .. }
                | AuthoringStart::Knowledge {
                    open_file: Some(target),
                },
            ) => {
                let docs_root = ctx.docs_root()?;
                ensure!(
                    Target::of_doc(&docs_root.path().join(target), &docs_root)
                        == Target::Feature(self.feature.clone()),
                    "No feature here."
                );
            }
            Some(AuthoringStart::Offer(offer))
                if offer.feature().is_some_and(|f| f != self.feature) =>
            {
                bail!("No feature here.")
            }
            _ => {}
        }
        Ok(NewChat {
            id: uuid::Uuid::new_v4().to_string(),
            feature: self.feature.clone(),
            plan: self.plan.clone(),
            name: display_name("chat", start.as_ref()),
            offer: self.offer.clone(),
            started_by: person.id.clone(),
            started_at: now.into(),
            start_client_id: Some(self.client_id.clone()),
        })
    }
}

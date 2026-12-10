//! End a bridge session's running turns and apply the end to its room.
use anyhow::Result;
use rusqlite::Transaction;

use super::{
    deliver::turn_outcome,
    oplog, presence,
    records::*,
    room,
    worker::{now, Worker},
};
use crate::plan_server::context::PlanContext;
use crate::plan_session::{bridge::EndCause, model::ChatSnapshot};

impl Worker {
    pub(super) fn finish_session(
        &self,
        ctx: &PlanContext,
        chat: &str,
        session: &str,
        cause: Option<EndCause>,
    ) -> Result<()> {
        let drain = cause == Some(EndCause::Draining) || (cause.is_none() && ctx.is_stopping());
        let dormant = super::restart::leaves_dormant(cause, ctx.is_stopping());
        let at = now();
        let snapshot = self.bridge.chat_snapshot_of(session);
        let (finished, prompts, returned) = self.store.write(|tx| -> Result<_> {
            let (finished, mut closed) =
                finish_session_turns(tx, chat, session, snapshot.as_ref(), drain, &at)?;
            // A chat left dormant keeps its queue for its next post.
            let returned = if dormant {
                Vec::new()
            } else {
                super::queue::return_on_stop(tx, chat, &at)?
            };
            let withdrawn =
                super::restart::on_session_end(tx, chat, cause, ctx.is_stopping(), &at)?;
            closed.extend(withdrawn);
            Ok((finished, closed, returned))
        })?;
        if !finished.is_empty() {
            room::refresh_snapshot(ctx, chat)?;
        }
        for (row, outcome) in finished {
            oplog::ended(ctx, &row, &at, outcome);
        }
        for row in prompts {
            presence::publish(ctx, &self.store, &row, false)?;
        }
        if !returned.is_empty() {
            super::queue::returned(ctx, chat, returned);
            let _ = room::changed(ctx, chat);
        }
        Ok(())
    }
}

type FinishedTurns = (Vec<(TurnRow, TurnOutcome)>, Vec<PromptRow>);

/// Ends every running turn of the chat; the prompts these turns closed come back for presence.
fn finish_session_turns(
    tx: &Transaction<'_>,
    chat: &str,
    session: &str,
    snapshot: Option<&ChatSnapshot>,
    drain: bool,
    at: &str,
) -> Result<FinishedTurns> {
    let mut finished = Vec::new();
    let mut closed = Vec::new();
    for turn in turns(tx, chat)? {
        if turn.outcome == TurnOutcome::Running {
            let outcome =
                finish_session_turn(tx, &turn, session, snapshot, drain, at, &mut closed)?;
            finished.push((turn, outcome));
        }
    }
    Ok((finished, closed))
}

fn finish_session_turn(
    tx: &Transaction<'_>,
    turn: &TurnRow,
    session: &str,
    snapshot: Option<&ChatSnapshot>,
    drain: bool,
    at: &str,
    closed: &mut Vec<PromptRow>,
) -> Result<TurnOutcome> {
    let items = snapshot.and_then(|s| {
        s.turns
            .iter()
            .find(|t| turn.turn_key.as_deref() == Some(&format!("{session}/{}", t.id)))
    });
    let json = items.map(|t| serde_json::to_string(&t.items)).transpose()?;
    if drain {
        if let Some(json) = &json {
            tx.execute(
                "UPDATE chat_turns SET items_json=?2 WHERE id=?1",
                [&turn.id, json],
            )?;
        }
        return Ok(TurnOutcome::InterruptedByRestart);
    }
    let outcome = turn_outcome(turn, true);
    closed.extend(presence::close_turn(tx, turn, at)?);
    update_turn(
        tx,
        &turn.id,
        outcome,
        Some(at),
        turn.stopped_by.as_ref(),
        json.as_ref().unwrap_or(&turn.items_json),
    )?;
    Ok(outcome)
}

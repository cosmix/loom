//! Room turns in the operator log.

use super::records::{NewTurn, TurnOutcome, TurnRow};
use crate::plan_server::hosted::oplog::{emit, OpEvent};

pub(super) fn started(turn: &NewTurn) {
    emit(&started_event(turn));
}

pub(super) fn ended(turn: &TurnRow, ended_at: &str, outcome: TurnOutcome) {
    emit(&ended_event(turn, ended_at, outcome));
}

pub(super) fn started_event(turn: &NewTurn) -> OpEvent {
    OpEvent::TurnStarted {
        person: turn.asker.0.clone(),
        feature: turn.feature.clone(),
        chat: turn.chat.clone(),
        started_at: turn.started_at.clone(),
    }
}

pub(super) fn ended_event(turn: &TurnRow, ended_at: &str, outcome: TurnOutcome) -> OpEvent {
    OpEvent::TurnEnded {
        person: turn.asker.0.clone(),
        feature: turn.feature.clone(),
        chat: turn.chat.clone(),
        started_at: turn.started_at.clone(),
        ended_at: ended_at.to_owned(),
        outcome: outcome.as_str().to_owned(),
    }
}

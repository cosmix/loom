//! The pure reducer from one invocation's events to its folded state.

use crate::native_worker::model::{
    EventRecord, MessageInfo, MessageState, NativeEvent, NativeManifest, NativeUnitState,
    Ownership, Phase, ReportInfo,
};

pub fn fold(manifest: NativeManifest, events: &[EventRecord]) -> NativeUnitState {
    let mut state = NativeUnitState {
        last_progress_at: manifest.created_at,
        startable_since: manifest.created_at,
        manifest,
        phase: Phase::Admitted,
        outcome: None,
        outcome_reason: None,
        ownership: Ownership::Held,
        thread_id: None,
        cancel_requested: false,
        report: None,
        messages: Vec::new(),
        after: Vec::new(),
    };
    for record in events {
        state.last_progress_at = record.at;
        state.phase = state.phase.max(event_phase(&record.event));
        apply_event(&mut state, record);
    }
    state
}

/// The phase an event raises the invocation to. Events that move no phase map to
/// `Queued`, the lowest, so the fold's `max` leaves the phase alone.
fn event_phase(event: &NativeEvent) -> Phase {
    match event {
        NativeEvent::Dequeued => Phase::Admitted,
        NativeEvent::BoundaryCreated => Phase::Starting,
        NativeEvent::TurnStarted { .. } => Phase::Running,
        NativeEvent::CancelRequested { .. }
        | NativeEvent::DeadlineExpired
        | NativeEvent::ReportStored { .. } => Phase::Finalizing,
        NativeEvent::Terminal { .. } => Phase::Terminal,
        _ => Phase::Queued,
    }
}

fn apply_event(state: &mut NativeUnitState, record: &EventRecord) {
    match &record.event {
        // Only an invocation that has not moved past admission can be queued: a
        // `Queued` record after any later-phase record never lowers the phase.
        NativeEvent::Queued { after } if state.phase == Phase::Admitted => {
            state.phase = Phase::Queued;
            state.after.clone_from(after);
        }
        NativeEvent::Dequeued => state.startable_since = record.at,
        NativeEvent::ThreadStarted { thread_id } => state.thread_id = Some(thread_id.clone()),
        NativeEvent::CancelRequested { .. } => state.cancel_requested = true,
        NativeEvent::ReportStored {
            bytes,
            sha256,
            complete,
        } => {
            state.report = Some(ReportInfo {
                bytes: *bytes,
                sha256: sha256.clone(),
                complete: *complete,
            });
        }
        NativeEvent::Message {
            message_id,
            state: delivery,
            turn_id,
            ..
        } => {
            fold_message(&mut state.messages, message_id, *delivery, turn_id);
        }
        NativeEvent::Terminal { outcome, reason } if state.outcome.is_none() => {
            state.outcome = Some(*outcome);
            state.outcome_reason = Some(reason.clone());
        }
        NativeEvent::OwnershipReleased { by }
            if state.ownership == Ownership::Held
                || (state.ownership == Ownership::Unverified && by == "operator") =>
        {
            state.ownership = Ownership::Released;
        }
        NativeEvent::OwnershipUnverified { .. } if state.ownership == Ownership::Held => {
            state.ownership = Ownership::Unverified;
        }
        _ => {}
    }
}

fn fold_message(
    messages: &mut Vec<MessageInfo>,
    id: &str,
    state: MessageState,
    turn_id: &Option<String>,
) {
    if let Some(message) = messages.iter_mut().find(|message| message.message_id == id) {
        message.state = state;
        if turn_id.is_some() {
            message.turn_id.clone_from(turn_id);
        }
    } else {
        messages.push(MessageInfo {
            message_id: id.into(),
            state,
            turn_id: turn_id.clone(),
        });
    }
}

//! The pure reducer from one invocation's events to its folded state.

use chrono::{DateTime, Utc};

use crate::native_worker::model::{
    EventRecord, MessageInfo, MessageState, NativeChild, NativeEvent, NativeManifest,
    NativeUnitState, Outcome, Ownership, Phase, ReportInfo,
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
        throttle: None,
        children: Vec::new(),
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
        } => fold_report(state, *bytes, sha256, *complete),
        NativeEvent::Message {
            message_id,
            state: delivery,
            turn_id,
            ..
        } => {
            fold_message(&mut state.messages, message_id, *delivery, turn_id);
        }
        NativeEvent::Throttled { will_retry } => state.throttle = Some((record.at, *will_retry)),
        NativeEvent::Child {
            id,
            title,
            parent,
            live,
        } if state.outcome.is_none() => fold_child(
            &mut state.children,
            id,
            (title.as_deref(), parent.as_deref()),
            *live,
            record.at,
        ),
        NativeEvent::Terminal { outcome, reason } => fold_terminal(state, *outcome, reason),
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

fn fold_report(state: &mut NativeUnitState, bytes: u64, sha256: &str, complete: bool) {
    state.report = Some(ReportInfo {
        bytes,
        sha256: sha256.into(),
        complete,
    });
}

fn fold_terminal(state: &mut NativeUnitState, outcome: Outcome, reason: &str) {
    if state.outcome.is_none() {
        state.outcome = Some(outcome);
        state.outcome_reason = Some(reason.into());
        for child in &mut state.children {
            child.live = false;
        }
    }
}

fn fold_child(
    children: &mut Vec<NativeChild>,
    id: &str,
    (title, parent): (Option<&str>, Option<&str>),
    live: bool,
    at: DateTime<Utc>,
) {
    if let Some(child) = children.iter_mut().find(|child| child.id == id) {
        child.live = live;
        child.ended = !live;
        if let Some(title) = title {
            child.title = Some(title.into());
        }
        if let Some(parent) = parent {
            child.parent = Some(parent.into());
        }
    } else {
        children.push(NativeChild {
            id: id.into(),
            title: title.map(str::to_owned),
            parent: parent.map(str::to_owned),
            live,
            // A first report that it is not live only announces it; an end is a
            // later report.
            ended: false,
            first_seen: at,
        });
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

//! Which room or session a command names.

use super::NO_CHAT;
use crate::plan_server::wire::chat::ChatCommand;

const BOTH: &str = "This command names both a chat and a session.";

/// A control of a session that is no room.
pub(in crate::plan_server::chat) enum Control {
    Withdraw {
        queue_id: String,
    },
    Permission {
        request_id: String,
        allow: bool,
        note: Option<String>,
    },
    AllowSessionFetches {
        request_id: String,
    },
    AllowFetchHost {
        request_id: String,
    },
    AskFetchesAgain,
    Interrupt,
    End,
}

pub(super) enum Route {
    Room(ChatCommand),
    Session(String, Control),
    /// Kickoff, start and send commands.
    Other(ChatCommand),
}

/// The route of `cmd`; refuses a control that names both a room and a session, or neither.
pub(super) fn route(cmd: ChatCommand) -> Result<Route, String> {
    use ChatCommand::*;
    if matches!(
        cmd,
        Open { .. } | Close { .. } | Typing { .. } | List { .. } | Post { .. } | Reclaim { .. }
    ) {
        return Ok(Route::Room(cmd));
    }
    let Some(named) = named(&cmd) else {
        return Ok(Route::Other(cmd));
    };
    match named {
        (Some(_), Some(_)) => Err(BOTH.to_owned()),
        (None, None) => Err(NO_CHAT.to_owned()),
        (Some(_), None) => Ok(Route::Room(cmd)),
        (None, Some(session)) => {
            let session = session.to_owned();
            Ok(control(session, cmd))
        }
    }
}

/// The `chat` and `session` of a control; `None` for any other command.
fn named(cmd: &ChatCommand) -> Option<(Option<&str>, Option<&str>)> {
    use ChatCommand::*;
    match cmd {
        Withdraw { chat, session, .. }
        | Permission { chat, session, .. }
        | AllowSessionFetches { chat, session, .. }
        | AllowFetchHost { chat, session, .. }
        | AskFetchesAgain { chat, session, .. }
        | Interrupt { chat, session, .. }
        | End { chat, session, .. } => Some((chat.as_deref(), session.as_deref())),
        _ => None,
    }
}

/// The route of a command that names `session`; one that is no control goes to the rest.
fn control(session: String, cmd: ChatCommand) -> Route {
    use ChatCommand as C;
    let control = match cmd {
        C::Withdraw { queue_id, .. } => Control::Withdraw { queue_id },
        C::Permission {
            request_id,
            allow,
            note,
            ..
        } => Control::Permission {
            request_id,
            allow,
            note,
        },
        C::AllowSessionFetches { request_id, .. } => Control::AllowSessionFetches { request_id },
        C::AllowFetchHost { request_id, .. } => Control::AllowFetchHost { request_id },
        C::AskFetchesAgain { .. } => Control::AskFetchesAgain,
        C::Interrupt { .. } => Control::Interrupt,
        C::End { .. } => Control::End,
        other => return Route::Other(other),
    };
    Route::Session(session, control)
}

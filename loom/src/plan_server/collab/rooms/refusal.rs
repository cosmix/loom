//! The text a refused room command shows its sender.
//!
//! Known refusals are passed through; anything else (a storage, encoding or I/O error) is
//! logged and replaced by one generic text, so internal error text never reaches a browser.

use super::thread_lines::PostRefusal;
use crate::plan_server::context_hosted::{CLAUDE_UNAVAILABLE, PRESSURE_RUNNING, RESTARTING};
use crate::plan_server::hosted::access::NOT_FOUND_MESSAGE;
use crate::plan_session::attachments::AttachmentError;
use crate::plan_session::bridge::BridgeError;
use crate::plan_session::input::InputRefusal;
use crate::plan_session::scope::writes::{READ_ONLY_DOCUMENT, ROLE_TOO_LOW};
use crate::planning::guidance::StartError;

pub(super) const GENERIC: &str = "Could not complete the chat request.";

/// Refusal texts the room code raises as plain messages.
const REFUSALS: &[&str] = &[
    NOT_FOUND_MESSAGE,
    ROLE_TOO_LOW,
    READ_ONLY_DOCUMENT,
    RESTARTING,
    CLAUDE_UNAVAILABLE,
    "Open the room first.",
    "Unknown room command.",
    "Use the kickoff composer.",
    "This chat is ending",
    "This chat has ended",
    "This is not one of your queued messages.",
    "The opening is already being delivered.",
    "No turn to stop.",
    "You cannot answer this prompt.",
    "Only a web fetch can be allowed this way.",
    "already answered",
    "This message is too long for Claude.",
    PRESSURE_RUNNING,
    super::room_commands::HOST_IS_THE_OPERATORS,
];

fn typed_refusal(error: &(dyn std::error::Error + 'static)) -> bool {
    error.is::<PostRefusal>()
        || error.is::<InputRefusal>()
        || error.is::<AttachmentError>()
        || error.is::<StartError>()
        || error
            .downcast_ref::<BridgeError>()
            .is_some_and(|bridge| !matches!(bridge, BridgeError::Io(_)))
}

pub(super) fn client_text(error: &anyhow::Error) -> String {
    let root = error.root_cause();
    if typed_refusal(root) {
        return root.to_string();
    }
    // A refusal may be a context over a lower error ("No feature here." over a missing row).
    if let Some(text) = error
        .chain()
        .map(ToString::to_string)
        .find(|text| REFUSALS.contains(&text.as_str()))
    {
        return text;
    }
    tracing::warn!(error = %format!("{error:#}"), "room command failed");
    GENERIC.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{anyhow, Context};

    #[test]
    fn test_client_text_hides_storage_errors() {
        let error = anyhow!("UNIQUE constraint failed: chat_messages.chat, chat_messages.seq")
            .context("insert chat message")
            .context("write planner records");
        assert_eq!(client_text(&error), GENERIC);
    }

    #[test]
    fn test_client_text_keeps_known_refusals() {
        let missing: anyhow::Result<()> = None::<()>.context(NOT_FOUND_MESSAGE).map(|_| ());
        assert_eq!(client_text(&missing.unwrap_err()), NOT_FOUND_MESSAGE);
        let typed = anyhow::Error::new(PostRefusal::RoleTooLow).context("read planner records");
        assert_eq!(client_text(&typed), PostRefusal::RoleTooLow.to_string());
        let ending = anyhow!("This chat is ending");
        assert_eq!(client_text(&ending), "This chat is ending");
        let io = anyhow::Error::new(BridgeError::Io("/srv/socket: broken pipe".into()));
        assert_eq!(client_text(&io), GENERIC);
    }
}

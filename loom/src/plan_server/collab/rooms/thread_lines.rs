//! Quote stored comment threads into chat attachments.

use std::fmt;

use rusqlite::Connection;

use crate::plan_server::collab::comments::records;
use crate::plan_server::wire::chat::ThreadRef;
use crate::plan_session::attachments::{Attachment, AttachmentError, MAX_QUOTE_BYTES, QUOTE_CHARS};

const LINE_BREAKS: [char; 7] = [
    '\r', '\n', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
];

#[derive(Debug)]
pub(super) enum PostRefusal {
    RoleTooLow,
    InvalidAttachment,
    ThreadUnavailable,
    RecordsUnavailable,
    QuoteTooLarge {
        bytes: usize,
    },
    /// Delivery cuts a quote at `QUOTE_CHARS`; the comments past it would never reach Claude.
    ThreadTooLong {
        chars: usize,
    },
}

impl fmt::Display for PostRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RoleTooLow => f.write_str("Only editors and owners can add threads to chat."),
            Self::InvalidAttachment => f.write_str("The thread's attachment is missing."),
            Self::ThreadUnavailable => f.write_str("The comment thread is unavailable."),
            Self::RecordsUnavailable => f.write_str("Could not read the comment thread records."),
            Self::QuoteTooLarge { bytes } => {
                AttachmentError::QuoteTooLarge { bytes: *bytes }.fmt(f)
            }
            Self::ThreadTooLong { chars } => write!(
                f,
                "The comment threads are too long to add to chat: the passage with its threads \
                 is {chars} characters (maximum {QUOTE_CHARS}). Remove a thread or attach a \
                 shorter passage."
            ),
        }
    }
}

impl std::error::Error for PostRefusal {}

/// The caller has already checked the poster's role for the session's feature.
pub(super) fn append_authorized(
    conn: &Connection,
    feature: &str,
    attachments: &mut [Attachment],
    refs: &[ThreadRef],
) -> Result<(), PostRefusal> {
    // Stage every suffix so a later refusal leaves all attachments untouched.
    let mut suffixes = vec![String::new(); attachments.len()];
    for reference in refs {
        let attachment = attachments
            .get(reference.attachment)
            .ok_or(PostRefusal::InvalidAttachment)?;
        let thread = records::thread(conn, &reference.thread)
            .map_err(|_| PostRefusal::RecordsUnavailable)?
            .filter(|thread| thread.feature == feature)
            .ok_or(PostRefusal::ThreadUnavailable)?;
        let suffix = &mut suffixes[reference.attachment];
        suffix.push_str(&thread_text(conn, &thread.id)?);
        check_size(&attachment.quote, suffix)?;
    }
    for (attachment, suffix) in attachments.iter_mut().zip(suffixes) {
        attachment.quote.push_str(&suffix);
    }
    Ok(())
}

/// The thread's live comments, one per line, after a blank line.
fn thread_text(conn: &Connection, thread: &str) -> Result<String, PostRefusal> {
    let mut text = String::new();
    for comment in records::comments_of(conn, thread)
        .map_err(|_| PostRefusal::RecordsUnavailable)?
        .into_iter()
        .filter(|comment| !comment.deleted)
    {
        text.push_str(if text.is_empty() { "\n\n" } else { "\n" });
        text.push_str(&comment_lines(conn, &comment)?);
    }
    Ok(text)
}

/// Sizes of the whole quote with every thread added so far, so a refusal reports them all.
fn check_size(quote: &str, suffix: &str) -> Result<(), PostRefusal> {
    let bytes = quote.len() + suffix.len();
    if bytes > MAX_QUOTE_BYTES {
        return Err(PostRefusal::QuoteTooLarge { bytes });
    }
    // Counted as format's quote_lines counts: characters, newlines included.
    let chars = quote.chars().count() + suffix.chars().count();
    if chars > QUOTE_CHARS {
        return Err(PostRefusal::ThreadTooLong { chars });
    }
    Ok(())
}

/// The author's name is JSON-quoted: a display name holding ": " cannot pass for a second
/// author. Continuation lines of the body are indented, so they cannot either.
fn comment_lines(conn: &Connection, comment: &records::CommentRow) -> Result<String, PostRefusal> {
    let name: String = conn
        .query_row(
            "SELECT display_name FROM people WHERE id = ?1",
            [&comment.author.0],
            |row| row.get(0),
        )
        .map_err(|_| PostRefusal::RecordsUnavailable)?;
    let name = name.replace("\r\n", " ").replace(LINE_BREAKS, " ");
    let name = serde_json::Value::String(name).to_string();
    let body = comment
        .body
        .replace("\r\n", "\n")
        .replace(LINE_BREAKS, "\n  ");
    Ok(format!("{name}: {body}"))
}

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
#[path = "thread_lines/tests.rs"]
mod tests;

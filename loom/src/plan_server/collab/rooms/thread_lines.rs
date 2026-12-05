//! Quote stored comment threads into chat attachments.

use std::fmt;

use rusqlite::{params, Connection};

use crate::plan_server::collab::comments::records;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::hosted::membership::{level_store::stored_level, levels::PlannerLevel};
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
                "The comment thread is too long to add to chat: {chars} characters with the \
                 passage (maximum {QUOTE_CHARS}). Remove the thread or attach a shorter passage."
            ),
        }
    }
}

impl std::error::Error for PostRefusal {}

pub(super) fn append(
    conn: &Connection,
    feature: &str,
    person: &PersonId,
    attachments: &mut [Attachment],
    refs: &[ThreadRef],
) -> Result<(), PostRefusal> {
    if refs.is_empty() {
        return Ok(());
    }
    if !may_add(conn, feature, person).map_err(|_| PostRefusal::RecordsUnavailable)? {
        return Err(PostRefusal::RoleTooLow);
    }
    append_authorized(conn, feature, attachments, refs)
}

fn may_add(conn: &Connection, feature: &str, person: &PersonId) -> rusqlite::Result<bool> {
    if stored_level(conn, person)? == Some(PlannerLevel::Superowner) {
        return Ok(true);
    }
    conn.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM role_grants
           WHERE feature = ?1 AND person_id = ?2 AND role IN ('editor', 'owner')
           UNION ALL
           SELECT 1 FROM group_grants
           WHERE feature = ?1 AND role IN ('editor', 'owner') AND group_name IN
             (SELECT value FROM json_each(COALESCE(
               (SELECT groups_json FROM people WHERE id = ?2), '[]')))
         )",
        params![feature, person.0],
        |row| row.get(0),
    )
}

/// The caller has already checked the poster's role.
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
        let mut separator = "\n\n";
        for comment in records::comments_of(conn, &thread.id)
            .map_err(|_| PostRefusal::RecordsUnavailable)?
            .into_iter()
            .filter(|comment| !comment.deleted)
        {
            let lines = comment_lines(conn, &comment)?;
            let bytes = attachment.quote.len() + suffix.len() + separator.len() + lines.len();
            if bytes > MAX_QUOTE_BYTES {
                return Err(PostRefusal::QuoteTooLarge { bytes });
            }
            // Counted as format's quote_lines counts: characters, newlines included.
            let chars = [attachment.quote.as_str(), suffix, separator, &lines]
                .iter()
                .map(|part| part.chars().count())
                .sum();
            if chars > QUOTE_CHARS {
                return Err(PostRefusal::ThreadTooLong { chars });
            }
            suffix.push_str(separator);
            suffix.push_str(&lines);
            separator = "\n";
        }
    }
    for (attachment, suffix) in attachments.iter_mut().zip(suffixes) {
        attachment.quote.push_str(&suffix);
    }
    Ok(())
}

fn comment_lines(conn: &Connection, comment: &records::CommentRow) -> Result<String, PostRefusal> {
    let name: String = conn
        .query_row(
            "SELECT display_name FROM people WHERE id = ?1",
            [&comment.author.0],
            |row| row.get(0),
        )
        .map_err(|_| PostRefusal::RecordsUnavailable)?;
    let name = name.replace("\r\n", " ").replace(LINE_BREAKS, " ");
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

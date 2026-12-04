use std::time::Duration;

use super::super::{Author, AuthorSpan, Credit, CreditRole, EditCause, VersionId, VersionKind};
use crate::plan_server::live::text::diff::Hunk;

pub(in super::super) fn kind_author(kind: &VersionKind) -> Author {
    match kind {
        VersionKind::ClaudeTurn { chat, turn, asker } => Author::Claude {
            chat: chat.clone(),
            turn: turn.clone(),
            asker: asker.clone(),
        },
        VersionKind::Settle { by, .. } | VersionKind::Restore { by, .. } => {
            Author::Person(by.clone())
        }
        _ => Author::Repository,
    }
}

pub(in super::super) fn credits(kind: &VersionKind, runs: &[AuthorSpan]) -> Vec<Credit> {
    let mut result = Vec::new();
    let mut credit = |role, author| {
        let item = Credit { role, author };
        if !result.contains(&item) {
            result.push(item);
        }
    };
    for run in runs {
        match &run.author {
            Author::Suggestion {
                suggester,
                accepted_by,
                ..
            } => {
                credit(CreditRole::Contributor, Author::Person(suggester.clone()));
                credit(CreditRole::Accepter, Author::Person(accepted_by.clone()));
            }
            author => credit(CreditRole::Contributor, author.clone()),
        }
    }
    match kind {
        VersionKind::ClaudeTurn { asker, .. } => {
            credit(CreditRole::Contributor, kind_author(kind));
            if let Some(person) = asker {
                credit(CreditRole::Asker, Author::Person(person.clone()));
            }
        }
        VersionKind::Restore { .. } => credit(CreditRole::Restorer, kind_author(kind)),
        VersionKind::Settle { .. } => credit(CreditRole::Settler, kind_author(kind)),
        VersionKind::RepositoryChange => credit(CreditRole::Contributor, Author::Repository),
        _ => (),
    }
    result
}

// Count each affected line once even when the word diff splits it into several hunks.
// A line survives if a single equal region maps it to a whole line on the new side.
pub(in super::super) fn line_counts(old: &str, new: &str, changes: &[Hunk]) -> (u32, u32) {
    let mut changes = changes.iter().peekable();
    let (mut old_end, mut new_end) = (0, 0);
    let (mut start, mut old_lines, mut kept) = (0, 0, 0);
    for line in old.split_inclusive('\n') {
        old_lines += 1;
        let end = start + line.len();
        while let Some(h) = changes.next_if(|h| h.old.end <= start) {
            old_end = h.old.end;
            new_end = h.new.end;
        }
        if changes.peek().is_none_or(|h| h.old.start >= end) {
            let at = new_end + (start - old_end);
            let aligned = at == 0 || new.as_bytes()[at - 1] == b'\n';
            if aligned && (line.ends_with('\n') || at + line.len() == new.len()) {
                kept += 1;
            }
        }
        start = end;
    }
    (
        new.split_inclusive('\n').count() as u32 - kept,
        old_lines - kept,
    )
}

fn standalone(kind: &VersionKind) -> bool {
    matches!(
        kind,
        VersionKind::Restore { .. } | VersionKind::Settle { .. } | VersionKind::ClaudeTurn { .. }
    )
}

pub(in super::super) fn closes_burst(kind: &VersionKind) -> bool {
    matches!(
        kind,
        VersionKind::Edit {
            cause: EditCause::Pause | EditCause::LastClose
        }
    )
}

pub(in super::super) fn within_burst(previous: u64, at: u64, pause: Duration) -> bool {
    Duration::from_millis(at.saturating_sub(previous)) <= pause
}

pub(in super::super) fn burst_group(
    previous: Option<(&VersionId, u64, &VersionKind)>,
    id: &VersionId,
    kind: &VersionKind,
    at: u64,
    pause: Duration,
) -> VersionId {
    previous
        .filter(|(_, time, prev_kind)| {
            !standalone(kind)
                && !standalone(prev_kind)
                && !closes_burst(prev_kind)
                && within_burst(*time, at, pause)
        })
        .map_or_else(|| id.clone(), |(group, _, _)| group.clone())
}

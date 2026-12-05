use std::ops::Range;
use std::path::Path;

use super::super::author::Author;
use super::super::docs::{LiveDocs, Merged};
use super::super::text::diff;
use crate::plan_server::wire::live_writing::{
    unix_ms_now, NoticeKind, NoticeRange, WritingMessage,
};

// Both collisions and diff hunks arrive in document order. Walk each byte once.
fn ranges(text: &str) -> impl FnMut(Range<usize>) -> NoticeRange + '_ {
    let (mut byte, mut units) = (0, 0);
    move |range| {
        let start = units + text[byte..range.start].encode_utf16().count() as u32;
        byte = range.end;
        units = start + text[range].encode_utf16().count() as u32;
        NoticeRange { start, end: units }
    }
}

pub(super) fn changed(docs: &LiveDocs, path: &Path, merged: Merged, author: &Author) {
    let mut subscribers = docs.subscribers(path);
    subscribers.sort_unstable_by_key(|(id, _)| id.0);
    subscribers.dedup_by_key(|(id, _)| id.0);
    let path = path.to_string_lossy();
    let mut range = ranges(&merged.after);
    // `changed` runs after `merge_from_disk` emitted `BeforeMerge`, so this is after that emit.
    let merged_at_ms = unix_ms_now();
    for (bytes, people) in merged.collisions {
        let to: Vec<_> = subscribers
            .iter()
            .filter(|(_, person)| people.contains(person))
            .map(|(id, _)| *id)
            .collect();
        let notice = match author {
            Author::Claude { turn, .. } => NoticeKind::ClaudeChanged { turn: turn.clone() },
            _ => NoticeKind::RepositoryChanged { merged_at_ms },
        };
        docs.send_writing(
            &to,
            WritingMessage::Notice {
                path: path.to_string(),
                range: Some(range(bytes)),
                notice,
            },
        );
    }
    if matches!(author, Author::Claude { .. }) {
        let to: Vec<_> = subscribers.iter().map(|(id, _)| *id).collect();
        let mut range = ranges(&merged.after);
        for edit in diff::hunks(&merged.before, &merged.after) {
            docs.send_writing(
                &to,
                WritingMessage::Flash {
                    path: path.to_string(),
                    range: range(edit.new),
                    ms: 3000,
                },
            );
        }
    }
}

pub(super) fn removed(docs: &LiveDocs, path: &Path, destination: Option<&Path>) {
    let destination = destination.filter(|p| docs.discovered_disk_path(p));
    let mut subscribers = docs.subscribers(path);
    subscribers.sort_unstable_by_key(|(id, _)| id.0);
    subscribers.dedup_by_key(|(id, _)| id.0);
    for (conn, person) in subscribers {
        let moved_to = destination
            .filter(|p| docs.disk_reader(&person, p))
            .map(|p| p.to_string_lossy().into_owned());
        docs.send_writing(
            &[conn],
            WritingMessage::Notice {
                path: path.to_string_lossy().into_owned(),
                range: None,
                notice: NoticeKind::Removed { moved_to },
            },
        );
    }
}

#[cfg(test)]
#[path = "notices_tests.rs"]
mod tests;

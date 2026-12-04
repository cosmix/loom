use std::collections::VecDeque;

use super::{AuthorSpan, HunkText};
use crate::plan_server::live::author::Author;

fn append(out: &mut Vec<AuthorSpan>, span: AuthorSpan) {
    if let Some(last) = out.last_mut() {
        if last.len != 0 && span.len != 0 && last.author == span.author {
            last.len += span.len;
            return;
        }
    }
    out.push(span);
}

/// Consume exactly `count` old bytes, splitting the last run when necessary.
fn consume(old: &mut VecDeque<AuthorSpan>, mut count: usize, mut take: impl FnMut(AuthorSpan)) {
    while count > 0 {
        let Some(mut span) = old.pop_front() else {
            break;
        };
        if span.len > count {
            old.push_front(AuthorSpan {
                len: span.len - count,
                author: span.author.clone(),
            });
            span.len = count;
        }
        count -= span.len;
        take(span);
    }
}

/// Hunks are sorted, non-overlapping ranges in the pre-edit UTF-8 text.
pub(super) fn apply(spans: &mut Vec<AuthorSpan>, hunks: &[HunkText], author: &Author) {
    let mut old = VecDeque::from(std::mem::take(spans));
    let mut cursor = 0;
    for hunk in hunks {
        consume(&mut old, hunk.old.start - cursor, |run| append(spans, run));
        consume(&mut old, hunk.old.len(), |_| {});
        if !hunk.old.is_empty() {
            append(
                spans,
                AuthorSpan {
                    len: 0,
                    author: author.clone(),
                },
            );
        }
        if !hunk.new.is_empty() {
            append(
                spans,
                AuthorSpan {
                    len: hunk.new.len(),
                    author: author.clone(),
                },
            );
        }
        cursor = hunk.old.end;
    }
    for run in old {
        append(spans, run);
    }
}

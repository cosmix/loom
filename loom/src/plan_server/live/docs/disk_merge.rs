use std::ops::Range;

use anyhow::{ensure, Context, Result};
use yrs::sync::SyncMessage;
use yrs::updates::encoder::Encode;

use super::*;
use crate::plan_server::live::frame::Kind;

pub struct Merged {
    pub before: Arc<str>,
    pub after: Arc<str>,
    pub spans: Vec<AuthorSpan>,
    pub collisions: Vec<(Range<usize>, Vec<PersonId>)>,
}

fn people(spans: &[AuthorSpan], range: &Range<usize>) -> Vec<PersonId> {
    let mut offset = 0;
    let mut people = Vec::new();
    for span in spans {
        let end = offset + span.len;
        let overlaps = if span.len == 0 {
            range.contains(&offset) || *range == (offset..offset)
        } else {
            offset < range.end && range.start < end
        };
        if overlaps {
            match &span.author {
                Author::Person(id) => people.push(id.clone()),
                Author::Suggestion { suggester, .. } => people.push(suggester.clone()),
                _ => {}
            }
        }
        offset = end;
    }
    people.sort();
    people.dedup();
    people
}

fn merge_locked(state: &mut Entry, disk_text: &str, author: &Author) -> Result<(Merged, Vec<u8>)> {
    ensure!(!state.removed, "removed");
    let before: Arc<str> = state.text().into();
    let disk = disk_io::normalize(disk_text);
    let client = uuid::Uuid::new_v4().as_u128() as u64 & ((1 << 53) - 1);
    let merge = merge::merge_disk(&state.doc, &state.base, &disk, client)
        .inspect_err(|_| state.replica = None)
        .context("merge external document change")?;
    state.mirror(&merge.update);
    let after: Arc<str> = state.text().into();
    let hunks = apply::trim_edges(&apply::diff_text(&before, &after));
    authorship::apply(&mut state.spans, &hunks, author);
    let spans = state.spans.clone();
    let collisions = merge
        .collisions
        .into_iter()
        .map(|range| {
            let people = people(&spans, &range);
            (range, people)
        })
        .collect();
    state.base = merge::Base::capture(&state.doc);
    state.base_gen += 1;
    state.synced_hash = normalized_hash(&disk);
    state.last_edit = Instant::now();
    state.dirty = *after != disk;
    Ok((
        Merged {
            before,
            after,
            spans,
            collisions,
        },
        merge.update,
    ))
}

impl LiveDocs {
    pub fn merge_from_disk(
        &self,
        path: &Path,
        disk_text: &str,
        author: Author,
    ) -> Result<Option<Merged>> {
        let registry = self.registry();
        let Some(entry) = registry.entries.get(path).cloned() else {
            return Ok(None);
        };
        let mut state = lock(&entry);
        drop(registry);
        let old_spans = state.spans.clone();
        let (merged, update) = merge_locked(&mut state, disk_text, &author)?;
        let dirty = state.dirty;
        let recipients = state.recipients();
        drop(state);
        self.events.emit(LiveEvent::BeforeMerge {
            path: path.into(),
            text: merged.before.clone(),
            spans: old_spans,
        });
        self.outbound.fanout(
            &recipients,
            Kind::Sync,
            &SyncMessage::Update(update).encode_v1(),
        );
        self.events.emit(LiveEvent::Merged {
            path: path.into(),
            author,
            text: merged.after.clone(),
            spans: merged.spans.clone(),
        });
        if dirty {
            self.edited(path);
        } else {
            self.drop_if_written(path, &entry);
        }
        Ok(Some(merged))
    }
}

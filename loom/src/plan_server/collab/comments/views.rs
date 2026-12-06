use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use super::records::{self, AnchorRow, CommentRow, ThreadRow};
use super::threads::check_document;
use crate::fs::safe_read::read_to_string_bounded;
use crate::plan_server::collab::doc_key::live_path;
use crate::plan_server::context::PlanContext;
use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::docs::disk_io;
use crate::plan_server::records::Records;
use crate::plan_server::wire::comments::*;
use crate::plan_server::wire::hosted::PersonView;

fn person(conn: &Connection, id: &PersonId) -> Result<PersonView> {
    conn.query_row(
        "SELECT id, display_name, email, avatar FROM people WHERE id = ?1",
        [&id.0],
        |r| {
            Ok(PersonView {
                id: r.get(0)?,
                display_name: r.get(1)?,
                email: r.get(2)?,
                avatar: r.get(3)?,
            })
        },
    )
    .context("read comment author profile")
}

fn comment_view(conn: &Connection, row: CommentRow) -> Result<CommentView> {
    let suggestion = if row.deleted {
        None
    } else {
        suggestion_view(conn, &row.id)?
    };
    let mentions = if row.deleted {
        Vec::new()
    } else {
        serde_json::from_str(&row.mentions_json).context("decode comment mentions")?
    };
    Ok(CommentView {
        id: row.id,
        author: person(conn, &row.author)?,
        body: if row.deleted {
            "Comment deleted".into()
        } else {
            row.body
        },
        mentions,
        created_at: row.created_at,
        edited_at: row.edited_at,
        deleted: row.deleted,
        suggestion,
    })
}

fn suggestion_view(conn: &Connection, comment: &str) -> Result<Option<SuggestionView>> {
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM suggestions WHERE comment = ?1",
            [comment],
            |r| r.get(0),
        )
        .optional()
        .context("find comment suggestion")?;
    let Some(id) = id else { return Ok(None) };
    let row = records::suggestion(conn, &id)?.context("missing comment suggestion")?;
    Ok(Some(SuggestionView {
        id,
        against_text: row.against_text,
        replacement: row.replacement,
        state: row.state,
        answered_by: row
            .answered_by
            .as_ref()
            .map(|id| person(conn, id))
            .transpose()?,
        answered_at: row.answered_at,
    }))
}

pub(super) struct ThreadData {
    thread: ThreadView,
    anchors: Vec<AnchorRow>,
}

impl ThreadData {
    pub(super) fn read(conn: &Connection, row: ThreadRow) -> Result<Self> {
        let mut anchors = records::anchors_of(conn, &row.id)?;
        anchors.retain(|a| check_document(&row.feature, &a.doc_path).is_ok());
        let summary_id = row
            .summary_id
            .filter(|key| super::summary::key_for_feature(key, &row.feature).is_some());
        let summary_quote = summary_id.as_ref().and(row.summary_quote);
        let comments = records::comments_of(conn, &row.id)?
            .into_iter()
            .map(|r| comment_view(conn, r))
            .collect::<Result<_>>()?;
        Ok(Self {
            thread: ThreadView {
                id: row.id,
                feature: row.feature,
                doc_key: row.doc_key,
                doc_path: row.doc_path,
                kind: row.kind,
                anchors: Vec::new(),
                placement: match row.placement {
                    records::Placement::DocumentRemoved => Placement::DocumentRemoved,
                    records::Placement::Document => Placement::Document,
                    records::Placement::Anchored => Placement::Anchored,
                    records::Placement::PassageRemoved => Placement::PassageRemoved,
                },
                summary_id,
                summary_quote,
                state: row.state,
                resolved_by: row
                    .resolved_by
                    .as_ref()
                    .map(|id| person(conn, id))
                    .transpose()?,
                resolved_at: row.resolved_at,
                created_by: person(conn, &row.created_by)?,
                created_at: row.created_at,
                last_activity_at: row.last_activity_at,
                comments,
            },
            anchors,
        })
    }

    pub(super) fn render(
        mut self,
        ctx: &PlanContext,
        texts: &mut DocumentTexts,
    ) -> Result<ThreadView> {
        for row in self.anchors {
            self.thread.anchors.push(texts.anchor_view(ctx, row)?);
        }
        let anchors = &self.thread.anchors;
        self.thread.placement = if anchors.is_empty() {
            self.thread.placement
        } else if anchors
            .iter()
            .any(|a| a.placement == AnchorPlacement::Anchored)
        {
            Placement::Anchored
        } else if anchors
            .iter()
            .all(|a| a.placement == AnchorPlacement::DocumentRemoved)
        {
            Placement::DocumentRemoved
        } else {
            Placement::PassageRemoved
        };
        Ok(self.thread)
    }
}

/// Read live text only after releasing the records lock. A feature read reuses text per path.
#[derive(Default)]
pub(super) struct DocumentTexts(HashMap<String, Option<String>>);

pub fn current_text(ctx: &PlanContext, doc_path: &str) -> Result<Option<String>> {
    let path = Path::new(doc_path);
    let rel = live_path(path, &ctx.docs_root()?).context("expected a document path")?;
    if ctx.project().tree.get(path).is_none() {
        return Ok(None);
    }
    if let Some(text) = ctx.services().live().and_then(|live| live.docs.text(rel)) {
        return Ok(Some(text));
    }
    match read_to_string_bounded(ctx.root(), path, MAX_EDIT_BYTES) {
        Ok(raw) => Ok(Some(disk_io::normalize(&raw))),
        Err(error) if crate::fs::safe_read::is_not_found(&error) => Ok(None),
        Err(error) => Err(error.context("read anchored document")),
    }
}

impl DocumentTexts {
    fn anchor_view(&mut self, ctx: &PlanContext, row: AnchorRow) -> Result<AnchorView> {
        let mut placement = row.placement;
        let offsets = if placement == AnchorPlacement::Anchored {
            let text = match self.0.entry(row.doc_path.clone()) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(current_text(ctx, &row.doc_path)?)
                }
            };
            match text {
                Some(text) => browser_offsets(text, row.anchor_start, row.anchor_end),
                None => {
                    placement = AnchorPlacement::DocumentRemoved;
                    None
                }
            }
        } else {
            None
        };
        Ok(AnchorView {
            doc_key: row.doc_key,
            doc_path: row.doc_path,
            quote: row.quote,
            start: offsets.map(|(start, _)| start),
            end: offsets.map(|(_, end)| end),
            placement,
        })
    }
}

fn browser_offsets(text: &str, start: usize, end: usize) -> Option<(u32, u32)> {
    let prefix = u32::try_from(text.get(..start)?.encode_utf16().count()).ok()?;
    let length = u32::try_from(text.get(start..end)?.encode_utf16().count()).ok()?;
    Some((prefix, prefix.checked_add(length)?))
}

pub fn thread_view(ctx: &PlanContext, id: &str) -> Result<ThreadView> {
    let records = Records::of(ctx).context("comments require hosted mode")?;
    let data = records.read(|conn| {
        ThreadData::read(
            conn,
            records::thread(conn, id)?.context("No feature here.")?,
        )
    })?;
    data.render(ctx, &mut DocumentTexts::default())
}

#[derive(Default)]
pub struct ThreadFilter<'a> {
    pub doc_key: Option<&'a str>,
    pub state: Option<ThreadState>,
    pub mine: Option<&'a PersonId>,
    pub mentions: Option<&'a PersonId>,
}

/// Caller has checked ReadComments for the requested feature or standalone document.
pub fn list(
    ctx: &PlanContext,
    feature: &str,
    filter: &ThreadFilter<'_>,
) -> Result<Vec<ThreadView>> {
    let records = Records::of(ctx).context("comments require hosted mode")?;
    let data = records.read(|conn| {
        let mut data = Vec::new();
        for row in records::threads_of(conn, feature, None)? {
            if filter.state.is_some_and(|s| row.state != s)
                || filter.mine.is_some_and(|id| row.created_by != *id)
            {
                continue;
            }
            let item = ThreadData::read(conn, row)?;
            if filter.doc_key.is_some_and(|k| {
                k != item.thread.doc_key && !item.anchors.iter().any(|a| a.doc_key == k)
            }) {
                continue;
            }
            if filter.mentions.is_some_and(|id| {
                !item
                    .thread
                    .comments
                    .iter()
                    .any(|c| c.mentions.contains(&id.0))
            }) {
                continue;
            }
            data.push(item);
        }
        anyhow::Ok(data)
    })?;
    let mut texts = DocumentTexts::default();
    data.into_iter()
        .map(|row| row.render(ctx, &mut texts))
        .collect()
}

pub fn counts(conn: &Connection, feature: &str) -> Result<Vec<DocCount>> {
    let mut stmt = conn
        .prepare(
            "WITH docs AS (
            SELECT id, doc_key, doc_path, state FROM comment_threads WHERE feature = ?1
            UNION SELECT t.id, a.doc_key, a.doc_path, t.state FROM thread_anchors a
            JOIN comment_threads t ON t.id = a.thread WHERE t.feature = ?1 AND a.feature = ?1)
         SELECT doc_key, doc_path, CASE WHEN state = 'open' THEN id END
         FROM docs ORDER BY doc_path DESC",
        )
        .context("prepare document thread counts")?;
    let rows = stmt.query_map([feature], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    })?;
    let mut docs = BTreeMap::new();
    for row in rows {
        let (key, path, open_thread) = row.context("read document thread counts")?;
        if check_document(feature, &path).is_ok() {
            let (_, threads) = docs.entry(key).or_insert_with(|| (path, HashSet::new()));
            threads.extend(open_thread);
        }
    }
    docs.into_iter()
        .map(|(doc_key, (doc_path, threads))| {
            Ok(DocCount {
                doc_key,
                doc_path,
                open: u32::try_from(threads.len())?,
            })
        })
        .collect()
}

//! Place open threads on the source passages cited by an evaluated concept page.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use serde::Serialize;

use super::{records, views};
use crate::plan_server::collab::doc_key::doc_key;
use crate::plan_server::concept::{page::page_key_of, PageKey, Scope};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{denied_text, Action, Target};
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::records::Records;
use crate::plan_server::wire::comments::ThreadView;
use crate::planning::kinds::{classify, doc_id};
use crate::planning::sections::{sections_of, DocSections};
use crate::planning::summary::{
    evaluate::{Evaluation, SentenceEval},
    format::LinkTarget,
};

#[derive(Clone, Debug)]
pub struct CitedSentence {
    pub id: String,
    pub passages: Vec<(String, Range<usize>)>,
}

#[derive(Clone, Debug)]
pub struct ThreadSpan {
    pub id: String,
    pub doc_key: String,
    pub range: Range<usize>,
    pub summary_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SummaryPlacement {
    pub by_sentence: BTreeMap<String, Vec<String>>,
    pub not_in_summary: Vec<String>,
}

pub fn place(
    sentences: &[CitedSentence],
    threads: &[ThreadSpan],
    origin_summary: &str,
) -> SummaryPlacement {
    let mut unplaced: BTreeSet<_> = threads
        .iter()
        .filter(|t| t.summary_id.as_deref() == Some(origin_summary))
        .map(|t| t.id.clone())
        .collect();
    let mut by_sentence = BTreeMap::new();
    for sentence in sentences {
        let ids: BTreeSet<_> = threads
            .iter()
            .filter(|t| !t.range.is_empty())
            .filter(|t| {
                sentence.passages.iter().any(|(key, r)| {
                    key == &t.doc_key
                        && !r.is_empty()
                        && t.range.start < r.end
                        && r.start < t.range.end
                })
            })
            .map(|t| t.id.clone())
            .collect();
        for id in &ids {
            unplaced.remove(id);
        }
        by_sentence.insert(sentence.id.clone(), ids.into_iter().collect());
    }
    SummaryPlacement {
        by_sentence,
        not_in_summary: unplaced.into_iter().collect(),
    }
}

#[derive(Debug, Serialize)]
pub struct Passage {
    pub doc_path: String,
    pub quote: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Serialize)]
pub struct SummaryView {
    pub summary_id: String,
    #[serde(flatten)]
    pub placement: SummaryPlacement,
    pub passages: BTreeMap<String, Vec<Passage>>,
    pub threads: Vec<ThreadView>,
}

struct Source {
    sections: DocSections,
    // Line starts in bytes and UTF-16 units, including the end-of-document sentinel.
    offsets: Vec<(usize, usize)>,
    text: String,
}

impl Source {
    fn new(text: String) -> Self {
        let mut offsets = vec![(0, 0)];
        let (mut bytes, mut units) = (0, 0);
        for line in text.split_inclusive('\n') {
            bytes += line.len();
            units += line.encode_utf16().count();
            offsets.push((bytes, units));
        }
        Self {
            sections: sections_of(&text),
            offsets,
            text,
        }
    }

    fn passage(&self, path: &Path, anchor: &str) -> Option<(Range<usize>, Passage)> {
        let span = self.sections.find(anchor)?;
        let (from, start) = *self.offsets.get(span.start_line)?;
        let (to, end) = *self.offsets.get(span.end_line)?;
        (from < to).then(|| {
            (
                from..to,
                Passage {
                    doc_path: path.to_string_lossy().into_owned(),
                    quote: self.text[from..to].into(),
                    start,
                    end,
                },
            )
        })
    }
}

fn targets<'a>(
    eval: &'a Evaluation,
    summary: &'a str,
    sentence: &'a SentenceEval,
    allowed: &BTreeSet<&str>,
) -> BTreeSet<(&'a Path, &'a str)> {
    let mut passages = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut pending = vec![(summary, sentence)];
    while let Some((page, sentence)) = pending.pop() {
        if !visited.insert((page, &sentence.id)) {
            continue;
        }
        for citation in &sentence.citations {
            match &citation.target {
                LinkTarget::Source { path, anchor } => {
                    passages.insert((path.as_path(), anchor.as_str()));
                }
                LinkTarget::Sentence { summary, id } if allowed.contains(summary.as_str()) => {
                    let cited = eval
                        .summaries
                        .get(summary)
                        .and_then(|s| s.sentences.iter().find(|s| &s.id == id));
                    if let Some(s) = cited {
                        pending.push((summary, s));
                    }
                }
                _ => {}
            }
        }
    }
    passages
}

type Passages = BTreeMap<String, Vec<Passage>>;

fn locate(
    ctx: &PlanContext,
    eval: &Evaluation,
    summary: &str,
    feature: &str,
) -> Result<(Vec<CitedSentence>, Passages)> {
    let page = eval.summaries.get(summary).context("No summary here.")?;
    let allowed: BTreeSet<_> = eval
        .summaries
        .iter()
        .filter_map(|(id, s)| {
            let owned = s.source.as_ref().is_some_and(|p| owned_path(p, feature));
            (owned || id == summary).then_some(id.as_str())
        })
        .collect();
    let mut sources = HashMap::new();
    let mut sentences = Vec::new();
    let mut passages = BTreeMap::new();
    for sentence in &page.sentences {
        let mut cited = CitedSentence {
            id: sentence.id.clone(),
            passages: vec![],
        };
        let mut quotes = Vec::new();
        for (path, anchor) in targets(eval, summary, sentence, &allowed) {
            let Some(path) = current_path(ctx, feature, path) else {
                continue;
            };
            let source = source_text(ctx, &mut sources, &path)?;
            let Some((range, quote)) = source.and_then(|s| s.passage(&path, anchor)) else {
                continue;
            };
            let key = (doc_key(&path), range);
            if !cited.passages.contains(&key) {
                cited.passages.push(key);
                quotes.push(quote);
            }
        }
        passages.insert(sentence.id.clone(), quotes);
        sentences.push(cited);
    }
    Ok((sentences, passages))
}

fn source_text<'a>(
    ctx: &PlanContext,
    sources: &'a mut HashMap<PathBuf, Option<Source>>,
    path: &Path,
) -> Result<Option<&'a Source>> {
    let source = match sources.entry(path.to_owned()) {
        std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
        std::collections::hash_map::Entry::Vacant(e) => {
            let name = path.to_str().context("invalid source path")?;
            e.insert(views::current_text(ctx, name)?.map(Source::new))
        }
    };
    Ok(source.as_ref())
}

fn owned_path(path: &Path, feature: &str) -> bool {
    match Target::of_stored_doc(path) {
        Target::Feature(f) => f == feature,
        Target::Standalone => feature.is_empty(),
        Target::ProjectWide => false,
    }
}

fn current_path(ctx: &PlanContext, feature: &str, path: &Path) -> Option<PathBuf> {
    let project = ctx.project();
    let doc = project.tree.get(path).or_else(|| {
        project.tree.by_id(
            &doc_id(
                path,
                &classify(path, &project.tree.docs_root),
                &project.tree.docs_root,
            )
            .0,
        )
    })?;
    owned_path(&doc.path, feature).then(|| doc.path.clone())
}

fn spans(conn: &rusqlite::Connection, rows: &[records::ThreadRow]) -> Result<Vec<ThreadSpan>> {
    let mut spans = Vec::new();
    for row in rows {
        let anchors = records::anchors_of(conn, &row.id)?;
        if anchors.is_empty() && row.summary_id.is_some() {
            spans.push(ThreadSpan {
                id: row.id.clone(),
                doc_key: row.doc_key.clone(),
                range: 0..0,
                summary_id: row.summary_id.clone(),
            });
        }
        for anchor in anchors {
            let range = match anchor.placement {
                records::AnchorPlacement::Anchored => anchor.anchor_start..anchor.anchor_end,
                _ => 0..0,
            };
            spans.push(ThreadSpan {
                id: row.id.clone(),
                doc_key: anchor.doc_key,
                range,
                summary_id: row.summary_id.clone(),
            });
        }
    }
    Ok(spans)
}

fn placed_threads(
    conn: &rusqlite::Connection,
    feature: &str,
    summary: &str,
    sentences: &[CitedSentence],
) -> Result<(SummaryPlacement, Vec<views::ThreadData>)> {
    let rows: Vec<_> = records::threads_of(conn, feature, None)?
        .into_iter()
        .filter(|row| row.state == records::ThreadState::Open)
        .collect();
    let placement = place(sentences, &spans(conn, &rows)?, summary);
    let ids: BTreeSet<_> = placement
        .by_sentence
        .values()
        .flatten()
        .chain(&placement.not_in_summary)
        .collect();
    let data = rows
        .into_iter()
        .filter(|r| ids.contains(&r.id))
        .map(|r| views::ThreadData::read(conn, r))
        .collect::<Result<Vec<_>>>()?;
    anyhow::Ok((placement, data))
}

pub(super) fn key_for_feature(summary: &str, feature: &str) -> Option<PageKey> {
    if summary.len() > 1024 {
        return None;
    }
    PageKey::parse(summary).filter(|key| key.feature().unwrap_or_default() == feature)
}

fn accessible_key(
    ctx: &PlanContext,
    person: &Person,
    feature: &str,
    summary: &str,
) -> Result<PageKey> {
    let key = key_for_feature(summary, feature).context("No summary here.")?;
    let target = key
        .feature()
        .map_or(Target::Standalone, |f| Target::Feature(f.into()));
    let access = ctx.access();
    ensure!(access.visible(person).target(&target), "No feature here.");
    access
        .require(person, &target, Action::ReadComments, false)
        .map_err(|why| anyhow::anyhow!(denied_text(&why)))?;
    Ok(key)
}

pub fn read(
    ctx: &PlanContext,
    person: &Person,
    feature: &str,
    summary: &str,
) -> Result<SummaryView> {
    let db = Records::of(ctx).context("Comments require hosted mode.")?;
    let key = accessible_key(ctx, person, feature, summary)?;
    let store_id = match &key {
        PageKey::Summary {
            scope: Scope::Engineering,
            doc,
            ..
        } => format!("plans/{doc}"),
        _ => key.as_key(),
    };
    ensure!(
        page_key_of(&ctx.project(), &store_id).as_deref() == Some(summary),
        "No summary here."
    );
    let eval = ctx
        .services()
        .concept()
        .context("Summary engine unavailable.")?
        .latest();
    let (sentences, passages) = locate(ctx, &eval, &store_id, feature)?;
    let (placement, data) = db.read(|conn| placed_threads(conn, feature, summary, &sentences))?;
    let mut texts = views::DocumentTexts::default();
    let threads = data
        .into_iter()
        .map(|d| d.render(ctx, &mut texts))
        .collect::<Result<_>>()?;
    Ok(SummaryView {
        summary_id: summary.into(),
        placement,
        passages,
        threads,
    })
}

#[cfg(test)]
#[path = "summary_tests.rs"]
mod tests;

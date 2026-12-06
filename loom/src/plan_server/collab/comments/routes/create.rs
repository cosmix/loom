use super::*;
use crate::plan_server::collab::doc_key::live_path;
use crate::plan_server::live::{author::Author, versions::scope_of};
use anyhow::{Context, Result};
use chrono::Utc;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    doc_path: String,
    quote: String,
    start: u32,
    end: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suggestion {
    replacement: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    feature: String,
    doc_path: String,
    kind: records::ThreadKind,
    anchors: Vec<Selection>,
    summary_id: Option<String>,
    summary_quote: Option<String>,
    body: String,
    suggestion: Option<Suggestion>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    thread: String,
    body: String,
    suggestion: Option<Suggestion>,
}

fn read_passages(
    s: &Session<'_>,
    feature: &str,
    selections: &[Selection],
) -> Answer<Vec<threads::Passage>> {
    let mut by_path = std::collections::BTreeMap::new();
    for (index, a) in selections.iter().enumerate() {
        by_path
            .entry(a.doc_path.as_str())
            .or_insert_with(Vec::new)
            .push((index, a));
    }
    let mut ordered = Vec::with_capacity(selections.len());
    for (path, group) in by_path {
        if feature_of_doc(s.ctx, path)? != feature {
            return Err(missing());
        }
        let text = views::current_text(s.ctx, path)
            .map_err(failure)?
            .ok_or_else(missing)?;
        let anchors = group
            .into_iter()
            .map(|(index, a)| {
                anchor::selection(&text, &a.quote, a.start, a.end).map(|anchor| (index, anchor))
            })
            .collect::<Result<Vec<_>>>()
            .map_err(failure)?;
        let version = pin(s, path, &text).map_err(failure)?;
        for (index, anchor) in anchors {
            ordered.push((
                index,
                threads::Passage {
                    doc_path: path.into(),
                    anchor,
                    version: version.clone(),
                },
            ));
        }
    }
    ordered.sort_by_key(|(index, _)| *index);
    Ok(ordered.into_iter().map(|(_, passage)| passage).collect())
}

// Version operations take the records lock. Pin before entering the thread transaction.
fn pin(s: &Session<'_>, doc: &str, text: &str) -> Result<Option<String>> {
    let docs_root = s.ctx.docs_root()?;
    let path = live_path(Path::new(doc), &docs_root).context("Invalid document path.")?;
    if scope_of(&s.ctx.project(), path).is_none() {
        return Ok(None);
    }
    let live = s
        .ctx
        .services()
        .live()
        .context("Live documents unavailable.")?;
    let versions = live.versions.get().context("Versions unavailable.")?;
    let baseline = versions.pin_current(path, Author::Person(s.person.id.clone()))?;
    anyhow::ensure!(
        versions.text_at(path, &baseline)? == text,
        "The selected passage changed."
    );
    Ok(Some(baseline.0))
}

fn check_summary(s: &Session<'_>, feature: &str, input: &Start) -> Answer<()> {
    let Some(key) = &input.summary_id else {
        return if input.summary_quote.is_none() {
            Ok(())
        } else {
            Err(bad("Missing summary id."))
        };
    };
    if summary::key_for_feature(key, feature).is_none() {
        return Err(missing());
    }
    let view = summary::read(s.ctx, s.person, feature, key).map_err(failure)?;
    let sentence = input
        .summary_quote
        .as_deref()
        .map(crate::planning::summary::format::sentence_id);
    let cited = view.passages.iter().any(|(id, passages)| {
        sentence.as_ref().is_none_or(|expected| expected == id)
            && input.anchors.iter().all(|a| {
                passages.iter().any(|p| {
                    p.doc_path == a.doc_path
                        && p.start == a.start as usize
                        && p.end == a.end as usize
                        && p.quote == a.quote
                })
            })
    });
    if input.anchors.is_empty() || !cited {
        return Err(bad("The cited passages changed."));
    }
    Ok(())
}

fn validate_start(input: &Start, s: &Session<'_>, feature: &str) -> Answer<()> {
    threads::validate_body(&input.body).map_err(failure)?;
    match (input.kind, input.anchors.first()) {
        (records::ThreadKind::Document, None) => {}
        (records::ThreadKind::Passage, Some(a)) if a.doc_path == input.doc_path => {}
        _ => {
            return Err(bad(
                "Thread kind or home document does not match the passages.",
            ))
        }
    }
    if input.suggestion.is_some() {
        s.require(feature, Action::AttachSuggestion, false)?;
        if input.anchors.len() != 1 {
            return Err(bad("A suggestion needs one passage."));
        }
    }
    check_summary(s, feature, input)
}

pub(super) fn start(req: &ApiRequest<'_>, s: &Session<'_>) -> Answer {
    let input: Start = req.json()?;
    let feature = feature_of_doc(s.ctx, &input.doc_path)?;
    if input.feature != feature {
        return Err(missing());
    }
    let role = s.require(&feature, Action::StartThread, false)?;
    validate_start(&input, s, &feature)?;
    let passages = read_passages(s, &feature, &input.anchors)?;
    let new = threads::NewThread {
        feature: &feature,
        doc_path: &input.doc_path,
        kind: input.kind,
        passages: &passages,
        summary_id: input.summary_id,
        summary_quote: input.summary_quote,
    };
    let thread =
        s.db.write(|tx| {
            // Stamped under the records lock, so stamp order equals commit order for inbox marks.
            let now = Utc::now().to_rfc3339();
            let (thread, comment) = threads::start(tx, new, &s.person.id, role, &input.body, &now)?;
            if let Some(suggestion) = input.suggestion {
                let passage = passages.first().context("Missing suggestion passage.")?;
                suggest::attach(
                    tx,
                    &comment,
                    role,
                    &passage.anchor.quote,
                    &suggestion.replacement,
                )?;
            }
            anyhow::Ok(thread)
        })
        .map_err(failure)?;
    s.publish(&thread)
}

pub(super) fn reply(req: &ApiRequest<'_>, s: &Session<'_>) -> Answer {
    let input: Reply = req.json()?;
    let row = s.thread(&input.thread)?;
    let own = row.created_by == s.person.id;
    let role = s.require(&row.feature, Action::StartThread, own)?;
    threads::validate_body(&input.body).map_err(failure)?;
    let suggestion = if let Some(suggestion) = input.suggestion {
        s.require(&row.feature, Action::AttachSuggestion, own)?;
        Some((
            suggest::against_text(s.ctx, &row.id).map_err(failure)?,
            suggestion,
        ))
    } else {
        None
    };
    s.db.write(|tx| {
        // Stamped under the records lock, so stamp order equals commit order for inbox marks.
        let now = Utc::now().to_rfc3339();
        let (_, comment) =
            threads::reply_with_id(tx, &row.id, &s.person.id, role, &input.body, &now)?;
        if let Some((against, suggestion)) = suggestion {
            suggest::attach(tx, &comment, role, &against, &suggestion.replacement)?;
        }
        anyhow::Ok(())
    })
    .map_err(failure)?;
    s.publish(&row.id)
}

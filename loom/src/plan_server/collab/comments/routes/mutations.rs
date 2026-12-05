use super::*;
use chrono::Utc;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    comment: String,
    body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delete {
    comment: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThreadId {
    thread: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SuggestionId {
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Accept {
    id: String,
    seen: Option<String>,
    confirm: Option<suggest::AcceptConfirm>,
}

fn require_author(s: &Session<'_>, comment: &str) -> Answer<FeatureRole> {
    let comment = id(comment)?;
    let (parent, author) =
        s.db.read(|c| threads::comment_parent(c, comment))
            .map_err(failure)?;
    s.require(
        &parent.feature,
        Action::EditOwnComment,
        author == s.person.id,
    )
}

pub(super) fn edit(req: &ApiRequest<'_>, s: &Session<'_>) -> Answer {
    let input: Edit = req.json()?;
    let role = require_author(s, &input.comment)?;
    threads::validate_body(&input.body).map_err(failure)?;
    let thread =
        s.db.write(|tx| {
            // Stamped under the records lock: an edit's mentions reach the inbox at edited_at.
            let now = Utc::now().to_rfc3339();
            threads::edit(tx, &input.comment, &s.person.id, role, &input.body, &now)
        })
        .map_err(failure)?;
    s.publish(&thread)
}

pub(super) fn delete(req: &ApiRequest<'_>, s: &Session<'_>) -> Answer {
    let input: Delete = req.json()?;
    let role = require_author(s, &input.comment)?;
    let now = Utc::now().to_rfc3339();
    let result =
        s.db.write(|tx| threads::delete(tx, &input.comment, &s.person.id, role, &now))
            .map_err(failure)?;
    publish_deletion(s.ctx, &result, Some(&s.person.id));
    if result.gone {
        return ok(&serde_json::json!({ "thread": null }));
    }
    s.view(&result.thread)
}

fn set_state(req: &ApiRequest<'_>, s: &Session<'_>, state: records::ThreadState) -> Answer {
    let input: ThreadId = req.json()?;
    let row = s.thread(&input.thread)?;
    let role = s.require(
        &row.feature,
        Action::ResolveThread,
        row.created_by == s.person.id,
    )?;
    let now = Utc::now().to_rfc3339();
    s.db.write(|tx| threads::set_state(tx, &row.id, &s.person.id, role, state, &now))
        .map_err(failure)?;
    s.publish(&row.id)
}

pub(super) fn resolve(req: &ApiRequest<'_>, s: &Session<'_>) -> Answer {
    set_state(req, s, records::ThreadState::Resolved)
}

pub(super) fn reopen(req: &ApiRequest<'_>, s: &Session<'_>) -> Answer {
    set_state(req, s, records::ThreadState::Open)
}

fn require_decider(s: &Session<'_>, value: &str) -> Answer<()> {
    let id = id(value)?;
    let row =
        s.db.read(|c| records::suggestion(c, id))
            .map_err(failure)?
            .ok_or_else(missing)?;
    s.require(&row.feature, Action::DecideSuggestion, false)?;
    Ok(())
}

pub(super) fn accept(req: &ApiRequest<'_>, s: &Session<'_>) -> Answer {
    let input: Accept = req.json()?;
    require_decider(s, &input.id)?;
    let answer = suggest::accept(
        s.ctx,
        s.person,
        &input.id,
        input.seen.as_deref(),
        input.confirm,
    )
    .map_err(failure)?;
    ok(&answer)
}

pub(super) fn reject(req: &ApiRequest<'_>, s: &Session<'_>) -> Answer {
    let input: SuggestionId = req.json()?;
    require_decider(s, &input.id)?;
    let thread = suggest::reject(s.ctx, s.person, &input.id).map_err(failure)?;
    s.view(&thread)
}

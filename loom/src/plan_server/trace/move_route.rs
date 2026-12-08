//! `POST /api/findings/move`: move findings into a group, which pins every moved entry.

use serde::Deserialize;

use super::status_many_route::check_ids;
use super::status_route::{check_feature, update_ledger};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::planning::findings::{
    next_group_id, parse, set_group, set_pinned, upsert_group, FindingGroup, Ledger,
    MAX_GROUP_MEMBERS,
};
use crate::utils::text::single_line;

/// The `group` of a move that creates its destination.
const NEW_GROUP: &str = "new";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveRequest {
    feature: String,
    ids: Vec<String>,
    /// The `normalized_hash` of the ledger text the reader opened.
    hash: String,
    /// An existing `G-<n>`, or `new` with a `title`.
    group: String,
    title: Option<String>,
}

pub fn move_route(req: &ApiRequest<'_>) -> ApiResponse {
    let body: MoveRequest = match req.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    if let Err(response) = check_feature(req, &body.feature) {
        return response;
    }
    if let Err(response) = check_ids(&body.ids) {
        return response;
    }
    let title = body.title.as_deref().map(single_line);
    let named = title.as_deref().is_some_and(|title| !title.is_empty());
    if (body.group == NEW_GROUP) != named {
        return ApiResponse::error(
            400,
            "bad_request",
            "a title goes with a new group, and only with one",
        );
    }
    update_ledger(req, &body.feature, &body.hash, |text| {
        moved(text, &body.ids, &body.group, title.as_deref())
    })
}

/// `text` with every id in the destination group and pinned. Nothing is returned unless all of
/// them can go there.
fn moved(text: &str, ids: &[String], group: &str, title: Option<&str>) -> Result<String, String> {
    let ledger = parse(text);
    if let Some(id) = ids
        .iter()
        .find(|id| !ledger.findings.iter().any(|f| f.id == **id))
    {
        return Err(format!("the ledger has no such finding: {id}"));
    }
    let (mut text, group) = match title {
        Some(title) => with_new_group(text, &ledger, ids, title)?,
        None => (text.to_owned(), group.to_owned()),
    };
    let staying = ledger
        .findings
        .iter()
        .filter(|f| f.group.as_deref() == Some(&group) && !ids.contains(&f.id))
        .count();
    if staying + ids.len() > MAX_GROUP_MEMBERS {
        return Err(format!(
            "a group holds at most {MAX_GROUP_MEMBERS} findings"
        ));
    }
    text = set_group(&text, ids, Some(&group)).map_err(|error| error.to_string())?;
    for id in ids {
        text = set_pinned(&text, id, true).map_err(|error| error.to_string())?;
    }
    Ok(text)
}

/// A group a person named is pinned, so the sort keeps the name. It takes the highest importance
/// among the entries that start it.
fn with_new_group(
    text: &str,
    ledger: &Ledger,
    ids: &[String],
    title: &str,
) -> Result<(String, String), String> {
    let id = next_group_id(ledger);
    let moving = ledger.findings.iter().filter(|f| ids.contains(&f.id));
    let group = FindingGroup {
        id: id.clone(),
        title: title.to_owned(),
        importance: moving.map(|f| f.importance).max().unwrap_or_default(),
        pinned: true,
        ..FindingGroup::default()
    };
    let text = upsert_group(text, group).map_err(|error| error.to_string())?;
    Ok((text, id))
}

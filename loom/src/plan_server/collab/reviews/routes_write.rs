use serde::Deserialize;

use crate::plan_server::hosted::access::{denied_response, Action};
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::reviews::ReviewPanelView;

use super::super::{answers, panel::ReviewDocument, records::Verdict, requests};
use super::{can_read, internal, not_found, signed_in, valid_version};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestBody {
    doc_path: String,
    reviewers: Vec<String>,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WithdrawBody {
    doc_path: String,
    reviewer: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerBody {
    doc_path: String,
    verdict: Verdict,
    version: Option<String>,
    note: Option<String>,
    body: Option<String>,
    client_id: String,
}

pub(super) fn request(req: &ApiRequest<'_>) -> ApiResponse {
    let write = || {
        let body: RequestBody = req.json()?;
        let (person, doc) = target(req, &body.doc_path, Action::RequestReview)?;
        let reviewers = body
            .reviewers
            .into_iter()
            .map(reviewer_id)
            .collect::<Result<Vec<_>, _>>()?;
        panel_response(requests::request(
            req.ctx,
            person,
            &doc,
            &reviewers,
            body.note.as_deref(),
        ))
    };
    write().unwrap_or_else(|response| response)
}

pub(super) fn withdraw(req: &ApiRequest<'_>) -> ApiResponse {
    let write = || {
        let body: WithdrawBody = req.json()?;
        let (person, doc) = target(req, &body.doc_path, Action::RequestReview)?;
        let reviewer = reviewer_id(body.reviewer)?;
        panel_response(requests::withdraw(req.ctx, person, &doc, &reviewer))
    };
    write().unwrap_or_else(|response| response)
}

pub(super) fn answer(req: &ApiRequest<'_>) -> ApiResponse {
    let write = || {
        let body: AnswerBody = req.json()?;
        let (person, doc) = target(req, &body.doc_path, Action::Approve)?;
        if body.version.as_deref().is_some_and(|id| !valid_version(id)) {
            return Err(ApiResponse::error(
                400,
                "bad_request",
                "Invalid review version.",
            ));
        }
        let input = answers::AnswerInput {
            verdict: body.verdict,
            version: body.version.as_deref(),
            note: body.note.as_deref(),
            body: body.body.as_deref(),
            client_id: &body.client_id,
        };
        panel_response(answers::answer(req.ctx, person, &doc, &input))
    };
    write().unwrap_or_else(|response| response)
}

fn target<'a>(
    req: &'a ApiRequest<'_>,
    path: &str,
    action: Action,
) -> Result<(&'a Person, ReviewDocument), ApiResponse> {
    let person = signed_in(req)?;
    let doc = ReviewDocument::load(req.ctx, path).map_err(|_| not_found())?;
    req.ctx
        .access()
        .require_for_id(person, Some(doc.feature()), action, false)
        .map_err(|why| denied_response(&why))?;
    if !can_read(req, person, doc.feature(), path) {
        return Err(not_found());
    }
    req.ctx
        .refuse_if_stopping()
        .map_err(|why| ApiResponse::error(503, "stopping", why))?;
    Ok((person, doc))
}

fn reviewer_id(id: String) -> Result<PersonId, ApiResponse> {
    if id.trim().is_empty() || id.chars().count() > 256 || id.chars().any(char::is_control) {
        return Err(ApiResponse::error(
            400,
            "bad_request",
            "Invalid reviewer id.",
        ));
    }
    Ok(PersonId(id))
}

fn panel_response(result: anyhow::Result<ReviewPanelView>) -> Result<ApiResponse, ApiResponse> {
    let error = match result {
        Ok(panel) => return Ok(ApiResponse::json(200, &panel)),
        Err(error) => error,
    };
    // Report the service's known input refusals without exposing storage or version errors.
    let message = error.root_cause().to_string();
    match message.as_str() {
        "The document changed again." => Err(ApiResponse::error(409, "changed_version", &message)),
        "Choose at least one reviewer."
        | "Unknown reviewer."
        | "Reviewers need comment rights."
        | "A review note holds at most 1,000 characters."
        | "Invalid review client id."
        | "Requesting changes requires a comment."
        | "Approving requires a version."
        | "Review client id was already used."
        | "A comment needs text."
        | "A comment holds at most 10,000 characters." => {
            Err(ApiResponse::error(400, "bad_request", &message))
        }
        _ => Err(internal(error)),
    }
}

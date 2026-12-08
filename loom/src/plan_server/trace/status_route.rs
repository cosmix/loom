//! `POST /api/findings/status`: drop or reopen one ledger entry, and the guarded ledger save the
//! other findings routes share.

use std::borrow::Cow;

use serde::Deserialize;

use crate::plan_server::files::save::{
    outcome_response, refusal_response, save_gated, SaveOutcome, SaveRequest,
};
use crate::plan_server::hosted::access::{denied_response, Action, Target};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::paths::to_doc_rel;
use crate::plan_server::wire::trace::{FindingKindView, FindingStatusView};
use crate::planning::discover::read_doc;
use crate::planning::findings::{ledger_path, parse, set_pinned, set_status, FindingStatus};
use crate::planning::kinds::is_feature_name;
use crate::planning::sections::normalized_hash;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusRequest {
    feature: String,
    id: String,
    /// The `normalized_hash` of the ledger text the reader opened.
    hash: String,
    status: FindingStatusView,
}

pub fn status_route(req: &ApiRequest<'_>) -> ApiResponse {
    let body: StatusRequest = match req.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    if let Err(response) = check_feature(req, &body.feature) {
        return response;
    }
    let status = match status_of(&body.status) {
        Ok(status) => status,
        Err(message) => return ApiResponse::error(400, "bad_request", message),
    };
    write_status(req, &body, &status)
}

pub(in crate::plan_server) fn check_feature(
    req: &ApiRequest<'_>,
    feature: &str,
) -> Result<(), ApiResponse> {
    if !is_feature_name(feature) {
        return Err(ApiResponse::error(
            400,
            "bad_request",
            "the feature name is invalid",
        ));
    }
    if let Some(person) = req.person.as_deref() {
        let target = Target::Feature(feature.to_owned());
        if let Err(denied) =
            req.ctx
                .access()
                .require(person, &target, Action::TriageFindings, false)
        {
            return Err(denied_response(&denied));
        }
    } else if req.ctx.project().feature(feature).is_none() {
        return Err(ApiResponse::error(404, "not_found", "no such feature"));
    }
    Ok(())
}

fn write_status(req: &ApiRequest<'_>, body: &StatusRequest, status: &FindingStatus) -> ApiResponse {
    update_ledger(req, &body.feature, &body.hash, |text| {
        apply_status(req, text, std::slice::from_ref(&body.id), status)
    })
}

/// The name `Decided-by:` records for the request: the person's, or `you` when solo.
fn decided_by<'a>(req: &'a ApiRequest<'_>) -> Cow<'a, str> {
    req.person
        .as_deref()
        .map_or("you".into(), |person| person_name(&person.display_name))
}

/// `name` unless it starts with `claude` in any case: the sort writes `claude` and the chat
/// writers `claude (chat)`, so a person with such a name gets a suffix that tells them apart.
pub(super) fn person_name(name: &str) -> Cow<'_, str> {
    if name.trim_start().to_ascii_lowercase().starts_with("claude") {
        Cow::Owned(format!("{name} (person)"))
    } else {
        Cow::Borrowed(name)
    }
}

/// `text` with `status` set on every id of `ids`, or the first id the ledger lacks. A reopen
/// pins the entry, so the sort leaves it open. A drop acts on open entries only: on any other it
/// would overwrite the closure's reason, citation and `Decided-by:`.
pub(super) fn apply_status(
    req: &ApiRequest<'_>,
    text: &str,
    ids: &[String],
    status: &FindingStatus,
) -> Result<String, String> {
    if matches!(status, FindingStatus::Dropped(_)) {
        refuse_not_open(text, ids)?;
    }
    let mut text = text.to_owned();
    for id in ids {
        let unknown = |_| format!("the ledger has no such finding: {id}");
        text = set_status(&text, id, status, Some(&decided_by(req))).map_err(unknown)?;
        if status.is_open() {
            text = set_pinned(&text, id, true).map_err(unknown)?;
        }
    }
    Ok(text)
}

/// The first id of `ids` whose entry is not open, as the refusal; unknown ids fall to the writer.
fn refuse_not_open(text: &str, ids: &[String]) -> Result<(), String> {
    let ledger = parse(text);
    let closed = ids.iter().find(|id| {
        let found = ledger.findings.iter().find(|f| f.id == **id);
        found.is_some_and(|f| !f.status.is_open())
    });
    match closed {
        Some(id) => Err(format!("{id} is not open, so it cannot be dropped")),
        None => Ok(()),
    }
}

pub(super) fn update_ledger(
    req: &ApiRequest<'_>,
    feature: &str,
    hash: &str,
    transform: impl FnOnce(&str) -> Result<String, String>,
) -> ApiResponse {
    let docs_root = match req.ctx.docs_root_or_respond() {
        Ok(docs_root) => docs_root,
        Err(response) => return response,
    };
    let rel = ledger_path(feature, &docs_root);
    let Ok(text) = read_doc(req.ctx.root(), &rel) else {
        return ApiResponse::error(404, "not_found", "the feature has no findings ledger");
    };
    // The new text is built from this read, so it must be the text the reader opened: a file that
    // changed away and back since would otherwise take text built from the middle version.
    let current_hash = normalized_hash(&text);
    if current_hash != hash {
        return outcome_response(SaveOutcome::Conflict {
            current_text: text,
            current_hash,
        });
    }
    let new_text = match transform(&text) {
        Ok(text) => text,
        Err(message) => return ApiResponse::error(400, "bad_request", &message),
    };
    let Some(path) = rel.to_str().and_then(|rel| to_doc_rel(rel, &docs_root)) else {
        return ApiResponse::error(500, "internal", "the ledger path is invalid");
    };
    let save = SaveRequest {
        path,
        text: &new_text,
        opened_hash: hash,
        force: false,
    };
    match save_gated(req.ctx, req.browser, save) {
        Ok(outcome) => outcome_response(outcome),
        Err(refusal) => refusal_response(req.ctx, &refusal),
    }
}

/// The ledger status a request asks for, or the reason it is refused.
pub(super) fn status_of(view: &FindingStatusView) -> Result<FindingStatus, &'static str> {
    let detail = view.detail.as_deref().map(str::trim);
    match (view.kind, detail) {
        (FindingKindView::Open, None) => Ok(FindingStatus::Open),
        (FindingKindView::Open, Some(_)) => Err("an open status has no detail"),
        (FindingKindView::Dropped, detail) => Ok(FindingStatus::Dropped(
            detail.unwrap_or_default().to_owned(),
        )),
        (FindingKindView::Closed | FindingKindView::Duplicate, _) => {
            Err("only open or dropped statuses may be set")
        }
    }
}

#[cfg(test)]
#[test]
fn test_status_route_requires_triage_permission() {
    use crate::fs::docs_root::DocsRoot;
    use crate::plan_server::hosted::access::FeatureRole;
    use crate::plan_server::tests::support::{json_body, post_as, serve_hosted_with, skip, status};

    if skip("test_status_route_requires_triage_permission") {
        return;
    }
    let server = serve_hosted_with("ada", &[("bo", FeatureRole::Editor)]);
    let ledger = server
        .ctx
        .root()
        .join(ledger_path("alpha", &DocsRoot::default()));
    std::fs::create_dir_all(ledger.parent().expect("ledger directory"))
        .expect("make ledger directory");
    let text = "# Findings\n\n## F-1 Flag\n\nStatus: open\n\nRename the flag.\n";
    std::fs::write(&ledger, text).expect("write ledger");
    let body = serde_json::json!({
        "feature": "alpha", "id": "F-1", "hash": "stale", "status": {"kind": "open"}
    });
    let post = |person| {
        post_as(
            &server,
            person,
            "/api/findings/status",
            "application/json",
            &body.to_string(),
        )
    };
    let viewer = post("carol");
    let editor = post("bo");
    server.stop().expect("stop hosted planner");
    assert_eq!(status(&viewer), 403, "{viewer}");
    assert_eq!(json_body(&viewer)["error"], "forbidden_role");
    assert!(!viewer.contains("Rename the flag."));
    assert_eq!(status(&editor), 409, "{editor}");
    assert!(editor.contains("Rename the flag."));
}

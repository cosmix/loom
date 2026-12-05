use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::records::{AnswerRow, RequestRow, Verdict};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::versions::VersionId;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewState {
    Requested,
    Approved,
    Stale,
    ChangesRequested,
    Withdrawn,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReviewerState {
    pub reviewer: PersonId,
    pub state: ReviewState,
    pub version: Option<VersionId>,
    pub unrequested: bool,
    pub changed_since: bool,
}

pub fn reviewer_states(
    requests: &[RequestRow],
    answers: &[AnswerRow],
    changed_since: &dyn Fn(&Path, &VersionId) -> anyhow::Result<bool>,
    paths: &[PathBuf],
) -> Vec<ReviewerState> {
    let paths: BTreeSet<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let mut latest = BTreeMap::<_, (Option<&RequestRow>, Option<&AnswerRow>)>::new();
    for request in requests {
        let current = &mut latest.entry(&request.reviewer).or_default().0;
        if current
            .is_none_or(|row| (&row.requested_at, &row.id) < (&request.requested_at, &request.id))
        {
            *current = Some(request);
        }
    }
    for answer in answers {
        let current = &mut latest.entry(&answer.reviewer).or_default().1;
        if current.is_none_or(|row| (&row.answered_at, &row.id) < (&answer.answered_at, &answer.id))
        {
            *current = Some(answer);
        }
    }
    let mut states: Vec<_> = latest
        .into_iter()
        .map(|(reviewer, (request, answer))| {
            reviewer_state(reviewer, request, answer, changed_since, &paths)
        })
        .collect();
    states.sort_by_key(|row| row.unrequested);
    states
}

fn reviewer_state(
    reviewer: &PersonId,
    request: Option<&RequestRow>,
    answer: Option<&AnswerRow>,
    changed_since: &dyn Fn(&Path, &VersionId) -> anyhow::Result<bool>,
    paths: &BTreeSet<&Path>,
) -> ReviewerState {
    let withdrawn = request
        .and_then(|row| row.withdrawn_at.as_deref())
        .is_some_and(|at| answer.is_none_or(|row| at >= row.answered_at.as_str()));
    let mut state = ReviewerState {
        reviewer: reviewer.clone(),
        state: if withdrawn {
            ReviewState::Withdrawn
        } else {
            ReviewState::Requested
        },
        version: None,
        unrequested: false,
        changed_since: false,
    };
    if let Some(answer) = answer.filter(|_| !withdrawn) {
        state.changed_since = manifest_changed(answer, changed_since, paths);
        state.state = match answer.verdict {
            Verdict::Approve if state.changed_since => ReviewState::Stale,
            Verdict::Approve => ReviewState::Approved,
            Verdict::Changes => ReviewState::ChangesRequested,
        };
        state.version = Some(VersionId(answer.version.clone()));
        state.unrequested = answer.request.is_none();
    }
    state
}

fn manifest_changed(
    answer: &AnswerRow,
    changed_since: &dyn Fn(&Path, &VersionId) -> anyhow::Result<bool>,
    paths: &BTreeSet<&Path>,
) -> bool {
    let Ok(baselines) = serde_json::from_str::<Vec<(PathBuf, VersionId)>>(&answer.versions_json)
    else {
        tracing::warn!(answer = %answer.id, "cannot read review version baselines");
        return true;
    };
    let manifest: BTreeSet<&Path> = baselines.iter().map(|(path, _)| path.as_path()).collect();
    if &manifest != paths || manifest.len() != baselines.len() {
        return true;
    }
    baselines
        .iter()
        .any(|(path, version)| match changed_since(path, version) {
            Ok(changed) => changed,
            Err(error) => {
                tracing::warn!(?path, version = %version.0, %error, "cannot check review version");
                true
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(at: &str, version: &str, versions_json: &str) -> AnswerRow {
        AnswerRow {
            id: version.into(),
            feature: "alpha".into(),
            doc_key: "path:doc/part.md".into(),
            doc_path: "doc/part.md".into(),
            reviewer: PersonId("ana".into()),
            request: None,
            verdict: Verdict::Approve,
            note: None,
            thread: None,
            version: version.into(),
            answered_at: at.into(),
            versions_json: versions_json.into(),
            client_id: None,
        }
    }

    #[test]
    fn test_reviewer_states_uses_latest_answer_in_unsorted_history() {
        let latest = answer("2026-12-05T10:00:00Z", "v2", r#"[["doc/part.md","v2"]]"#);
        let earlier = answer("2026-12-05T09:00:00Z", "v1", r#"[["doc/part.md","v1"]]"#);
        let states = reviewer_states(
            &[],
            &[latest, earlier],
            &|_, version| Ok(version.0 == "v1"),
            &[PathBuf::from("doc/part.md")],
        );
        assert_eq!(states.len(), 1);
        assert_eq!(states[0].state, ReviewState::Approved);
        assert_eq!(states[0].version, Some(VersionId("v2".into())));
    }

    #[test]
    fn test_reviewer_states_treats_duplicate_baselines_as_stale() {
        let ambiguous = answer(
            "2026-12-05T10:00:00Z",
            "v2",
            r#"[["doc/part.md","v1"],["doc/part.md","v2"]]"#,
        );
        let states = reviewer_states(
            &[],
            &[ambiguous],
            &|_, _| Ok(false),
            &[PathBuf::from("doc/part.md")],
        );
        assert_eq!(states[0].state, ReviewState::Stale);
    }
}

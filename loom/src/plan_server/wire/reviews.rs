//! Wire views for hosted reviews and settle snapshots.

use serde::{Deserialize, Serialize};

use super::hosted::PersonView;
pub use crate::plan_server::collab::reviews::records::{Verdict, WithdrawReason};
pub use crate::plan_server::collab::reviews::state::ReviewState;
use crate::plan_server::hosted::access::FeatureRole;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReviewsMessage {
    Panel {
        feature: String,
        doc_path: String,
        panel: ReviewPanelView,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReviewPanelView {
    pub doc_key: String,
    pub doc_path: String,
    pub reviewers: Vec<ReviewerView>,
    pub open_threads: u32,
    pub settled: Option<SettledView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_version: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReviewerView {
    pub person: PersonView,
    pub state: ReviewState,
    pub version: Option<String>,
    pub unrequested: bool,
    pub requested_by: Option<PersonView>,
    pub note: Option<String>,
    pub thread: Option<String>,
    pub at: Option<String>,
    pub withdrawn_reason: Option<WithdrawReason>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub changed_since: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<ReviewAnswerView>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReviewAnswerView {
    pub verdict: Verdict,
    pub version: String,
    pub note: Option<String>,
    pub thread: Option<String>,
    pub at: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SettledView {
    pub by: PersonView,
    pub at: String,
    pub version: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SettleSnapshotView {
    pub version: String,
    pub settled_by: PersonView,
    pub settled_at: String,
    pub reviewers: Vec<ReviewerView>,
    pub open_threads: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SettlePreviewView {
    pub reviewers: Vec<ReviewerView>,
    pub open_threads: u32,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReviewCandidate {
    pub person: PersonView,
    pub role: FeatureRole,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_panel_serialization_omits_empty_optional_fields() -> anyhow::Result<()> {
        let frame = json!({
            "event": "panel",
            "feature": "alpha",
            "doc_path": "doc/part.md",
            "panel": {
                "doc_key": "path:doc/part.md",
                "doc_path": "doc/part.md",
                "open_threads": 0,
                "settled": null,
                "reviewers": [{
                    "person": { "id": "ana", "display_name": "Ana" },
                    "state": "withdrawn",
                    "version": null,
                    "unrequested": false,
                    "requested_by": null,
                    "note": null,
                    "thread": null,
                    "at": null,
                    "withdrawn_reason": "cannot_comment"
                }]
            }
        });
        let parsed: ReviewsMessage = serde_json::from_value(frame.clone())?;
        assert_eq!(serde_json::to_value(parsed)?, frame);
        Ok(())
    }
}

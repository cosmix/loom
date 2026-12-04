//! Wire views for hosted document history, comparisons and restores.

use serde::{Deserialize, Serialize};

use super::hosted::PersonView;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AuthorView {
    Person {
        id: String,
        name: String,
    },
    Claude {
        chat: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        asker: Option<Person>,
    },
    Suggestion {
        suggester: Person,
        accepted_by: Person,
    },
    Repository {
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credit {
    pub role: CreditRole,
    pub author: AuthorView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreditRole {
    Contributor,
    Asker,
    Restorer,
    Settler,
    Suggester,
    Accepter,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionView {
    pub id: String,
    pub kind: VersionKind,
    pub made_at: u64,
    pub people: Vec<Credit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    pub added: u32,
    pub removed: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restored: Option<Restored>,
    pub checkpoints: usize,
    pub group: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<CommitInfo>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionKind {
    Edit,
    ClaudeTurn,
    Settle,
    Restore,
    RepositoryChange,
    Commit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Restored {
    pub version: String,
    pub block: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommitInfo {
    pub author: String,
    pub short_id: String,
    pub message: String,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryPage {
    pub feature: String,
    pub versions: Vec<VersionView>,
    pub more: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureHistoryPage {
    pub feature: String,
    pub versions: Vec<FeatureVersion>,
    pub more: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureVersion {
    pub path: String,
    pub gone: bool,
    pub version: VersionView,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComparisonView {
    pub feature: String,
    pub before: String,
    pub after: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub to: String,
    pub passages: Vec<PassageView>,
    pub contributors: Vec<AuthorView>,
}

/// Ranges are half-open UTF-8 byte offsets into the two LF texts.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassageView {
    pub before: [usize; 2],
    pub after: [usize; 2],
    pub block: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<AuthorView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_author: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestorePreview {
    pub open_by: Vec<PersonView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub running_turn: Option<RunningTurn>,
    pub has_errors: bool,
    pub locked: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunningTurn {
    pub chat: String,
    pub turn: String,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoreRequest {
    pub path: String,
    pub version: String,
    pub with_errors: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block: Option<RestoreBlock>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoreBlock {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    pub to: String,
    pub before: [usize; 2],
    pub after: [usize; 2],
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoreReply {
    pub version: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::de::DeserializeOwned;
    use serde_json::Value;

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fixture {
        history_page: HistoryPage,
        feature_page: FeatureHistoryPage,
        comparison: ComparisonView,
        restore_preview: RestorePreview,
        restore_request: RestoreRequest,
        restore_reply: RestoreReply,
    }

    fn assert_fixture<T: DeserializeOwned + Serialize>(fixture: &str) {
        let expected: Value = serde_json::from_str(fixture).unwrap();
        let value: T = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(serde_json::to_value(value).unwrap(), expected);
    }

    #[test]
    fn test_history_fixture_matches_both_wire_copies() {
        let fixture = include_str!("fixtures/history.json");
        assert_eq!(
            fixture,
            include_str!("../../../../web/src/plan/api/fixtures/history.json")
        );
        assert_fixture::<Fixture>(fixture);
    }
}

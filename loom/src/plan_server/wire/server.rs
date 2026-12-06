//! Wire types for server status and command refusals.

use serde::{Deserialize, Serialize};

use super::hosted::PersonView;
use crate::plan_server::hosted::membership::levels::PlannerLevel;
use crate::plan_server::ids::PublicId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerInfo {
    pub project: String,
    pub project_key: String,
    pub port: u16,
    pub remote: bool,
    pub read_only: Vec<MissingPrereq>,
    pub stopping: bool,
    /// The project's docs root, e.g. `doc`: the directory part of every document path.
    pub docs_root: String,
    #[serde(default = "summaries_auto_default")]
    pub summaries_auto: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hosted: Option<HostedView>,
    pub you: You,
}

fn summaries_auto_default() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostedView {
    pub open: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_out_url: Option<String>,
    pub may_create: bool,
    pub needs_nickname: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<PlannerLevel>,
    pub email_identifies: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MissingPrereq {
    pub what: PrereqKind,
    pub message: String,
    pub fix: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrereqKind {
    Tmux,
    Claude,
    ClaudeLogin,
    Sandbox,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct You {
    pub public_id: PublicId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<PersonView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refused {
    pub command: String,
    pub reason: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{de::DeserializeOwned, Serialize};
    use serde_json::{json, Value};

    fn assert_fixture<T: DeserializeOwned + Serialize>(fixture: &str) {
        let expected: Value = serde_json::from_str(fixture).unwrap();
        let model: T = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(serde_json::to_value(model).unwrap(), expected);
    }

    #[test]
    fn server_info_fixture_matches_serde_output() {
        let fixture = include_str!("../../../../web/src/plan/api/fixtures/server-info.json");
        let mut expected: Value = serde_json::from_str(fixture).unwrap();
        expected["summaries_auto"] = json!(true);
        let info: ServerInfo = serde_json::from_str(fixture).unwrap();
        assert_eq!(serde_json::to_value(info).unwrap(), expected);
    }

    #[test]
    fn test_round_trip_hosted_server_info() {
        let fixture = include_str!("../../../../web/src/plan/api/fixtures/server-info-hosted.json");
        assert_fixture::<ServerInfo>(fixture);
        let mut expected: Value = serde_json::from_str(fixture).unwrap();
        expected["hosted"]["level"] = json!("superowner");
        let info: ServerInfo = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(serde_json::to_value(info).unwrap(), expected);
    }

    #[test]
    fn test_round_trip_hosted_you() {
        assert_fixture::<You>(include_str!(
            "../../../../web/src/plan/api/fixtures/you-hosted.json"
        ));
    }

    #[test]
    fn refused_fixture_matches_serde_output() {
        assert_fixture::<Refused>(include_str!(
            "../../../../web/src/plan/api/fixtures/refused.json"
        ));
    }

    #[test]
    fn enum_values_use_snake_case() {
        for (kind, value) in [
            (PrereqKind::Tmux, "tmux"),
            (PrereqKind::Claude, "claude"),
            (PrereqKind::ClaudeLogin, "claude_login"),
            (PrereqKind::Sandbox, "sandbox"),
        ] {
            assert_eq!(serde_json::to_value(kind).unwrap(), json!(value));
        }
    }

    #[test]
    fn structs_reject_unknown_fields() {
        let mut value: Value = serde_json::from_str(include_str!(
            "../../../../web/src/plan/api/fixtures/server-info.json"
        ))
        .unwrap();
        value["you"]["unexpected"] = json!(true);
        assert!(serde_json::from_value::<ServerInfo>(value).is_err());
        assert!(serde_json::from_value::<Refused>(json!({
            "command": "save", "reason": "denied", "unexpected": true
        }))
        .is_err());
    }

    #[test]
    fn test_reject_unknown_fields_in_hosted_views() {
        let mut value: Value = serde_json::from_str(include_str!(
            "../../../../web/src/plan/api/fixtures/server-info-hosted.json"
        ))
        .unwrap();
        value["hosted"]["unexpected"] = json!(true);
        assert!(serde_json::from_value::<ServerInfo>(value).is_err());

        let mut value: Value = serde_json::from_str(include_str!(
            "../../../../web/src/plan/api/fixtures/you-hosted.json"
        ))
        .unwrap();
        value["person"]["unexpected"] = json!(true);
        assert!(serde_json::from_value::<You>(value).is_err());
    }
}

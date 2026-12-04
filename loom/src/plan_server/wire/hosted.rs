//! Wire views shared by hosted planner features.

use serde::{Deserialize, Serialize};

use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::hosted::membership::levels::PlannerLevel;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonView {
    pub id: String,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
}

impl From<&Person> for PersonView {
    fn from(person: &Person) -> Self {
        Self {
            id: person.id.0.clone(),
            display_name: person.display_name.clone(),
            email: person.email.clone(),
            avatar: person.avatar.clone(),
        }
    }
}

/// A person's effective role in a feature after their own grant changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MembershipChangedView {
    pub feature: String,
    pub role: FeatureRole,
}

/// A person's planner level after it changed; `None` for no level.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelChangedView {
    pub level: Option<PlannerLevel>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RolesView {
    pub owners: Vec<RoleOwnerView>,
    pub grants: Vec<RoleGrantView>,
    pub groups: Vec<GroupGrantView>,
    pub pending: Vec<PendingGrantView>,
    pub log: Vec<RoleLogView>,
    pub may_manage: bool,
    pub groups_known: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleOwnerView {
    pub person: PersonView,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleGrantView {
    pub person: PersonView,
    pub role: FeatureRole,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupGrantView {
    pub group: String,
    pub role: FeatureRole,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingGrantView {
    pub invitee: String,
    pub role: FeatureRole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoleSubjectKind {
    Person,
    Group,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoleLogKind {
    Granted,
    RoleChanged,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleLogView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<PersonView>,
    pub subject_kind: RoleSubjectKind,
    pub subject: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_person: Option<PersonView>,
    pub kind: RoleLogKind,
    pub role: FeatureRole,
    pub at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeopleView {
    pub people: Vec<PersonView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelsView {
    pub people: Vec<PersonLevelView>,
    pub log: Vec<LevelLogView>,
    pub may_manage: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonLevelView {
    pub person: PersonView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<PlannerLevel>,
    pub configured: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelLogView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<PersonView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_person: Option<PersonView>,
    pub subject: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<PlannerLevel>,
    pub at: String,
}

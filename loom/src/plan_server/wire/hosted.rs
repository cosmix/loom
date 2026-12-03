//! Wire views shared by hosted planner features.

use serde::{Deserialize, Serialize};

use crate::plan_server::hosted::identity::Person;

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

use serde::{Deserialize, Serialize};

use crate::plan_server::hosted::access::FeatureRole;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum LiveMessage {
    Opened {
        path: String,
        channel: u16,
        incarnation: String,
        editable: bool,
    },
    EditRefused {
        channel: u16,
        reason: String,
    },
    RoleChanged {
        feature: String,
        role: FeatureRole,
    },
    Refused {
        path: String,
        reason: String,
    },
    Ack {
        channel: u16,
        state_vector: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum LiveCommand {
    Open { path: String },
    Close { channel: u16 },
}

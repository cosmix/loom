use serde::{Deserialize, Serialize};

use super::DisputeKind;
use crate::models::integrity::EventKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdjudicationSlot {
    General,
    AssertionEdit,
}

impl DisputeKind {
    pub fn adjudication_slot(&self) -> AdjudicationSlot {
        match self {
            Self::Integrity { evidence, .. }
                if !evidence.is_empty()
                    && evidence.iter().all(|e| e.kind == EventKind::AssertionEdit) =>
            {
                AdjudicationSlot::AssertionEdit
            }
            _ => AdjudicationSlot::General,
        }
    }
}

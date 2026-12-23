use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{NativeEvent, SETTLEMENT_TEXT_BYTES};

/// One subagent of an invocation, as its journal records it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeChild {
    /// The provider's id: a Codex thread id or an agy session id.
    pub id: String,
    pub title: Option<String>,
    /// The child that started it (`Child.parent`); `None`: the worker, or not reported.
    pub parent: Option<String>,
    /// Running now; `false` for every child once the invocation is Terminal.
    pub live: bool,
    /// The stream's last `Child` event of it had `live: false`: a child that runs
    /// again is not ended until it ends again.
    pub ended: bool,
    /// Time of the first `Child` event naming this id.
    pub first_seen: DateTime<Utc>,
}

impl NativeEvent {
    /// Whether the event settles the invocation; these may use the journal's reserve.
    pub fn is_settlement(&self) -> bool {
        matches!(
            self,
            Self::Terminal { .. }
                | Self::OwnershipReleased { .. }
                | Self::OwnershipUnverified { .. }
        )
    }

    /// Cuts the free text of a settlement event so its JSON-escaped form is at most
    /// `SETTLEMENT_TEXT_BYTES` (control characters escape to six bytes), keeping
    /// each settlement record near that size however the text is spelled. A settling
    /// invocation writes at most three such records (terminal, release, operator
    /// release), which `SETTLEMENT_RESERVE_BYTES` holds. Other events are unchanged.
    pub fn clamp_settlement_text(mut self) -> Self {
        let text = match &mut self {
            Self::Terminal { reason, .. } => reason,
            Self::OwnershipReleased { by } => by,
            Self::OwnershipUnverified { detail } => detail,
            _ => return self,
        };
        let mut escaped = 0;
        let cut = text.char_indices().find_map(|(index, ch)| {
            escaped += json_escaped_len(ch);
            (escaped > SETTLEMENT_TEXT_BYTES).then_some(index)
        });
        if let Some(cut) = cut {
            text.truncate(cut);
        }
        self
    }
}

/// Bytes `ch` takes inside a JSON string literal, as `serde_json` writes it.
fn json_escaped_len(ch: char) -> usize {
    serde_json::to_string(&ch).map_or(ch.len_utf8(), |json| json.len() - 2)
}

#[cfg(test)]
#[path = "model_event_tests.rs"]
mod tests;

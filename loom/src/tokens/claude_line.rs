//! Parser for token-usage lines of a Claude transcript.

use crate::tokens::model::TokenUsage;
use chrono::{DateTime, Utc};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ClaudeObservation {
    Usage {
        message_id: Option<String>,
        timestamp: DateTime<Utc>,
        model: Option<String>,
        effort: Option<String>,
        usage: TokenUsage,
    },
    Other,
    Unreadable,
}

/// Extract usage from assistant messages, retaining subsecond precision for revision ordering.
pub(super) fn parse_observation(line: &str) -> ClaudeObservation {
    let value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(_) if line.contains("\"usage\"") => return ClaudeObservation::Unreadable,
        Err(_) => return ClaudeObservation::Other,
    };
    if value.get("type").and_then(Value::as_str) != Some("assistant") {
        return ClaudeObservation::Other;
    }
    let message = &value["message"];
    let Some(fields) = message.get("usage").filter(|value| value.is_object()) else {
        return ClaudeObservation::Other;
    };
    let Some(usage) = parse_usage(fields) else {
        return ClaudeObservation::Unreadable;
    };
    let Some(timestamp) = value
        .get("timestamp")
        .and_then(Value::as_str)
        .and_then(crate::utils::parse_rfc3339_utc)
    else {
        return ClaudeObservation::Unreadable;
    };
    ClaudeObservation::Usage {
        message_id: message.get("id").and_then(Value::as_str).map(str::to_owned),
        timestamp,
        model: message
            .get("model")
            .and_then(Value::as_str)
            .map(str::to_owned),
        effort: ["perTurnEffort", "effort"]
            .iter()
            .find_map(|key| value.get(*key).and_then(Value::as_str))
            .map(str::to_owned),
        usage,
    }
}

fn parse_usage(fields: &Value) -> Option<TokenUsage> {
    if crate::provider_data::claude::invalid_usage(fields) {
        return None;
    }
    let (usage, _) = crate::provider_data::claude::parse(fields);
    Some(TokenUsage::from(&usage))
}

#[cfg(test)]
#[path = "claude_line_tests.rs"]
mod tests;

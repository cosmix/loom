use chrono::{DateTime, Utc};
use serde_json::Value;

use super::transcript::RequestNormalization;
use crate::provider_data::claude::{self, ClaudeUsage};

pub(super) fn parse(
    value: Option<&Value>,
    timestamp: DateTime<Utc>,
    ordinal: usize,
) -> (ClaudeUsage, RequestNormalization) {
    let Some(value) = value else {
        return (ClaudeUsage::default(), RequestNormalization::default());
    };
    let (usage, invalid_cache_relation) = claude::parse(value);
    (
        usage,
        normalization(value, usage, timestamp, ordinal, invalid_cache_relation),
    )
}

fn normalization(
    value: &Value,
    usage: ClaudeUsage,
    timestamp: DateTime<Utc>,
    ordinal: usize,
    invalid_cache_relation: bool,
) -> RequestNormalization {
    let thinking_value = value.pointer("/output_tokens_details/thinking_tokens");
    let raw_thinking = thinking_value.and_then(Value::as_u64);
    let invalid_thinking_output = thinking_value.is_some_and(|raw| raw.as_u64().is_none())
        || raw_thinking.is_some_and(|thinking| thinking > usage.output);
    let thinking_output_tokens = if invalid_thinking_output {
        None
    } else {
        raw_thinking
    };
    RequestNormalization {
        usage_observed: true,
        first_usage: Some(usage),
        first_thinking_output_tokens: thinking_output_tokens,
        usage_observations: 1,
        thinking_output_tokens,
        invalid_thinking_output,
        invalid_usage: claude::invalid_usage(value),
        invalid_cache_relation,
        line_ordinal: ordinal,
        first_usage_timestamp: Some(timestamp),
        first_usage_ordinal: ordinal,
        ..RequestNormalization::default()
    }
}

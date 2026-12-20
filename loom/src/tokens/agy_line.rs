//! One line of an agy invocation's journal (`events.jsonl`), as the token
//! tracker reads it.

use super::model::TokenUsage;
use crate::native_worker::model::{EventRecord, NativeEvent};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AgyLine {
    /// One answered prompt's own usage. `model` and `effort` are as written.
    Usage {
        timestamp: i64,
        model: String,
        effort: String,
        usage: TokenUsage,
    },
    /// Any other journal record, or a line torn off before its usage.
    Other,
    /// A usage line that cannot be read.
    Unreadable,
}

pub(crate) fn parse_line(line: &str) -> AgyLine {
    let record: EventRecord = match serde_json::from_str(line) {
        Ok(record) => record,
        Err(_) if line.contains("\"kind\":\"usage\"") => return AgyLine::Unreadable,
        Err(_) => return AgyLine::Other,
    };
    match record.event {
        NativeEvent::Usage {
            model,
            effort,
            input,
            cache_read,
            cache_write,
            output,
            ..
        } => AgyLine::Usage {
            timestamp: record.at.timestamp(),
            model,
            effort,
            // The thought count is part of `output`.
            usage: TokenUsage {
                input,
                cache_write,
                cache_read,
                output,
            },
        },
        _ => AgyLine::Other,
    }
}

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
#[path = "agy_line_tests.rs"]
mod tests;

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

pub(crate) static COUNTER_OVERFLOW_REPORTED: AtomicBool = AtomicBool::new(false);

pub(crate) fn saturated_counter(left: u64, right: u64) -> u64 {
    left.checked_add(right).unwrap_or_else(|| {
        if !COUNTER_OVERFLOW_REPORTED.swap(true, Ordering::Relaxed) {
            eprintln!(
                "loom usage: token totals saturated after u64 overflow; these totals are not exact"
            );
        }
        u64::MAX
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub(crate) struct ClaudeUsage {
    pub input: u64,
    pub cache_creation: u64,
    pub cache_read: u64,
    pub output: u64,
    pub ephemeral_5m: u64,
    pub ephemeral_1h: u64,
}

impl ClaudeUsage {
    /// Tokens the model had resident for this request.
    pub fn resident(&self) -> u64 {
        saturated_counter(
            saturated_counter(self.input, self.cache_creation),
            self.cache_read,
        )
    }
    /// Field-wise sum, for rolling totals.
    pub fn add(&mut self, other: &ClaudeUsage) {
        self.input = saturated_counter(self.input, other.input);
        self.cache_creation = saturated_counter(self.cache_creation, other.cache_creation);
        self.cache_read = saturated_counter(self.cache_read, other.cache_read);
        self.output = saturated_counter(self.output, other.output);
        self.ephemeral_5m = saturated_counter(self.ephemeral_5m, other.ephemeral_5m);
        self.ephemeral_1h = saturated_counter(self.ephemeral_1h, other.ephemeral_1h);
    }
}

pub(crate) fn parse(value: &Value) -> (ClaudeUsage, bool) {
    let creation = number(value, "cache_creation_input_tokens");
    let (ephemeral_5m, ephemeral_1h) = cache_split(value, creation);
    let (cache_creation, ephemeral_5m, ephemeral_1h, invalid_cache_relation) =
        reconcile_cache_creation(creation, ephemeral_5m, ephemeral_1h);
    let usage = ClaudeUsage {
        input: number(value, "input_tokens"),
        cache_creation,
        cache_read: number(value, "cache_read_input_tokens"),
        output: number(value, "output_tokens"),
        ephemeral_5m,
        ephemeral_1h,
    };
    (usage, invalid_cache_relation)
}

fn cache_split(value: &Value, creation: u64) -> (u64, u64) {
    match value.get("cache_creation") {
        Some(split) => (
            number(split, "ephemeral_5m_input_tokens"),
            number(split, "ephemeral_1h_input_tokens"),
        ),
        None => (creation, 0),
    }
}

fn reconcile_cache_creation(
    creation: u64,
    ephemeral_5m: u64,
    ephemeral_1h: u64,
) -> (u64, u64, u64, bool) {
    let Some(split_total) = ephemeral_5m.checked_add(ephemeral_1h) else {
        return (creation, creation, 0, true);
    };
    if creation == 0 && split_total != 0 {
        return (split_total, ephemeral_5m, ephemeral_1h, false);
    }
    if split_total != creation {
        return (creation, creation, 0, true);
    }
    (creation, ephemeral_5m, ephemeral_1h, false)
}

fn number(value: &Value, field: &str) -> u64 {
    value.get(field).and_then(Value::as_u64).unwrap_or(0)
}

pub(crate) fn invalid_usage(value: &Value) -> bool {
    let flat = [
        "input_tokens",
        "cache_creation_input_tokens",
        "cache_read_input_tokens",
        "output_tokens",
    ];
    flat.into_iter().any(|field| invalid_number(value, field))
        || value.get("cache_creation").is_some_and(|split| {
            ["ephemeral_5m_input_tokens", "ephemeral_1h_input_tokens"]
                .into_iter()
                .any(|field| invalid_number(split, field))
        })
}

fn invalid_number(value: &Value, field: &str) -> bool {
    value.get(field).is_some_and(|token| {
        token.as_u64().is_none()
            && (!token.is_null() || matches!(field, "input_tokens" | "output_tokens"))
    })
}

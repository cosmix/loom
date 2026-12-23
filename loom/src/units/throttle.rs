use crate::models::stage::Implementer;
use chrono::{DateTime, Utc};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrottleSource {
    CodexError,
    CodexTurnFailed,
    AgyPromptError,
    ClaudeApiError,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ThrottleSignal {
    pub provider: Implementer,
    pub at: DateTime<Utc>,
    pub source: ThrottleSource,
}
#[path = "throttle_claude.rs"]
mod claude;

pub use claude::{claude_rows, ClaudeRead, MAX_CLAUDE_READ_BYTES};

/// Bytes examined from each provider field; revisit if markers appear later.
const MAX_EXAMINED_BYTES: usize = 4096;
/// Codes that are never a throttle, whatever their text says.
const NO_THROTTLE_CODES: &[&str] = &["authentication_failed"];

/// A marker with lowercase needles and separators written as spaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    /// An exact code, and a text holding the number on its own or the needle.
    Coded {
        code: &'static str,
        number: &'static str,
        needle: &'static str,
    },
    /// A needle in either field.
    Text(&'static str),
    /// Digits without adjacent ASCII letters or digits.
    Number(&'static str),
}
/// Observed: Claude `server_error` with `API Error: 529 Overloaded` (six rows in 30 days).
const CLAUDE_OVERLOADED: Marker = Marker::Coded {
    code: "server_error",
    number: "529",
    needle: "overloaded",
};
/// Constructed from provider documentation: rate limit.
const RATE_LIMIT: Marker = Marker::Text("rate limit");
/// Constructed from provider documentation: HTTP 429.
const HTTP_429: Marker = Marker::Number("429");
/// Constructed from provider documentation: HTTP 429 reason phrase.
const TOO_MANY_REQUESTS: Marker = Marker::Text("too many requests");
/// Constructed from provider documentation: usage limit reached.
const USAGE_LIMIT: Marker = Marker::Text("usage limit");
/// Constructed from provider documentation: quota refusal.
const QUOTA_EXCEEDED: Marker = Marker::Text("quota exceeded");
/// Constructed from provider documentation: overload without a code.
const OVERLOADED: Marker = Marker::Text("overloaded");
/// Constructed from provider documentation: gRPC quota refusal.
const RESOURCE_EXHAUSTED: Marker = Marker::Text("resource exhausted");
/// Constructed from Codex CLI's overloaded model message.
const AT_CAPACITY: Marker = Marker::Text("at capacity");
/// Constructed from Codex CLI's overload message.
const HIGH_DEMAND: Marker = Marker::Text("experiencing high demand");
/// Constructed from provider documentation: Google's spent quota sentence.
const EXHAUSTED_SENTENCE: Marker = Marker::Text("resource has been exhausted");

const MARKERS: &[Marker] = &[
    CLAUDE_OVERLOADED,
    RATE_LIMIT,
    HTTP_429,
    TOO_MANY_REQUESTS,
    USAGE_LIMIT,
    QUOTA_EXCEEDED,
    OVERLOADED,
    RESOURCE_EXHAUSTED,
    AT_CAPACITY,
    HIGH_DEMAND,
    EXHAUSTED_SENTENCE,
];

fn examined(value: &str) -> &str {
    &value[..value.floor_char_boundary(MAX_EXAMINED_BYTES)]
}

fn normalized(value: &str) -> String {
    examined(value).to_lowercase().replace(['_', '-'], " ")
}

fn contains_number(value: &str, digits: &str) -> bool {
    value.match_indices(digits).any(|(index, _)| {
        let before = value[..index].chars().next_back();
        let after = value[index + digits.len()..].chars().next();
        !before.is_some_and(|c| c.is_ascii_alphanumeric())
            && !after.is_some_and(|c| c.is_ascii_alphanumeric())
    })
}

impl Marker {
    fn matches(self, code: Option<&str>, code_text: &str, text: &str) -> bool {
        match self {
            Self::Coded {
                code: expected,
                number,
                needle,
            } => code == Some(expected) && (contains_number(text, number) || text.contains(needle)),
            Self::Text(needle) => text.contains(needle) || code_text.contains(needle),
            Self::Number(digits) => {
                contains_number(text, digits) || contains_number(code_text, digits)
            }
        }
    }
}

/// Whether a provider's error code or text names a throttle, by the marker
/// table of this module. `code` is the provider's own error code as text:
/// Claude's row `error` field, an agy JSON-RPC error code, `None` for Codex.
/// `authentication_failed` and network errors are no throttle.
pub fn classify_text(code: Option<&str>, text: &str) -> bool {
    let code = code.map(|value| examined(value).to_lowercase());
    if code
        .as_deref()
        .is_some_and(|value| NO_THROTTLE_CODES.contains(&value))
    {
        return false;
    }
    let code_text = normalized(code.as_deref().unwrap_or(""));
    let text = normalized(text);
    MARKERS
        .iter()
        .any(|marker| marker.matches(code.as_deref(), &code_text, &text))
}

#[cfg(test)]
#[path = "throttle_tests.rs"]
mod tests;

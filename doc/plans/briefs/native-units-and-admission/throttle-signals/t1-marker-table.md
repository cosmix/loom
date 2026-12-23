Read `doc/plans/briefs/native-units-and-admission/common.md` and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/throttle-signals/skeleton-surface.md`.

# throttle-signals / t1-marker-table

Lane: codex terra, effort high; common.md rule 13 binds you. About 15 minutes. Starts first and alone; t2, t3 and t4 start when it returns, because their tests call your function.

## Goal

Item TH4: the one marker table of the plan and `classify_text`, the function every reader of this stage calls (Codex reducer, agy reducer, Claude transcript reader). It is applied only to provider error fields (a Codex `error` notification's message, a failed turn's error message, an agy prompt error's code and message, a Claude `isApiErrorMessage` row's `error` code and text), never to a worker's ordinary output. A text that matches no row is no throttle (TH5): it cuts nothing. This stage only classifies; what a signal does is stage `admission`'s.

## Files you own

- `loom/src/units/throttle.rs` (created by the skeleton; you replace the `classify_text` stub and add the table)
- `loom/src/units/throttle_tests.rs` (created empty by the stage's main agent and declared at the end of `throttle.rs` as `#[cfg(test)] #[path = "throttle_tests.rs"] mod tests;`)

Read only, never edited: `loom/src/units/throttle_claude.rs` (t4), `loom/src/units/throttle_contract_tests.rs` (contract file), every other file under `loom/src/units/`.

## Read first (at the stage base; the tree was read at 3d7d3271f)

- `loom/src/units/throttle.rs` as the skeleton left it: `ThrottleSource`, `ThrottleSignal`, the `claude` child module line and its `pub use`, the stub `pub fn classify_text(code: Option<&str>, text: &str) -> bool` (find it with `rg -F 'todo!("replaced by stage throttle-signals")' loom/src/units/throttle.rs`).
- `doc/evidence/execution-rebuild/measure-throttling.md`, section 2: the measured Claude rows. A 529 row has `error: server_error` and text starting `API Error: 529 Overloaded`; login expiry has `error: authentication_failed`; network rows read `Can't reach the API server` or `Connection lost mid-response`. No 429, no usage-limit row, no Codex or agy throttle was ever observed.
- `loom/src/native_worker/machine/mod.rs`, `bounded_method`: the `floor_char_boundary` pattern for a byte cap on a `str`.

## The change

Replace the stub body and add, above it, in `throttle.rs`:

```rust
/// Bytes of a code or a text that classification reads; a provider names the
/// throttle at the start of its message. Revisit if a provider is seen to
/// name it later in a longer message.
const MAX_EXAMINED_BYTES: usize = 4096;

/// Codes that are never a throttle, whatever their text says.
const NO_THROTTLE_CODES: &[&str] = &["authentication_failed"];

/// One row of the marker table. Needles are lower case, with `_` and `-`
/// written as spaces, as `normalized` writes the text they are found in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    /// This exact code (lower case), with a text holding one of the needles.
    Coded { code: &'static str, needles: &'static [&'static str] },
    /// A needle found in the code or in the text.
    Text(&'static str),
    /// A number found in the code or in the text, standing alone: neither
    /// neighbouring character is an ASCII letter or digit.
    Number(&'static str),
}
```

Then one `const` per row, each with its own doc comment, and the table. The 529 row is the only one observed; every other row is constructed from the provider's documentation and its doc comment says so:

```rust
/// Observed: Claude's overload row, code `server_error` with text
/// `API Error: 529 Overloaded` (six rows in 30 days, measure-throttling.md).
const CLAUDE_OVERLOADED: Marker = Marker::Coded { code: "server_error", needles: &["529", "overloaded"] };
/// Constructed from provider documentation: a rate limit (`rate limit`, `rate_limit`).
const RATE_LIMIT: Marker = Marker::Text("rate limit");
/// Constructed from provider documentation: HTTP status 429 in a message or as an error code.
const HTTP_429: Marker = Marker::Number("429");
/// Constructed from provider documentation: the HTTP 429 reason phrase.
const TOO_MANY_REQUESTS: Marker = Marker::Text("too many requests");
/// Constructed from provider documentation: a plan's usage limit reached.
const USAGE_LIMIT: Marker = Marker::Text("usage limit");
/// Constructed from provider documentation: a quota refusal (`quota exceeded`).
const QUOTA_EXCEEDED: Marker = Marker::Text("quota exceeded");
/// Constructed from provider documentation: an overload named without a code.
const OVERLOADED: Marker = Marker::Text("overloaded");
/// Constructed from provider documentation: the gRPC status a quota refusal carries (`RESOURCE_EXHAUSTED`).
const RESOURCE_EXHAUSTED: Marker = Marker::Text("resource exhausted");
/// Constructed from the message text Codex CLI carries for an overloaded model (`Selected model is at capacity`).
const AT_CAPACITY: Marker = Marker::Text("at capacity");
/// Constructed from the message text Codex CLI carries for an overload (`We're currently experiencing high demand`).
const HIGH_DEMAND: Marker = Marker::Text("experiencing high demand");
/// Constructed from provider documentation: the Google API sentence for a spent quota (`Resource has been exhausted`).
const EXHAUSTED_SENTENCE: Marker = Marker::Text("resource has been exhausted");

const MARKERS: &[Marker] = &[
    CLAUDE_OVERLOADED, RATE_LIMIT, HTTP_429, TOO_MANY_REQUESTS, USAGE_LIMIT, QUOTA_EXCEEDED, OVERLOADED, RESOURCE_EXHAUSTED,
    AT_CAPACITY, HIGH_DEMAND, EXHAUSTED_SENTENCE,
];
```

Private helpers and the body:

- `fn examined(value: &str) -> &str`: `&value[..value.floor_char_boundary(MAX_EXAMINED_BYTES)]`.
- `fn normalized(value: &str) -> String`: `examined(value).to_lowercase()` with every `_` and `-` replaced by a space.
- `impl Marker { fn matches(self, code: Option<&str>, code_text: &str, text: &str) -> bool }`: `Coded` is true when `code == Some(self.code)` (the lower-cased raw code) and `text` contains a needle; `Text(needle)` is true when `text` or `code_text` contains it; `Number(digits)` is true when `text` or `code_text` holds an occurrence of the digits whose neighbouring characters, where there are any, are not ASCII letters or digits.
- `classify_text`: lower-case the code with `examined(code).to_lowercase()`; return `false` when it is in `NO_THROTTLE_CODES`; then `MARKERS.iter().any(..)` over `(code.as_deref(), &normalized(code or ""), &normalized(text))`. Keep the doc comment the skeleton wrote and add one sentence: "`authentication_failed` and network errors are no throttle."

`classify_text` stays `pub` with the skeleton's exact signature. `Marker`, `MARKERS` and the row constants stay private to the module (the test module is a child and sees them). No other item changes. `throttle.rs` must stay well under 400 lines (it will be about 110).

## Tests (`throttle_tests.rs`, `use super::*;`)

One test per row and the exclusions. Each asserts `classify_text` results:

- `the_observed_529_row_matches`: `(Some("server_error"), "API Error: 529 Overloaded. Please try again.")` true; `(Some("SERVER_ERROR"), "API Error: 529")` true. Rejects a case-sensitive code compare.
- `server_error_without_an_overload_is_no_throttle`: `(Some("server_error"), "Internal server error")` false. Rejects matching the code alone.
- `a_rate_limit_matches`: `(None, "Rate limit reached for requests")` and `(Some("rate_limit_error"), "boom")` true.
- `http_429_matches`: `(None, "exceeded retry limit, last status: 429")` and `(None, "status (429)")` true.
- `a_429_inside_a_number_or_id_is_no_throttle`: `(None, "prompt is too long: 204291 tokens > 200000 maximum")` and `(None, "request id req_011CW429abc")` false. Rejects a substring test for the number.
- `too_many_requests_matches`: `(None, "429 Too Many Requests")` and `(None, "TOO-MANY-REQUESTS")` true.
- `a_usage_limit_matches`: `(None, "You've hit your usage limit.")` true.
- `quota_exceeded_matches`: `(None, "Quota exceeded for model")` and `(None, "quota-exceeded")` true.
- `overloaded_without_a_code_matches`: `(None, "The model is overloaded")` true.
- `resource_exhausted_matches`: `(None, "RESOURCE_EXHAUSTED")` and `(Some("RESOURCE_EXHAUSTED"), "boom")` true. Rejects a table without the separator rule.
- `a_model_at_capacity_matches`: `(None, "Selected model is at capacity. Please try a different model.")` true.
- `high_demand_matches`: `(None, "We're currently experiencing high demand, which may cause temporary errors.")` true.
- `an_exhausted_resource_sentence_matches`: `(None, "Resource has been exhausted (e.g. check quota).")` true.
- `a_code_alone_can_match`: `(Some("429"), "boom")` true; `(Some("-32000"), "boom")` false.
- `authentication_failed_is_never_a_throttle`: `(Some("authentication_failed"), "Login reached its time limit · Please run /login")` false; `(Some("authentication_failed"), "rate limit")` false. Rejects an exclusion checked after the markers.
- `network_errors_are_no_throttle`: `(None, "API Error: Connection error. Can't reach the API server")`, `(None, "Connection lost mid-response")`, `(None, "stream disconnected before completion")` all false.
- `text_past_the_examined_prefix_is_not_read`: `"x".repeat(MAX_EXAMINED_BYTES)` followed by `"rate limit"` is false; `format!("a{}rate limit", "é".repeat(2048))` (byte 4096 falls inside a two-byte character) is false and does not panic. Rejects an unbounded scan and a cut inside a character.
- `the_table_has_one_test_per_row`: `MARKERS.len() == 11`, so a new row fails here until its test is added.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::throttle::tests
rustfmt --edition 2021 --check loom/src/units/throttle.rs loom/src/units/throttle_tests.rs
wc -l loom/src/units/throttle.rs
```

Run them in the foreground. `units::throttle::claude` tests belong to t4 and may still panic with "replaced by stage throttle-signals"; that is not yours.

## Traps

- No module under `loom/src/units/` may import `crate::commands` (`loom/tests/layering_contracts.rs`). You need no import beyond the skeleton's.
- Doc comments on array elements do not compile into docs and warn `unused_doc_comments`: keep one named `const` per row, as above.
- A needle is written in normalized form (`resource exhausted`, never `resource_exhausted`); the normalization makes both spellings of the text match.
- Do not add rows: the table is item TH4, settled.
- Write no comment or doc that says a signal halves, caps or lowers anything: this module classifies text only.

## Report

Files changed with line counts; each command and its result; lines added and deleted outside tests; any sentence of the doctrine or the knowledge base your change makes false (expected: none).

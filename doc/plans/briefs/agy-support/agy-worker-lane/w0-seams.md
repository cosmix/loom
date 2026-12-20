# W0 seams: provider type, manifest field, usage event, lane enum

Tier: haiku, effort high. You run ALONE, before every other worker of this stage. The
other five workers start only after you return, and from then on they own some of the
files you touch here; finish every item, because a half-finished type breaks their build.

## Working rules

- Read doc/plans/briefs/agy-support/common.md first; it is not repeated here.
- Edit only the files under "Files you own". Never run git, never spawn subagents, never edit
  doc/loom/knowledge, never use auto-memory. Record a mistake, a surprise or a decision the
  brief left to you at once: `loom memory note "<text>"` or `loom memory decision "<text>"`.
- Format only the files you touched: `rustfmt --edition 2021 <file>...` (never a project-wide
  format command; doc/loom/knowledge/mistakes/codex-worker-briefing.md, "Briefs Named
  Project-Wide Commands the Subagent Guard Blocks, and the Wrong Edition (2026-12-02)").
- Keep every non-test file under 400 lines and every function under 50 lines;
  loom/maintainability-baseline.txt may never gain a row or a larger number.
- Run only the test commands this brief names, never the whole suite. Where the tree
  contradicts this brief, the tree wins: say so in your report.
- Contract files are frozen: never edit a file whose name ends in `contract_tests.rs` or
  `_contracts.rs` unless this brief lists it as yours. Make them pass.

## Goal

Land every type and signature change of this stage that crosses worker territories, with
all its call sites, so the parallel wave compiles from its first minute
(doc/loom/knowledge/mistakes/plan-authoring.md, "A parallel wave changed signatures whose
callers other workers owned"). Behaviour beyond what this brief states belongs to the wave.

## Files you own

- loom/src/native_worker/model.rs, loom/src/native_worker/model_tests.rs
- loom/src/native_worker/testkit/mod.rs, loom/src/native_worker/testkit/seed.rs
- loom/src/models/stage/implementers.rs
- loom/src/plan/schema/validation/preflight_stage.rs
- loom/src/relay/payload.rs, loom/src/relay/payload_tests.rs
- loom/src/native_worker/admission.rs and loom/src/native_worker/admission_chain.rs (only
  the lines named below)
- loom/src/orchestrator/core/inbox_drain/worker_control.rs,
  loom/src/orchestrator/core/inbox_drain/worker_control_tests.rs (only the lines named below)
- loom/src/commands/subagents/native_start.rs and loom/src/commands/subagents/native_control.rs
  (only the payload and request lines named below), loom/src/commands/subagents/native_cli_tests.rs
- loom/src/orchestrator/core/inbox_drain/tests_matrix.rs (the raw JSON of one cancel only)
- every file in the literal list of task 6, for the added field only

## Pinned interfaces (binding; other workers and the frozen contracts use these names)

```rust
// loom/src/native_worker/model.rs
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider { #[default] Codex, Agy }
impl Provider {
    pub fn as_str(self) -> &'static str;              // "codex" | "agy"
    /// "codex:<unit>" -> Some((Codex, "<unit>")), "agy:<unit>" -> Some((Agy, "<unit>")),
    /// anything else (other prefix, no colon, empty unit) -> None. No unit-id validation.
    pub fn parse_selector(value: &str) -> Option<(Provider, &str)>;
    /// "<provider>:<unit>"
    pub fn selector(self, unit: &str) -> String;
}
impl std::fmt::Display for Provider { /* writes as_str() */ }
impl std::str::FromStr for Provider { type Err = String; /* "codex" | "agy", else
    Err(format!("unknown provider '{value}'")) */ }

impl Provider {
    /// serde skip predicate: a Codex record keeps the bytes it has today.
    pub fn is_codex(&self) -> bool;
}
/// "<selector provider>:<unit> does not match the unit's provider; use --worker <actual>:<unit>"
/// The one text every refusal of a wrong-prefix --worker selector prints (admission of a
/// message or cancel, and the CLI views of W4).
pub fn provider_mismatch(selector: Provider, actual: Provider, unit: &str) -> String;

pub struct NativeManifest { /* existing fields */
    #[serde(default, skip_serializing_if = "Provider::is_codex")] pub provider: Provider }
pub struct Predecessor { /* existing fields */
    #[serde(default, skip_serializing_if = "Provider::is_codex")] pub provider: Provider }

pub enum NativeEvent { /* existing variants */
    Usage { turn_id: String, model: String, effort: String, input: u64, cache_read: u64,
            cache_write: u64, output: u64, thought: u64 },
}

// loom/src/native_worker/admission.rs
pub struct StartRequest { /* existing fields */ pub provider: Provider }
/// The provider the --worker selector named; admission (W3) checks it against the
/// unit's manifest at the point where it writes the message or cancel file.
pub struct MessageRequest { /* existing fields */ pub provider: Provider }
pub struct CancelRequestIn { /* existing fields */ pub provider: Provider }

// loom/src/relay/payload.rs: WorkerControlPayload::{Start, Message, Cancel} each gain
// (required, no serde default, so a payload without it fails to decode):
//     provider: Provider,

// loom/src/models/stage/implementers.rs
pub enum Implementer { Claude, Codex, Agy }       // YAML "agy", Display "agy"
impl Implementers { pub fn includes_agy(&self) -> bool; }

// loom/src/native_worker/testkit/mod.rs
pub(crate) fn agy_invocation() -> Invocation;     // provider Agy, model "gemini-helium",
                                                  // effort "high", otherwise as invocation()
pub(crate) fn agy_invocation_with(model: &str, effort: &str) -> Invocation;
                                                  // the same with another pair; W2 and W3 prove a
                                                  // non-default pair (gemini-4-carbon, low) with it
```

## Tasks

1. model.rs:15-30. Add Provider above NativeManifest with the impls above (`is_codex` is
   `matches!(self, Provider::Codex)`; `provider_mismatch` formats the text pinned above); add
   the field `provider` LAST in NativeManifest with `#[serde(default, skip_serializing_if =
   "Provider::is_codex")]`. NativeManifest keeps `deny_unknown_fields`; a manifest written
   before this stage has no provider key and must read as Codex, and a Codex manifest is
   written WITHOUT the key, so a Codex record's bytes stay what they are today (the stage
   invariant; store.rs:347 writes manifest.json and store.rs:277 each event line, both through
   serde).
2. model.rs:250-253: add `#[serde(default, skip_serializing_if = "Provider::is_codex")] pub
   provider: Provider` last in `Predecessor`
   (the provider of the unit a queued start waits for; a Queued event written before this
   stage reads as Codex). admission_chain.rs:87 sets it from the predecessor's manifest
   (`manifest.provider`, already in scope there as `state.manifest`); every other literal
   takes `Provider::Codex`: loom/tests/queued_native_wait_contracts.rs:39,
   loom/src/commands/subagents/wait/native_tests.rs:48,
   loom/src/commands/subagents/native_cli_tests.rs:131,
   loom/src/native_worker/{runner_repair_tests.rs:129, runner_tests.rs:340,
   runner_chain_tests.rs:36, :146 and :288, chain_contract_tests.rs:131, index_tests.rs:375,
   supervisor/claim_tests.rs:29, store_tests.rs:386}.
2b. model.rs:104-153. Add the `Usage` variant after `TurnCompleted`. The enum's serde
   attributes give it the wire kind "usage". It is not a settlement event: leave
   `is_settlement` (model.rs:157) alone.
3. Tests in loom/src/native_worker/model_tests.rs (names are binding):
   - `manifest_without_provider_reads_codex`: a manifest JSON without `provider` reads as Codex.
   - `manifest_with_agy_provider_round_trips`: `"provider":"agy"` reads as Agy and writes back
     the same key; `unknown_provider_is_refused`: `"provider":"gemini"` fails to read.
   - `codex_manifest_serializes_without_provider_key`: the manifest JSON fixture already at
     model_tests.rs:93 (no provider key) goes through `from_value` and `to_value` and comes back
     equal to the fixture, and `to_string` of the manifest contains no `provider`. It fails for
     a field that is always written.
   - `agy_manifest_serializes_provider_key`: the same manifest with `provider: Agy` serializes
     with `"provider":"agy"`.
   - `codex_queued_event_line_is_unchanged`: `serde_json::to_string` of `NativeEvent::Queued {
     after: [Predecessor { unit_id: "a", invocation_id: "inv-" + 32 zeros, provider: Codex }] }`
     equals exactly `{"kind":"queued","after":[{"unit_id":"a","invocation_id":"inv-000...0"}]}`
     (the pre-stage bytes); with `provider: Agy` the predecessor object ends
     `,"provider":"agy"}`.
   - `usage_event_round_trips`: Usage round-trips with `"kind":"usage"`.
   - `parse_selector_table`: "agy:u1", "codex:u1", "claude:u1", "agy:", "u1".
   - `provider_mismatch_names_the_right_selector`: `provider_mismatch(Codex, Agy, "u1")` is
     "codex:u1 does not match the unit's provider; use --worker agy:u1".
   In loom/src/native_worker/store_tests.rs (it is on your list for the literal):
   `codex_record_files_carry_no_provider_key` creates a Codex invocation with
   `store::create_invocation` (one chained, so a Queued line exists) and asserts that the raw
   manifest.json and events.jsonl texts do not contain "provider";
   `agy_record_files_carry_the_provider_key` does the same with `testkit::agy_invocation()`
   and finds the key in both files and reads the record back as Agy.
4. admission.rs:42-49: add `pub provider: Provider` to StartRequest, and to MessageRequest
   (:55-61) and CancelRequestIn (:65-69); doc line on both: "the provider the --worker selector
   named; checked against the unit's manifest where the file is written". admission.rs:101: the
   manifest literal takes `provider: payload.provider` (use the name the function gives the
   request). Nothing else in admission.rs: the provider check of accept_message and
   accept_cancel, and the lane, model and idempotency rules, are W3's.
5. payload.rs:240-263: add `provider: Provider` to `Start`, `Message` and `Cancel` (import
   `crate::native_worker::model::Provider`); doc comment at payload.rs:236 becomes "Lead-issued
   commands for native workers.". worker_control.rs:42-60 and :116-156: destructure `provider`
   in all three arms and pass it into the StartRequest, MessageRequest and CancelRequestIn
   literals. native_start.rs:89: set
   `provider: args.provider.parse().map_err(anyhow::Error::msg)?` (or the error idiom the
   function already uses); leave the clap `value_parser` alone (W4 widens it). native_start.rs:218
   (Message payload), native_control.rs:125 (Cancel payload) and :149 (CancelRequestIn) take
   `provider: Provider::Codex`: `parse_worker` accepts only `codex:` until W4 widens it to
   return the parsed provider, and W4 replaces these three literals.
   payload_tests.rs: `message_and_cancel_require_a_provider` (a Message JSON and a Cancel JSON
   without `provider` fail to decode, like Start) and `provider_round_trips_on_every_op` (all
   three ops with provider Agy encode with `"provider":"agy"` and decode equal).
6. Add the field to every literal; Codex fixtures take `provider: Provider::Codex`:
   loom/tests/queued_native_wait_contracts.rs:25, loom/tests/test_support/native_thread.rs:9,
   loom/tests/subagent_owned_wait/native_progress.rs:15,
   loom/src/status/data/codex_jobs_tests.rs:13,
   loom/src/host_verify/submit_native_hold_tests.rs:7,
   loom/src/orchestrator/core/inbox_drain/test_support.rs:301,
   loom/src/commands/stage/human_review_tests.rs:490,
   loom/src/commands/stage/native_gate_contract_tests.rs:22,
   loom/src/native_worker/{gate_tests.rs:11, runner_recover_contract_tests.rs:19,
   testkit/seed.rs:9, testkit/mod.rs:40, index_tests.rs:11, handoff_contract_tests.rs:46,
   ingress_contract_tests.rs:268, supervisor/control_tests.rs:13, runner_recover_tests.rs:16,
   supervisor/claim_tests.rs:15, supervisor/lifecycle_tests.rs:98, store_tests.rs:10,
   chain_contract_tests.rs:83, runner_chain_tests.rs:19, runner_repair_tests.rs:96,
   store_contract_tests.rs:16, core_contract_tests.rs:27, runner_tests.rs:69 and :326},
   loom/src/commands/subagents/{wait/native_tests.rs:65, wait/native_contract_tests.rs:21,
   render_native_tests.rs:9, native_cli_tests.rs:138}.
   StartRequest literals: loom/src/native_worker/ingress_contract_tests.rs:67,
   admission_tests.rs:49 and :376, chain_contract_tests.rs:288 (provider Codex).
   WorkerControlPayload::Start literals: payload_tests.rs:275,
   worker_control_tests.rs:23, :125 and :177 (provider Codex); the Message and Cancel literals
   at worker_control_tests.rs:34, :42 and :273 and the MessageRequest and CancelRequestIn
   literals at admission_tests.rs:271, :312 and :554 (provider Codex). The raw JSON of
   decodes_worker_start, decodes_worker_message and decodes_worker_cancel in
   worker_control_tests.rs, the cancel JSON at inbox_drain/test_support.rs:294 and the one at
   inbox_drain/tests_matrix.rs:69 gain `"provider": "codex"` (the field is required, so the
   decode fails without it). The `after` helper of
   native_worker/chain_contract_tests.rs (the line `after: vec![after.to_string()]`, near
   :294) prefixes the selector: `after: vec![format!("codex:{after}")]`; no assertion in
   that file changes, and the stage's INTEGRITY line names this edit, because admission now
   refuses a bare unit id in `after`. Some of these files are
   existing contract files: this one-field edit is the only change allowed in them, and the
   stage's INTEGRITY line names it. Run `rg -n "NativeManifest \{|StartRequest \{|MessageRequest \{|CancelRequestIn \{|WorkerControlPayload::(Start|Message|Cancel) \{" loom/src loom/tests`
   afterwards: every native-worker hit must compile (the plan_session StartRequest is a
   different type; leave it).
7. testkit/mod.rs:34-60: factor the body into a private helper taking provider, model and
   effort; `invocation()` keeps its exact Codex values, `agy_invocation()` uses Agy,
   "gemini-helium", "high", and `agy_invocation_with(model, effort)` uses the pair it is given. Module doc at :1-2 says "a scripted peer" without naming Codex.
   The testkit is compiled as a private #[path] copy by several test modules, and clippy
   -D warnings is the first gate criterion: every new pub(crate) item in testkit/mod.rs
   (including the private helper and any new field of a testkit struct) carries
   #[allow(dead_code)]. Do not edit the frozen files that include the testkit.
8. implementers.rs:12-31: add `Agy` with a doc line "Native agy workers launched with
   `loom subagents start --provider agy`."; Display arm "agy"; add `includes_agy` beside
   `includes_codex` (:78) with a matching doc; the type doc at :5-9 lists claude, codex,
   agy. Add tests beside the existing ones in that file's test module: YAML `["agy",
   "claude"]` parses and `includes_agy()` is true, `includes_codex()` false.
9. preflight_stage.rs:155-181: the knowledge/verification warning fires for codex and for
   agy, one warning per listed lane, naming the lane ("listing agy in implementers on a
   knowledge stage is likely unintended. Agy handles routine implementation work, ...").
   Keep the Codex text byte-identical; add a test for agy next to the existing Codex test
   (find it with `rg -n "likely unintended" loom/src/plan`).

## Traps

- doc/loom/knowledge/mistakes/schema-reuse-and-silent-skips.md, "`deny_unknown_fields` on a
  Type With TWO Deserialization Sources Broke the Second One": the manifest is written by
  admission and read by the supervisor, the runner, the index and the CLI. The serde
  default keeps every reader working.
- doc/loom/knowledge/mistakes/codex-worker-briefing.md, "A New Journal Event the Real
  Supervisor Refused": a new NativeEvent variant must be accepted by
  `store::parse_events` (an unknown kind reads as Corrupt). Adding it to the enum is enough;
  confirm with the store tests below.

## Checks

```bash
cargo build --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib native_worker::model
cargo test --manifest-path loom/Cargo.toml --lib native_worker::store
cargo test --manifest-path loom/Cargo.toml --lib models::stage
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::validation
cargo test --manifest-path loom/Cargo.toml --lib relay::payload
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::inbox_drain
cargo test --manifest-path loom/Cargo.toml --no-run --test queued_native_wait_contracts --test subagent_owned_wait --test token_flow_contracts
```

The frozen contract tests of this stage may still fail at run time; they must compile
except loom/tests/agy_acp_contracts.rs, which waits for W1. The contract session's scaffold
adds the `#[cfg(test)] mod` line of each frozen Rust contract file to its parent file; keep
those lines. If the lib test target does not compile because a frozen contract names a symbol
that W1 to W5 create, report the compiler error and stop: do not stub the symbol.

## Report

The files you changed, the commands you ran with their results, and any literal site the
list missed.

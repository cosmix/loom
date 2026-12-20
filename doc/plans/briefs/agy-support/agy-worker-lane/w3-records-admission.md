# W3 records and admission: provider rules, shared texts, thread feed

Tier: sonnet, effort medium. Starts after W0 returned, in parallel with W1, W2, W4, W5.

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

The daemon admits agy starts under the same shared rules as Codex starts, refuses what
the provider rules forbid, names predecessors by their provider, and every shared text
that says "native Codex workers" says "native workers". Codex texts that name a Codex unit
stay byte-identical (frozen tests pin them: loom/src/native_worker/chain_contract_tests.rs,
loom/tests/queued_native_wait_contracts.rs).

## Files you own

- loom/src/native_worker/admission.rs, admission_tests.rs, admission_chain.rs,
  admission_brief.rs (only if the split needs it), admission_control.rs (new)
- loom/src/native_worker/runner_chain.rs, runner_chain_tests.rs
- loom/src/native_worker/index.rs, index_tests.rs, index_tests_damage.rs,
  loom/src/native_worker/index_jobs.rs, index_tests_jobs.rs
- loom/src/native_worker/gate_tests.rs
- loom/src/relay/payload.rs, loom/src/relay/payload_tests.rs
- loom/src/orchestrator/core/inbox_drain/worker_control.rs, worker_control_tests.rs
- text-only test edits (task 6): loom/src/orchestrator/skip.rs,
  loom/src/orchestrator/core/inbox_drain/commit.rs, loom/src/commands/stage/commit.rs,
  loom/src/commands/stage/skip_retry.rs,
  loom/src/commands/stage/state/loop_recovery/mod.rs,
  loom/src/commands/stage/complete_pipeline.rs,
  loom/src/host_verify/submit_native_hold_tests.rs, loom/src/commands/verify_timing_tests.rs
- text edits outside the native-worker tree (task 6b): loom/src/relay/matrix.rs,
  loom/src/relay/kind.rs, loom/src/verify/completion/knowledge_scope.rs

Read only: model.rs (W0 added Provider, Predecessor.provider, StartRequest.provider),
the frozen loom/src/native_worker/provider_contract_tests.rs.

## Pinned interfaces

From W0: `Provider { Codex, Agy }` with `as_str`, `parse_selector(&str) -> Option<(Provider,
&str)>`, `selector(unit) -> String`; `NativeManifest::provider`; `Predecessor::provider`;
`StartRequest::provider`; `Implementers::includes_agy()`.
From stage agy-boundary: `crate::agy::{AGY_MODELS, resolve_agy_model, agy_efforts}`.

You give (W4 builds the CLI against this):
- `StartRequest::after` and `WorkerControlPayload::Start::after` hold full selectors
  (`"codex:a"`, `"agy:b"`), no longer bare unit ids. The CLI forwards each `--after` value
  verbatim after its own checks.
- `pub fn unit_list<'a>(after: impl IntoIterator<Item = &'a str>) -> String` (re-exported
  from admission, admission_chain.rs:107) joins selectors with ", " unchanged in shape.
- `NativeJob { .., pub provider: Provider }` (index_jobs.rs:10-23), set from the manifest.
  Other modules reach it as `crate::native_worker::index::{jobs_in, NativeJob}` (index.rs
  re-exports the private `jobs` module); write that path, never `index_jobs::`.
- `index::stage_threads` and `threads_in` (index.rs:251-276) return Codex units only.
- `accept_message` and `accept_cancel` refuse a request whose `provider` (W0 added the field to
  `MessageRequest` and `CancelRequestIn`; W4 fills it from the `--worker` selector, the relay
  carries it in the Message and Cancel payloads) differs from the running unit's
  `manifest.provider`, with `model::provider_mismatch(request.provider, manifest.provider,
  unit)`, before any file is written. Admission is the only owner of this check: a session CLI
  has no stage records to read.

## Tasks

1. Split first: move `accept_message`, `accept_cancel`, `running_invocation`,
   `newest_running` and their request types (admission.rs:232-346) into admission_control.rs,
   declared from admission.rs the way `chain` and `brief` are (admission.rs:28-33, a
   `#[path]` child module) and re-exported with `pub use` so every importer
   (worker_control.rs:9-10) keeps its path.
1b. In admission_control.rs, `running_invocation` and `newest_running` take the request's
   `provider` and return `Err(provider_mismatch(..))` when the loaded running state's
   `manifest.provider` differs. The check sits right after the state is found running and
   before `accept_message`'s Queued refusal and before `store::write_message` and
   `store::write_cancel`, so the mutation point is the only place a record changes and every
   caller (relay Message, relay Cancel, operator cancel with `invocation_id: None`) passes
   through it. A wrong prefix on a unit with no running invocation keeps today's "not the running
   invocation" and "has no running native worker" texts.
2. check_request (admission.rs:123-141) by provider: Codex unchanged byte for byte; Agy:
   the model must be one of `AGY_MODELS` (text "model '<m>' is not one of
   gemini-helium, gemini-4-neon, gemini-4-carbon", built from `AGY_MODELS.join(", ")`) and
   the effort one of `agy_efforts(model)` ("effort '<e>' is not one of low, medium, high").
3. check_lane (admission.rs:144-153) takes the provider: `includes_codex()` or
   `includes_agy()`, text "stage '<id>' does not license the <provider> lane".
4. One provider per unit: before the idempotency check, when any record of the stage for
   `payload.unit_id` (any phase, any invocation; use `index::stage_units`) has another
   provider, refuse with "unit '<unit>' already belongs to provider <provider> in stage
   '<stage>'; a unit id belongs to one provider" (the provider named is the existing
   record's). The
   idempotency comparison at :182-186 also compares `provider`.
5. Selectors in admission_chain.rs: `check_after_shape` parses each entry with
   `Provider::parse_selector` (refuse "--after must be codex:<unit-id> or agy:<unit-id>,
   got '<value>'"), validates the unit id, compares unit ids for self and repeat; every
   existing "--after codex:{unit}" text prints the selector as given, so Codex texts stay
   identical. `resolve_one` refuses a selector whose provider differs from the
   predecessor's manifest ("--after <selector> does not match the unit's
   provider; use <provider>:<unit>", the right selector named) and sets `Predecessor::provider`. `unit_list` joins selectors;
   `queued_message_refusal` names the queued unit by `manifest.provider.selector` and its
   predecessors by `p.provider.selector(&p.unit_id)`; `same_after` compares selectors.
   worker_control.rs:102 passes the request's selectors. Module doc at :1 names both
   selectors. runner_chain.rs:144-147 "predecessor codex:{} ({})" prints
   `predecessor.provider.selector(..)`.
6. Shared texts (a capacity, a gate or a record shared by both providers) say "native
   workers": index.rs:25-35 (the cancel hint becomes `--worker <provider>:<unit>`),
   admission.rs:207, admission_chain.rs:100, the doc comments that describe shared
   behaviour. Then update every test that pins the old words, only the expected text:
   index_tests.rs:304-309, index_tests_damage.rs:20, admission_tests.rs:510, gate_tests.rs:45,
   orchestrator/skip.rs:81, orchestrator/core/inbox_drain/commit.rs:334,
   commands/stage/commit.rs:296 and :305, commands/stage/skip_retry.rs:366,
   commands/stage/state/loop_recovery/mod.rs:364, commands/stage/complete_pipeline.rs:278,
   host_verify/submit_native_hold_tests.rs:31, commands/verify_timing_tests.rs:207
   (assert the new text; commit.rs:296 asserts its absence, keep that meaning). Run
   `rg -n "native Codex worker" loom/src loom/tests` at the end and list every remaining
   hit in your report with why it stays (a text about the Codex binary, the Codex boundary
   or Codex-only doctrine stays).
6b. Three texts outside the native-worker tree describe something both providers share:
   relay/matrix.rs:36 and relay/kind.rs:37 (doc comments: `subagents:control` starts,
   messages and cancels "a native Codex worker") and
   verify/completion/knowledge_scope.rs:29 (the refusal message's "a worker outside the
   sandbox (a native Codex worker)"; an agy worker also writes outside the stage sandbox).
   Each becomes "a native worker"; nothing else in those files changes. No test pins these
   words today (`rg -n "native Codex worker" loom/src loom/tests` finds only the source
   lines); add none.
7. index.rs:251-276: `threads_in` keeps only units whose manifest provider is Codex; its doc
   says why (the feed looks up Codex rollout files by thread id; an ACP session id has
   none). index_jobs.rs: add `provider`; doc at :8 says "whether or not a provider
   session started". Update index_tests_jobs.rs:21.
8. payload.rs:236-250: the `after` doc says it holds `codex:<unit>` or `agy:<unit>`
   selectors; payload_tests.rs and worker_control_tests.rs use selectors in `after`.
9a. Provider carried by message and cancel (names binding; each asserts the refusal text AND that
   no `control/msg-*.json` or `control/cancel.json` exists afterwards):
   - admission_tests.rs `message_with_the_wrong_provider_is_refused_and_writes_nothing`: an agy
     record refuses a message whose provider is Codex, and a Codex record refuses one whose
     provider is Agy; the right provider is accepted and writes the file.
   - admission_tests.rs `cancel_with_the_wrong_provider_is_refused_and_writes_nothing`: the same
     two directions for an invocation-bound cancel and for an operator cancel
     (`invocation_id: None`); the text names the right selector (`use --worker agy:<unit>`).
   - admission_tests.rs `wrong_provider_message_to_a_queued_unit_names_the_provider`: the
     mismatch text wins over the queued refusal.
   - worker_control_tests.rs `relay_message_and_cancel_with_the_wrong_provider_are_refused`:
     the same through `apply_worker_control` with Message and Cancel payloads
     (`Settle::Refused`, no file); this is the relay path the lead uses.
   - admission_tests.rs `an_after_selector_is_judged_by_the_daemon_alone`: the CLI cannot read
     records in a session, so `--after agy:a` on a Codex unit a is refused here (frozen contract
     unit-id-keeps-its-provider covers the same text); W4 adds no CLI-side record lookup.
   - admission_tests.rs `agy_start_keeps_a_non_default_pair`: with implementers [agy], a start
     with `testkit::agy_invocation_with`'s pair gemini-4-carbon and effort low is Admitted and
     the written manifest holds exactly that model and effort (a second case: gemini-4-neon with
     medium); the model and effort are never rewritten to the documented defaults.
9. Tests (admission_tests.rs, index_tests.rs, runner_chain_tests.rs): an agy start on a
   stage listing only codex is refused and vice versa; an agy model under codex and a
   Codex model under agy are refused; gemini-4-carbon with xhigh is refused; the same unit
   id under the other provider is refused while the first is running AND after it ended;
   an identical agy request returns the existing invocation; capacity counts both
   providers (five Codex plus one agy running refuse a seventh of either); a chained agy
   start after a Codex predecessor queues and its Queued event names the predecessor's
   provider; stage_threads drops an agy unit with a thread; jobs_in keeps it with
   provider Agy; an --after selector whose provider differs from the predecessor record's
   provider (agy:a for a Codex unit a) is refused with the right selector named, in the
   scenario of the frozen contract unit-id-keeps-its-provider.

## Traps

- doc/loom/knowledge/mistakes/codex-worker-briefing.md, "Counts and Display Text That
  Changed a Public Contract": a changed text is a contract change; list each in your report.
- doc/loom/knowledge/architecture/codex-concurrency.md, "Admission and Ingress": the
  check order is part of the contract (lane before brief read, nothing touches the
  filesystem before the id checks).
- doc/loom/knowledge/mistakes/plan-authoring.md, "A plan changed behaviour that unlisted
  frozen tests pin": chain_contract_tests.rs and queued_native_wait_contracts.rs are
  frozen; their Codex texts must keep passing. W0 changed the `after` helper of
  chain_contract_tests.rs to prefix `codex:`, which makes its `--after codex:ghost` text
  hold under the selector rule; do not change the test text yourself.

## Checks

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::admission
cargo test --manifest-path loom/Cargo.toml --lib native_worker::index
cargo test --manifest-path loom/Cargo.toml --lib native_worker::runner
cargo test --manifest-path loom/Cargo.toml --lib native_worker::chain_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::ingress_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::provider_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::gate
cargo test --manifest-path loom/Cargo.toml --lib relay::payload
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::inbox_drain
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::skip
cargo test --manifest-path loom/Cargo.toml --lib commands::stage
cargo test --manifest-path loom/Cargo.toml --lib commands::verify::timing
cargo test --manifest-path loom/Cargo.toml --lib host_verify::submit::native_hold_tests
cargo test --manifest-path loom/Cargo.toml --test queued_native_wait_contracts
```

## Report

Files changed, every user-visible text you changed (old and new), test results, and the
remaining "native Codex worker" hits with reasons.

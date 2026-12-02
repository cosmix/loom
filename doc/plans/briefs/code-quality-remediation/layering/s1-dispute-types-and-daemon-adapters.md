# layering / S1: dispute payload types to models, daemon adapters inlined

Tier: sonnet. Read `doc/plans/briefs/code-quality-remediation/common.md` first. Paths are relative to the `loom/` crate directory; run cargo there. You run in wave 3 beside a codex unit running Part A of the C3 brief, which moves other items (Part B of it runs after you both finish): it never edits your files, and you never edit its files.

## Goal

`src/models/dispute.rs` embeds five types it imports from `verify` (`ImpactFailure`, `IntegrityEvent`, `Finding`, `OpenFinding`, `RulingKind`). They move into `models`, so no production file under `src/models` references `verify`. The four one-function files under `src/daemon/server` that only forward to `stage_service` and convert its `Response` are deleted; their callers use `stage_service` directly.

## Files owned

The plan row: create `src/models/review.rs`, `src/models/integrity.rs`, `src/models/impact.rs`, `src/models/impact_failure_tests.rs`; edit `src/models/dispute.rs`, `src/models/dispute_tests.rs`, `src/verify/impact_tests/**` (`failure.rs`, `runs_tests.rs`; delete `failure_tests.rs`), `src/verify/integrity/mod.rs`, `src/verify/review/{report,store}.rs`, `src/daemon/**` (delete `server/{contracts,control_block,dispute,dispute_kinds}.rs`; edit `mod.rs`, `server/mod.rs`, `server/stage_control.rs`), `src/stage_service/**`, `src/orchestrator/core/inbox_drain/**` (you alone edit `commit.rs`, step 12), `tests/completion_gates_contracts.rs`, `tests/integrity_noise_contracts.rs`, `tests/adjudication_e2e/kinds.rs`, `tests/usage_evidence_contracts/support.rs`. Outside the row, because the moves require them: `src/verify/impact_tests.rs` (the parent module file of `impact_tests/`: one `pub use` line, step 5), `src/models/mod.rs` (three `mod` lines), and the import lines of the moved or deleted items in every other file (find them with the commands under Done when), and those lines only, among them `src/verify/integrity/{gate,count,edits}.rs`.

## Read only

`tests/layering_contracts.rs` (frozen; may not exist yet), `src/daemon/protocol.rs` (`impl From<stage_service::Response> for Response` stays as it is) and `maintainability-baseline.txt`. Edit none of them.

## What earlier waves changed

C1: `crate::verify::transitions::{save_stage, ...}` is `crate::fs::stage_store::{...}` everywhere. C2: `crate::fs::stage_request::StageRequest` is `crate::stage_service::StageRequest`; `crate::fs::stage_request::types` is gone. The removals stage deleted `src/daemon/server/dispute_store.rs`. Anchor by symbol, not line.

## Start from

`src/models/dispute.rs` (imports of the five types, `FindingSnapshot`, `IntegritySnapshot`, `ImpactSnapshot`, `select_findings`, `select_events`, `select_impact`); `src/stage_service/mod.rs` (`Response`, the `pub use` of the handlers); `src/daemon/server/stage_control.rs` (`serve_block_stage`, `serve_freeze_contracts`).

## Steps

Part A, the types. Move each item verbatim with its derives, serde attributes and doc comments.

1. `src/models/review.rs`: `Finding` (from `verify/review/report.rs`), `RulingKind` with its `closes` method and `OpenFinding` (from `verify/review/store.rs`). `report.rs` and `store.rs` import them with `use crate::models::review::{...}`; `store.rs` keeps `Ruling`, `RecordedFinding`, `CarriedFinding` and the rest.
2. `src/models/integrity.rs`: `IntegrityEvent` and `EventKind` (from `verify/integrity/mod.rs`; `AcceptedEvent` in the same file also uses `EventKind` and stays). `integrity/mod.rs` imports both with a private `use` (its own code and the sibling `tests*.rs` files that say `use super::*` need them); `gate.rs`, `count.rs`, `edits.rs` replace `use super::{current_sha256, EventKind, IntegrityEvent}` shapes by `use super::...` for what stays plus `use crate::models::integrity::{EventKind, IntegrityEvent};`.
3. `src/models/impact.rs`: `FailureKind` (with `covers`, `describe`) and `ImpactFailure` (with `line`, `bounded`) from `verify/impact_tests/failure.rs`, plus what those methods need: `named_failed`, `output_excerpt`, `SELECTED_NAMES_SHOWN`, `EXCERPT_LINES`, `EXCERPT_BYTES`, `MAX_TEST_BYTES`, `MAX_TEXT_BYTES`, `MAX_RECORDED_TESTS` (all private), and `listed` and `MAX_ID_BYTES` as `pub(crate)` (`failure.rs::check_failure_id` and the test `selected_lists_the_first_ten_names` in `runs_tests.rs` use them). The helpers `strip_control`, `tail_to_byte_limit`, `truncate_to_byte_limit`, `FAILURE_OUTPUT_MAX_BYTES` come from `crate::models::dispute`; the two modules then import each other, which Rust allows. `failure.rs` keeps `selection_digest`, `failure_id`, `check_failure_id`, `split_failure_id`, `package_label`, `output_tail` and imports `crate::models::impact::MAX_ID_BYTES` for `check_failure_id`.
4. Tests: move `src/verify/impact_tests/failure_tests.rs` to `src/models/impact_failure_tests.rs` unchanged except `use super::*;` now resolves to `models::impact`; end `impact.rs` with `#[cfg(test)] #[path = "impact_failure_tests.rs"] mod tests;` and delete the same attribute in `failure.rs`. In `runs_tests.rs` replace `use super::super::failure::listed;` by `use crate::models::impact::listed;`.
5. `src/models/mod.rs`: add `pub mod impact;`, `pub mod integrity;`, `pub mod review;` in alphabetical place. `src/verify/impact_tests.rs`: the line `pub use failure::{check_failure_id, FailureKind, ImpactFailure};` becomes `pub use failure::check_failure_id;`.
6. `src/models/dispute.rs` lines 15-18 become `use crate::models::impact::ImpactFailure; use crate::models::integrity::IntegrityEvent; use crate::models::review::{Finding, OpenFinding, RulingKind};`. Same rewrite in `dispute_tests.rs` (`verify::integrity::EventKind`).
7. Rewrite every other importer to the new paths. Old to new: `crate::verify::impact_tests::{FailureKind, ImpactFailure}` and `super::failure::{FailureKind, ImpactFailure}` and `crate::verify::impact_tests::failure::FailureKind` to `crate::models::impact::`; `crate::verify::integrity::{EventKind, IntegrityEvent}` to `crate::models::integrity::`; `crate::verify::review::report::Finding` and `crate::verify::review::store::{OpenFinding, RulingKind}` to `crate::models::review::`; `loom::verify::...` to `loom::models::...` in `tests/` (`integrity_noise_contracts.rs`, `adjudication_e2e/kinds.rs`, `usage_evidence_contracts/support.rs`). Qualified forms such as `integrity::IntegrityEvent` in `stage_service/observer.rs` become `crate::models::integrity::IntegrityEvent`. A grouped import that held moved and staying names splits in two. A test file that used `use super::*` inside `verify/impact_tests/` and got `FailureKind` or `ImpactFailure` from the parent's re-export gets its own explicit `use crate::models::impact::{...};`. The search `rg -l 'impact_tests::|verify::integrity|verify::review|review::(report|store)' src tests` lists the candidate files, many of which import only names that stay in `verify`; edit those that name a moved type, and let `cargo check --all-targets` find the grouped multi-line imports the search misses.

Part B, the adapters.

8. `src/stage_service/mod.rs` already exports `handle_dispute_criteria` (pub), `handle_freeze_contracts`, `handle_block_stage` (`pub(crate)`) and, under `cfg(test)`, `handle_file_dispute`, each returning `stage_service::Response` (variants `Ok`, `Error`, `DisputeCreated`, `ContractsFrozen`). The deleted adapters only added `.map(Into::into)` into `daemon::protocol::Response`. Delete the four files, their `mod` lines and `pub use`/`pub(crate) use` lines in `daemon/server/mod.rs`, and the matching names in `daemon/mod.rs` (`handle_file_dispute`, `handle_dispute_criteria`, `handle_block_stage`, `handle_freeze_contracts`).
9. `daemon/server/stage_control.rs`: `serve_block_stage` calls `crate::stage_service::handle_block_stage` in the operator branch and `handle_agent_block_for_session` in the other, with one `.map(Into::into)` after the `if`; `serve_freeze_contracts` calls `crate::stage_service::handle_freeze_contracts(...).map(Into::into)` before `unwrap_or_else`. Messages stay as they are.
10. Switch the spool path to `stage_service::Response`: in `orchestrator/core/inbox_drain/{apply,freeze,commit,stage_request_dispatch}.rs` and the tests `freeze_tests.rs`, `commit_tests_signing.rs`, `use crate::stage_service::{handle_block_stage, handle_freeze_contracts, Response};` (only the names each file uses). In `stage_request_dispatch.rs` delete the three `.map(Into::into)` calls. The remaining `Ok(other)` arms stay.
11. Other callers: `tests/completion_gates_contracts.rs` (`use loom::stage_service::{handle_dispute_criteria, Response};` and the header comment), `fs/stage_request/tests/apply.rs` (`use crate::stage_service::handle_dispute_criteria;`), `orchestrator/core/event_handler/verdict_retirement_tests.rs` (`crate::stage_service::handle_block_stage`, `crate::stage_service::Response::Ok`), `daemon/server/dispute_kinds_tests.rs` (`crate::stage_service::handle_file_dispute`, `crate::stage_service::Response::Error`). The `daemon/server/*_tests.rs` files are declared from `stage_service` through `#[path]` and say `use super::*`: leave their `#[path]` lines.
12. `inbox_drain/commit.rs` has a test calling `crate::commands::stage::native_gate::tests::seed_active_worker`. The wave-mate moves that module; change the call to `crate::native_worker::gate::tests::seed_active_worker`. That line fails to compile until the wave-mate finishes; do not edit its files.

## Traps

- `plan_session::model::FailureKind` (used in `plan_session/bridge/**`, `plan_server/wire/tests_chat.rs`) and `planning::findings::Finding` share names with the moved types. Do not touch them.
- Serialized shapes stay identical: `FailureKind` is tagged `outcome` in kebab-case, `RulingKind` is lowercase, `EventKind` is snake_case. Never change an attribute.
- The daemon `Response` has more variants than `stage_service::Response`; only the conversion in `daemon/protocol.rs` (`impl From<stage_service::Response>`) stays and still has callers.
- Do not add `pub use` of a moved type in `verify`, `commands` or `daemon`; a private `use` in `integrity/mod.rs` is the single exception named above. The contract `moved-items-have-one-home` fails on any `pub use`, `pub(crate) use` or `pub(super) use` statement in those directories that names `FailureKind`, `ImpactFailure`, `IntegrityEvent`, `EventKind`, `Finding`, `OpenFinding` or `RulingKind`, so `pub use failure::{check_failure_id, FailureKind, ImpactFailure};` in `src/verify/impact_tests.rs` must lose both type names (step 5) and `verify/review/{report,store}.rs` must not re-export `Finding`, `OpenFinding` or `RulingKind`. `check_failure_id` stays re-exported.
- The size ledger has no row for `failure.rs`, `failure_tests.rs`, `integrity/mod.rs` or `review/*`, so the moved items carry no row; each moved function is under 50 lines today and stays so. Rows exist for `tests/completion_gates_contracts.rs` (`wiring_dispute_indexes_the_wiring_list`, 51) and `src/daemon/server/tests.rs` (`test_collect_status_with_stages`, 77): change only `use` lines and the header comment there, never a line inside those functions.
- Beside you the C3 unit edits files in `src/fs`, `src/native_worker`, `src/commands`, `src/utils`, `src/agent_state`, `src/verify/completion`, `src/orchestrator/signals` and `src/daemon/server/{client,client_tests,client_shutdown_tests}.rs` (import lines for `admin_proof`). None of your type names appear in those lines. A compile error in one of its files is not yours.
- Doc comments that name an old path (`rg -n 'verify::(impact_tests|integrity|review)' src --glob '*.rs'` on comment lines) get the new one.

## Done when

`rg -n 'crate::verify' src/models --glob '*.rs'` shows only test files; the four daemon files are gone; `rg -n 'daemon::(handle_|server::(contracts|control_block|dispute))' src tests` has no hit; `rg -n 'impact_tests::(failure::)?(ImpactFailure|FailureKind)|integrity::(IntegrityEvent|EventKind)|report::Finding|store::(OpenFinding|RulingKind)' src tests` has no hit (grouped multi-line imports are caught by the compiler). Contracts `models-fs-git-do-not-import-verify` (models half) and `re-export-shims-are-gone` (the four daemon files) hold.

## Proof

```bash
cargo build --all-targets
cargo test --lib models::
cargo test --lib stage_service::
cargo test --lib verify::impact_tests::
cargo test --lib verify::integrity::
cargo test --lib verify::review::
cargo test --lib orchestrator::adjudication::
cargo test --lib orchestrator::core::inbox_drain::
```

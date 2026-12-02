# layering / C2: tool_artifacts to git, the shell lexer to parser, shim files deleted

Tier: codex gpt-6.2-sol, effort high. Wave 2, after C1. Read `doc/plans/briefs/code-quality-remediation/common.md` first. Paths are relative to the `loom/` crate directory; run cargo there. No git, no `.loom/`, no test needing a git fixture. Use plain `mv`.

## Goal

Two leaf modules move down to where their users can reach them without a cycle, and twelve files that only re-export or forward an item are deleted with every importer pointed at the real path. `testrun` stops importing `plan`; `git` stops importing `verify::tool_artifacts`; no shim path stays importable.

## Files owned

The plan row: `src/verify/tool_artifacts.rs`, `src/git/tool_artifacts.rs`, `src/plan/schema/validation/shell_lex.rs`, `src/parser/shell_lex.rs`, `src/commands/subagents/ledger.rs`, `src/commands/subagents/resolve.rs`, `src/commands/usage/codex_discovery.rs`, `src/commands/status/**`, `src/commands/status.rs`, `src/status/**`, `src/fs/stage_request/**`, `src/commands/run/graph_loader.rs`, `src/verify/criteria/environment.rs`, `src/verify/criteria/mod.rs`, and in `src/commands/stage/`: `criterion_output.rs`, `complete_verification.rs`, `complete_verification_v2.rs`, `complete_verification_v2_tests.rs`, `contracts/freeze.rs`, `contracts/freeze/prepared.rs`. You also edit the mod declarations the moves require in parent module files (`src/verify/mod.rs`, `src/git/mod.rs`, `src/parser/mod.rs`, `src/plan/schema/validation.rs`, `src/commands/stage/mod.rs`, `src/commands/subagents/mod.rs`, `src/commands/usage/mod.rs`, `src/commands/run/mod.rs`) and the import lines of the moved or deleted items in every other file of the tree (for example `src/verify/criteria/environment_contract_tests.rs`), and those lines only.

## Read only

`tests/layering_contracts.rs` (frozen; may not exist yet) and `maintainability-baseline.txt`. Edit neither.

## Start from

`is_tool_artifact` and `NAMES` in `src/verify/tool_artifacts.rs`; `src/plan/schema/validation.rs` (the `shell_lex` declaration); `src/commands/subagents/mod.rs`, `src/commands/status.rs`, `src/commands/status/render/mod.rs`, `src/commands/run/mod.rs`, `src/fs/stage_request/mod.rs` (each declares the shims below).

## What C1 changed

`verify::transitions` is gone: stage persistence is `crate::fs::stage_store`, the state machine is `crate::stage_state`, `compute_all_levels` is `crate::models::levels`. The removals stage deleted `commands/status/merge_status.rs`, `fs/safe_write.rs` and `daemon/server/dispute_store.rs`.

## Steps

1. tool_artifacts: `mv src/verify/tool_artifacts.rs src/git/tool_artifacts.rs` (inline tests move with it). Add `pub mod tool_artifacts;` to `src/git/mod.rs` (between `target_guard` and `user_git`); delete `pub mod tool_artifacts;` from `src/verify/mod.rs`. Rewrite `crate::verify::tool_artifacts::` to `crate::git::tool_artifacts::` in: `git/changes.rs`, `git/branch/status.rs`, `git/cleanup/removal.rs`, `git/cleanup/worktree.rs` (also its doc line 178), `handoff/completion/content.rs` (3 lines), `handoff/completion/content_tests.rs`, `verify/contracts/changes.rs`, `verify/contracts/special_walk.rs` (also doc line 17), `verify/review/fingerprint_tests.rs`, `daemon/server/observer_tests.rs`, and the doc text in `verify/review/observer.rs` (line 7).
2. shell_lex: `mv src/plan/schema/validation/shell_lex.rs src/parser/shell_lex.rs` (it imports nothing from `crate`). One content change: `Word::command_name` is `pub(super)` today, which made it visible to `plan::schema::validation`; under `crate::parser` that scope no longer reaches its callers, so change it to `pub(crate) fn command_name(&self) -> &str`. Nothing else in the file changes (`rg -n 'pub\(super\)' src/parser/shell_lex.rs` shows only that line before the edit, none after). Add `pub(crate) mod shell_lex;` to `src/parser/mod.rs`; delete `pub(crate) mod shell_lex;` (line 24) from `src/plan/schema/validation.rs`. Every importer becomes `crate::parser::shell_lex::...`: the absolute `crate::plan::schema::validation::shell_lex::` users `host_verify/freeze_artefacts.rs`, `testrun/{recognize,command}.rs`, `verify/criteria/{cache,cache_ignore,cache_executable}.rs`, `sandbox/config/preflight/{hook_commands,exec_wrappers}.rs`, `sandbox/config/preflight/hook_commands/paths.rs`; and the relative users under `src/plan/schema/validation/`: `v2_lints/{mod,rust_filters,knowledge_check,loom_subcommands,regex_patterns,network_probe,registry_domains}.rs`, `v2_fields/provision_installs.rs`, `criterion_hazards.rs`, `criterion_hazards/{masked_exit,negated_search,ungrantable}.rs`, `base_tree.rs`, `search_args.rs`, `preflight_commands.rs` (`super::shell_lex::` and `super::super::shell_lex::`). Prose mentions of `shell_lex` in comments stay.
3. Delete each shim below, drop its `mod` line, and repoint the importers:

| Shim file (delete) | Declared at | Importers | New path |
| --- | --- | --- | --- |
| `commands/subagents/ledger.rs` | `subagents/mod.rs` `pub(crate) mod ledger;` | `classify.rs` (`use super::{ledger, metrics, summary}`), `classify/lifecycle.rs`, `wait/identity.rs`, `wait/parent_scan.rs`, `forward_jobs.rs`, `render_forward.rs` (`use super::super::{forward_jobs, ledger}`), `usage/mod.rs`, tests `render_forward_tests.rs`, `classify_recovery_tests.rs`, `subagent_lifecycle/tests.rs`, `subagent_lifecycle/tests_qualified.rs` | `crate::provider_data::ledger` |
| `commands/subagents/resolve.rs` | `subagents/mod.rs` `pub(crate) mod resolve;` | `render.rs`, `wait/identity.rs`, `wait/parent_scan.rs`, `usage/discovery.rs` (2 qualified), `usage/usage_tests.rs`, `status/data/busy.rs` | `crate::provider_data::resolve` |
| `commands/usage/codex_discovery.rs` | `usage/mod.rs` | `usage/mod.rs` (`codex_discovery::discover`, `codex_discovery::CodexDiscovery::default()`) | `crate::provider_data::codex_discovery` |
| `fs/stage_request/types.rs` | `stage_request/mod.rs` `mod types;` and `pub use types::StageRequest;` | `apply.rs`, `spool.rs` (also `super::types::QueuedRequest` x4), and the 13 files importing `crate::fs::stage_request::StageRequest` (`relay/payload.rs`, `orchestrator/core/inbox_drain/{apply,stage_request_dispatch,tests_matrix}.rs`, `orchestrator/core/spool_drain_tests.rs`, `commands/stage/{dispute_transport,contracts,state_relay,state,dispute_kinds,dispute_criteria_tests}.rs`, `commands/stage/contracts/freeze_choices_tests.rs`, `tests/integration/relay_dispute_replacement_e2e.rs`) | `crate::stage_service::{QueuedRequest, StageRequest}` (`loom::stage_service::StageRequest` in `tests/`) |
| `commands/stage/criterion_output.rs` | `stage/mod.rs:11` | `stage/acceptance_runner.rs:10` | `crate::verify::criteria::format_criterion_result` |
| `commands/status/data.rs` | `commands/status.rs` `pub mod data;` | about 38 files under `src` (all of `commands/status/{ui,render,web}`, `codex_lifecycle/{direct_tests,tests}.rs`, `commands/usage/cross_surface_tests.rs`), `tests/token_flow_contracts/support.rs`, `tests/stage_exits_contracts.rs`; in `commands/status.rs` two `use data::collect_status_data;` | `crate::status::data` (`loom::status::data` in `tests/`) |
| `commands/status/render/attention_model.rs` | `render/mod.rs` `pub mod attention_model;` | `render/{attention,graph}.rs` (`super::attention_model`), `ui/tui/app.rs`, `ui/tui/ledger/{mod,entries,panels,cells_activity}.rs` and 6 ledger test files, `web/model_tests.rs`, `tests/stage_exits_contracts.rs` | `crate::status::attention_model` |
| `commands/stage/contracts/freeze/prepared.rs` | `contracts/freeze.rs:33` | `freeze.rs:35` | replace the two lines by `#[cfg(test)] use crate::verify::contracts::freeze::{prepare_contract, run_prepared};` |
| `commands/run/graph_loader.rs` | `run/mod.rs:12` | `run/foreground.rs:8`, `run/tests/preflight.rs:4` | `crate::plan::graph::build_execution_graph` |
| `verify/criteria/environment.rs` | `criteria/mod.rs` `#[cfg(test)] mod environment;` | `criteria/environment_contract_tests.rs:4` (`super::environment::environment_marker`) | `crate::verify::environment::environment_marker` |
| `commands/stage/complete_verification_v2.rs` | `complete_verification.rs:26` | none; it only hosts `complete_verification_v2_tests.rs` | in `complete_verification.rs` replace `mod complete_verification_v2;` by `#[cfg(test)] #[path = "complete_verification_v2_tests.rs"] mod complete_verification_v2_tests;`; in the test file `use super::super::VerificationChecks; use super::run_v2;` become `use super::VerificationChecks; use crate::verify::completion::complete_verification_v2::run_v2;` |
| `status/merge_status.rs` | `status/mod.rs:4` | `status/data/collector.rs` (2), `collector_snapshot.rs`, `collector_tests.rs` | `crate::git::merge::{build_merge_report, check_merge_state, MergeState, MergeStatusReport}` |

4. `render/mod.rs` also has `pub use attention_model::{attention_entries, failure_label};`: delete it and point its users (`commands/status/web/model_tests.rs` twice via `crate::commands::status::render::attention_entries`, `tests/stage_exits_contracts.rs`) at `crate::status::attention_model::attention_entries`.

## Traps

- Grouped imports: `use crate::commands::status::{data::StageSummary, ui::theme::Theme}` (`ledger/cells.rs`, `ledger/rows.rs` twice), `commands::status::{data::{...}, render::attention_model::{...}, ui::theme::Theme}` (`ledger/cells_activity.rs`), `use crate::{commands::status::data::CompletionBlockerState, ...}` (`ledger/tests_alignment.rs`). Split the `data`/`attention_model` item into its own `use crate::status::...` line.
- `commands/stage/{dispute_transport,contracts,state}.rs` import `{append_to_spool, spool_path, spool_target_from_cwd, StageRequest}` in one group: leave the first three names on `crate::fs::stage_request` and move `StageRequest` to its own `use crate::stage_service::StageRequest;`.
- `src/status/blocked_guidance.rs` and `src/status/**` use `super::attention_model` for the real module. Do not touch those.
- Comment text that names a deleted path (`context/untrusted.rs:20` `commands::status::data::sanitize`, `fs/stage_request/apply.rs` header) gets the real path.
- Do not edit the four daemon adapters (`daemon/server/{contracts,control_block,dispute,dispute_kinds}.rs`); S1 owns them.
- `commands/status/render/attention_model.rs` and `data.rs` are globs; items such as `is_contract_phase` and `human_review_choices` exist in `crate::status::attention_model`.
- Do not widen visibility to make an import work, with one exception: `Word::command_name` in step 2. The items you import from `provider_data` and `status` are already `pub(crate)` or `pub`.
- `src/status/data/collector_display_tests.rs` imports `commands::status::render`; that is a test file and stays.
- No alias at the old path: the contract `moved-items-have-one-home` rejects, in production files under `src/verify`, `src/commands` and `src/daemon`, any `pub use`, `pub(crate) use` or `pub(super) use` statement naming `StageRequest`, `tool_artifacts` or `shell_lex`. The one re-export that stays is `pub use types::{QueuedRequest, StageRequest};` in `src/stage_service/mod.rs` (the item's own submodule, outside those directories).
- Files under `cfg(target_os = "macos")` that you edit: list them in the report.
- The size ledger has no row for a file you move (`tool_artifacts.rs`, `shell_lex.rs`) or delete. Rows exist for `src/commands/status.rs` (`execute_static`, 81), `src/commands/status/render/graph.rs` (`render_graph`, 64), `src/commands/status/ui/tui/renderer.rs` (`render_completion`, 119) and `src/plan/schema/validation.rs` (file and function rows): you only touch their `use` and `mod` lines in place, so no function line count may change.

## Done when

None of the 12 shim files above exists (`src/daemon/server` four excepted); `rg -n 'plan::schema::validation::shell_lex|verify::tool_artifacts' src tests` has no hit; `rg -n 'subagents::(ledger|resolve)|usage::codex_discovery|commands::status::(data|render::attention_model)|stage_request::(types|StageRequest)|crate::status::merge_status' src tests` has no hit; `rg -n 'crate::plan' src/testrun` has no hit. Contracts `testrun-does-not-import-plan` and the git half of `models-fs-git-do-not-import-verify` hold.

## Proof

```bash
cargo build --all-targets
cargo test --lib git::tool_artifacts::
cargo test --lib parser::
cargo test --lib status::
cargo test --lib commands::subagents::classify
```

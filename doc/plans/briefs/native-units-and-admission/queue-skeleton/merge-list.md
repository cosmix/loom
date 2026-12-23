# queue-skeleton: the reconciled merge list

Read `doc/plans/briefs/native-units-and-admission/common.md` and `queue-skeleton/shared-types.md` first. This file is the one list of what the skeleton merges, by target file, with the worker that writes each line. It reconciles the skeleton surfaces of stages `admission` (two files), `throttle-signals`, `claude-units`, `native-lane`, `dispatch` and `native-subagents` (which also covers `native-subagent-tokens`), all in `doc/plans/briefs/native-units-and-admission/<stage>/skeleton-surface.md` (and `admission/skeleton-surface-waits.md`). A worker copies declarations from the surface this file names; where this file and a surface differ, this file wins, and where this file and `shared-types.md` differ, `shared-types.md` wins except for the settlements S1 to S9 below, which the plan owner confirms.

Statements about the tree were read at 62beb743c. Every worker reads its files again at its stage base and anchors each edit by symbol name or by a sentinel for `rg -F`, never by line number.

## Two skeleton stages

The work does not fit six workers of about 30 minutes. It is split into two stages that run side by side, share no file and depend on nothing; every later stage depends on both.

- `queue-skeleton` (briefs in this directory, workers k1 to k6): the `crate::units` module, `quota::pressure`, the daemon tick module and its wiring, the scheduling report, the `unit-claim` hook entry, the queue's discard at reset, retry and a new worktree, the sessions' read grant for the `units` state directory, the visibility changes later stages need.
- `native-skeleton` (briefs in `native-skeleton/`, workers n1 to n6): the native journal, every literal site of the native records, the native launch and the two reducers' call sites, the subagent gate and probe, the native unit admission stub, the child token stub, the `subagents` CLI entries, and the six configuration keys.

Two seams of the surfaces change so that neither stage needs the other (settlement S5).

## Settlements

- **S1. One unit id rule.** `crate::units::queue::is_unit_id(value: &str) -> bool` is the one predicate (`^[a-z0-9][a-z0-9-]*$`, at most 64 bytes). No function `validate_unit_id` is written in `units`; the claude-units surface asked for it under that name and must follow (its `skeleton-surface.md` section 1 and `a-token-claim.md` "Read first"). The queue's own path code turns a false answer into an error naming the id. `native_worker::ids::validate_unit_id` is the native lane's older and looser rule (it admits upper case and `_`) and is not touched. Plan 3 exposes no predicate: its verify rule (stage `units-verify`) is the same pattern with the same bound of 64 bytes, so a plan that verifies has ids this function accepts.
- **S2. The transcript proof.** `subagent_lifecycle::claude_running` gets both requests: `proven_path` (throttle-signals) as a new `pub(crate)` function, and `proven_transcript` (claude-units) kept as its one-line wrapper and raised to `pub(crate)`.
- **S3. Inert stubs beyond the three kinds of rule 10.** Rule 10 makes a stub inert when failing loudly would fail the tests of a stage that runs beside it. By that reason these stubs are inert, with `replaced by stage <id>` in their doc comment: `tokens::children::unreported_units` returns 0 (stage `admission` worker s1 calls it from `plan_stats::build` on every archived record; the native-subagents surface wrote it as `todo!`, the admission surface asked for 0); `native_worker::subagent_gate::state_lines` returns an empty list (the dispatch surface: `publish_scheduling_report` calls it on every pass; the native-subagents surface wrote `todo!`); every stub the native-subagents surface marks inert. The owner confirms S3; it adds no behaviour.
- **S4. Derives.** `UnitKind`, `UnitState`, `Verdict`, `AttemptEnd`, `WaitReason` and `ShiftReason` derive `Copy, Eq` beside the derives of `shared-types.md`: `units::place::Placement` derives `Copy, Eq` over `ShiftReason` and `WaitReason`. `AttemptEnd`, `Worker`, `AttemptRecord` and `QueueEntry` derive `Serialize, Deserialize` (they are part of the queue file). `ProviderAdmission` and `AdmissionState` derive `Default` (a fresh state holds `None` everywhere).
- **S5. The two seams that make the stages independent.**
  - (a) The two reducers' calls into the children modules pass a classifier argument. The surface named `crate::units::throttle::classify_text` there, which lives in the other skeleton stage. `native-skeleton` passes a private inert function of the reducer's own file instead, `no_throttle_marker` in `native_worker/machine/turns.rs` and in `native_worker/acp/mod.rs` (body `false`, doc comment `Inert: no marker table until replaced by stage throttle-signals.`). Stage `throttle-signals` owns both files: its worker t2 (`machine/turns.rs`) and its main agent (`acp/mod.rs`, before t3 starts) replace the argument with `classify_text` and delete the function. The children modules keep the `classify` parameter, so stage `native-subagents` tests them with its own classifier.
  - (b) The port that admits a native unit names no type of the other skeleton stage: `unit_dispatch/ports.rs` declares `NativeStart` (the fields of the native lane's `UnitStart`, with the provider as `Implementer`) and `fn admit_unit(&self, work_dir: &Path, stage: &Stage, unit: &NativeStart) -> Result<AdmissionOutcome, String>;`, whose `LivePorts` body is `todo!("replaced by stage dispatch")`. `AdmissionOutcome` exists at 62beb743c. Stage `dispatch` builds the `UnitStart` in the live port. The method must be in the skeleton: the contracts of stage `dispatch` are proved red in a checkout of the stage's base, where a method added by that stage's own main agent does not exist.
- **S6. Dead code in the tick module.** Nothing calls the scheduler's items until stage `dispatch` fills `tick_units`, and `orchestrator::core`'s `pub(super)` items warn `dead_code` under `-D warnings`. `unit_dispatch.rs` opens with `#![allow(dead_code)] // Nothing calls the scheduler yet: replaced by stage dispatch.` Stage `dispatch` deletes the line; the plan's search for `replaced by stage` finds it if it stays.
- **S7. Test file names.** The skeleton writes its own tests only under names no later stage claims: `units/queue_tests.rs`, `units/lane_tests.rs`, `units/waits_tests.rs`, `units/admission_state_tests.rs`, `units/token_tests.rs`, `units/request_check_tests.rs`, `units/attempt_stray_tests.rs`, `orchestrator/scheduling_report_units_tests.rs`, `user_config/units_keys_tests.rs`, `native_worker/model_event_tests.rs`. Claimed by later stages, never written here: `token_claim_tests.rs`, `bind_tests.rs`, `place_tests.rs`, `admission_limit_tests.rs`, `units/admission/**`, `units/place/**`, `attempt_tests.rs`, `units/attempt/**`, `request_tests.rs`, `throttle*_tests.rs`, `quota/pressure_tests.rs`, `tokens/children_tests.rs`, `units/decide/*_tests.rs`, `unit_dispatch/*_tests.rs`, `commands/hook/unit_claim_tests.rs`. The contract files of the table below are no test files of this kind.
- **S8. File access of `units`.** The queue, the tokens and the admission file reuse the verification store's no-follow primitives: `host_verify/mod.rs` declares `pub(crate) mod store_fs;` and `store_fs`'s `open_root`, `refuse_unsafe`, `create_dirs`, `replace_file`, `read_in`, `read_json` and `remove_job_dir` become `pub(crate)` (worker k1). The per-stage queue lock is a file `units/<stage-id>/queue.lock` opened with `fs::safe_fs::open_safely` (`O_RDWR | O_CREAT`, mode `0o600`) and held with `fs::safe_fs::flock_exclusive`. `waits.json` and `admission.json` take the same lock pattern on `units/waits.lock` and `units/admission.lock`.
- **S9. Scheduling report lines.** The two alert renderers asked by the dispatch surface (section 5) live in a new file `orchestrator/scheduling_report_units.rs`, severity `Info` (both resolve without the operator), times printed `%Y-%m-%dT%H:%M:%SZ`.

## Conditions on earlier plans

The skeleton compiles only on a tree where these hold. A worker that finds one false stops and reports.

- Plan 3's lane type `crate::models::stage::units::Lane` exists with ten variants, `as_str`, `provider() -> Implementer` and `is_floor`, derives `Copy, Eq` and serialises as its one spelling (`"haiku"`, `"codex terra"`); its `UnitSpec` is in the same module (stage `compiled-skeleton` of plan 3). Plan 3's stage record carries the units (`stage.unit_record.units`, a flattened `UnitRecord`); nothing in the skeleton reads it.
- Plan 3's unit `check` is a list of `crate::models::stage::AcceptanceCriterion` (exists at 62beb743c, re-exported from `models::stage::checks`).
- Plan 2's test job types `crate::host_verify::test_jobs::{TestRequest, TestResult, TestSubmission}` exist (plan 2, stage `verification-skeleton`); `unit_dispatch/ports.rs` imports them.
- Plan 2's section `[ceilings]` exists with the key `ceilings.check_commands`, a project tier, and its rows in the web configuration fixture and in the section assertions of the settings model test (plan 2, stage `verification-skeleton`). Worker n6 copies every place `check_commands` appears.
- Nothing of plan 1 is read by the skeleton. Stage `dispatch` edits plan 1's quiet predicate.

## Stage `queue-skeleton`, by target file

Before any worker starts, the stage's main agent writes `pub mod units;` in `loom/src/lib.rs` (name order, after `pub mod tokens;` and before `pub mod update_check;`), and `loom/src/units/mod.rs`:

```rust
//! The daemon's unit scheduler: queue file, lanes, tokens, admission and
//! decisions (plan native-units-and-admission).

pub mod admission;
pub mod attempt;
pub mod bind;
pub mod decide;
pub mod lane;
pub mod place;
pub mod queue;
pub mod request;
pub mod throttle;
pub mod token;
pub mod waits;
pub mod watch;

#[cfg(test)]
mod bind_contract_tests;
#[cfg(test)]
mod request_contract_tests;
#[cfg(test)]
mod throttle_contract_tests;
#[cfg(test)]
mod watch_contract_tests;
```

It creates each of the twelve files the module names, empty, and the four contract files `loom/src/units/{bind,request,throttle,watch}_contract_tests.rs`, each holding the one doc line of the section "Contract files the skeleton declares" (they belong to later stages; worker k1 owns them).

This stage's own contract files (`loom/src/units/skeleton_contract_tests.rs`, `loom/src/orchestrator/core/unit_dispatch_contract_tests.rs`, `loom/tests/units_skeleton_cli_contracts.rs`) belong to its contract writer, a session that works in the same worktree at the same time. The main agent and the workers never create, empty or edit one. The writer adds their `mod` lines: it may already have created `loom/src/units/mod.rs` holding `mod skeleton_contract_tests;`, added `mod units;` to `loom/src/lib.rs` and added `mod unit_dispatch_contract_tests;` to `loom/src/orchestrator/core/mod.rs`. Add your lines to the file you find, keep every line the writer added, and leave exactly one `mod skeleton_contract_tests;` in `units/mod.rs` and exactly one `pub mod units;` in `lib.rs` (a `mod units;` found there becomes `pub mod units;`).

| Target | Worker | What |
| --- | --- | --- |
| `units/mod.rs` | main agent, then k1 | the module list above, written before any worker starts; k1 owns it from then on |
| `units/queue.rs`, `units/queue_tests.rs` | k1 | shared-types queue section; `is_unit_id` (S1); `discard` (dispatch surface section 4); real bodies and tests |
| `host_verify/mod.rs`, `host_verify/store_fs.rs` | k1 | visibility (S8) |
| `units/queue_fs.rs` (new, only when `queue.rs` passes 300 lines) | k1 | the path and lock helpers of the queue |
| `sandbox/settings.rs`, `sandbox/settings/tests.rs` | k1 | `"units"` in `STATE_READ_DIRS`, with the list and the count the tests pin |
| `loom/src/commands/verify.rs`, `loom/src/commands/verify_timing.rs` | k1 | the module line of `commands/verify/units_contract_tests.rs`; `worker_refusal` becomes `pub(super)` |
| `units/lane.rs`, `units/lane_tests.rs` | k2 | shared-types lane section; real |
| `units/waits.rs`, `units/waits_tests.rs` | k2 | shared-types waits section; real |
| `units/admission.rs`, `units/admission_state_tests.rs` | k2 | shared-types admission section (real) plus admission surface additions (stubs except the accessors) |
| `units/throttle.rs`, `units/throttle_claude.rs` | k2 | shared-types throttle types; throttle-signals surface sections 1 and 2 (stubs) |
| `quota/mod.rs`, `quota/pressure.rs` | k2 | admission surface: `pub mod pressure;` and three stubs, two constants |
| `units/place.rs` | k3 | admission surface `place.rs` section: types, accessors real, stubs |
| `subagent_lifecycle/claude_running.rs` | k3 | S2; `recently_active` becomes `pub(crate)` |
| `commands/hook/reviewer_model.rs` | k3 | `resolve_for` becomes `pub(crate)` |
| `units/token.rs`, `units/token_tests.rs` | k4 | shared-types token section (real) plus claude-units surface section 2 (stubs) |
| `units/bind.rs` | k1 | claude-units surface section 3 |
| `units/watch.rs` | k4 | claude-units surface section 4b |
| `commands/hook/idle_stop_units.rs` (new), its `mod` line in `commands/hook/mod.rs` | k6 | claude-units surface section 4a |
| `units/request.rs`, `units/request_check_tests.rs` | k4 | native-lane surface `request.rs` section; `check_refusal` real |
| `units/attempt.rs`, `units/attempt_stray_tests.rs` | k4 | dispatch surface section 3; `stray_path` and `load_stray` real |
| `units/decide.rs`, `units/decide/{fill,ready,ends,checks,reviews}.rs` | k4 | dispatch surface section 2 |
| `orchestrator/core/unit_dispatch.rs` and `unit_dispatch/{check_jobs,fill,place_pass,ports,stage_pass,stages,fake_ports}.rs` | k5 | dispatch surface section 1, with S5 (b) and S6 |
| `orchestrator/core/mod.rs` | k5 | `mod unit_dispatch;`; `max_parallel_from_flag: true,` in `tests::create_test_config` |
| `orchestrator/core/run.rs` | k5 | `self.tick_units();` after `self.tick_native_workers();` in `run_tick` |
| `orchestrator/core/orchestrator.rs` | k5 | field `units`; `OrchestratorConfig.max_parallel_from_flag` |
| `daemon/server/orchestrator.rs`, `commands/run/foreground.rs` | k5 | the field from the flag |
| `commands/stage/state/loop_recovery/mod.rs`, `commands/stage/skip_retry.rs` | k5 | `queue::discard` calls (dispatch surface section 4) |
| `orchestrator/core/spawn_setup.rs` | k5 | `queue::discard` in `forget_for_new_worktree` |
| `orchestrator/scheduling_report.rs`, `scheduling_report_units.rs` (new), `scheduling_report_units_tests.rs` (new), `scheduling_report_subagents.rs` (new, inert), `scheduling_report_tests.rs` | k6 | three fields, two types, alert lines (S9), native-subagents surface section 11 |
| `orchestrator/core/stage_executor.rs` | k6 | the `SchedulingReport` literal gains three fields |
| `cli/types_ops.rs`, `cli/dispatch.rs`, `commands/hook/mod.rs`, `commands/hook/unit_claim.rs` (new) | k6 | claude-units surface section 4 |

## Stage `native-skeleton`, by target file

| Target | Worker | What |
| --- | --- | --- |
| `native_worker/model.rs`, `native_worker/model_event.rs` (new), `native_worker/model_event_tests.rs` (new), `native_worker/model_tests.rs` | n1 | `NativeEvent::{Throttled, Child}`, `Usage.child`, `NativeChild`, `NativeUnitState.{throttle, children}`, `NativeManifest.{subagents, subagents_off}`; the `impl NativeEvent` block moves; the two production literals: `child: None` in `acp/answers.rs::usage_action`, `subagents: false, subagents_off: None` in `admission.rs::admit_start` |
| `native_worker/index_fold.rs`, `native_worker/index_tests.rs` | n1 | fold of `Throttled` and `Child`; the fold test of the native-subagents surface section 7; the file's own literal sites |
| `native_worker/index_jobs.rs` | n1 | `NativeUsage.child` |
| `native_worker/index.rs`, `native_worker/index_children.rs` (new, inert) | n1 | native-subagents surface section 10 |
| literal sites under `native_worker/**` | n2 | the list in `doc/plans/briefs/native-units-and-admission/native-skeleton/n2-native-literals.md` |
| literal sites outside `native_worker/**` | n3 | the list in `doc/plans/briefs/native-units-and-admission/native-skeleton/n3-other-literals.md` |
| `native_worker/boundary/{mod,launch_spec}.rs` and five boundary test callers | n4 | native-subagents surface section 6 |
| `native_worker/supervisor/{mod,session,io}.rs` | n4 | surface section 2 (supervisor lines), section 10 (`CAPPED_MARKER`) |
| `native_worker/acp/{mod,wire,answers,prompts,close,children,test_support}.rs`, `loom/tests/agy_acp_contracts.rs` | n4 | surface sections 6 and 9, with S5 (a) |
| `native_worker/machine/{mod,turns,children}.rs` | n4 | surface section 8, with S5 (a) |
| `native_worker/mod.rs`, `native_worker/subagent_gate.rs` (new), `native_worker/subagent_probe.rs` (new) | n5 | surface sections 3 and 4, with S3 |
| `native_worker/admission.rs`, `admission_brief.rs`, `admission_unit.rs` (new), `admission_unit_tests.rs` (new) | n5 | native-lane surface |
| `tokens/mod.rs`, `tokens/children.rs` (new) | n5 | surface section 5, with S3 |
| `commands/subagents/mod.rs`, `commands/subagents/probe.rs` (new), `commands/subagents/wait/mod.rs` | n5 | `Probe` entry; `watch --queue` (claude-units surface section 5) |
| `commands/subagents/native_view.rs` | n5 | surface section 11 status lines |
| `user_config/**`, `commands/status/web/config_api/**` tests, `web/src/api/fixtures/config.json`, `web/src/components/settings-model.test.ts` | n6 | SK7: six keys, in the new `user_config/keys_ceilings.rs` and `user_config/native.rs`; `ceilings.check_commands` stays the last key |

## Contract files the skeleton declares

After the earlier plan of the program that proves contracts red in a checkout of the stage's base, a contract file must be compiled at that base: its module line and the file itself exist before the stage starts. A foundation step of the stage's own main agent comes too late. So the two skeleton stages declare every contract file of the stages that follow: the worker named in the row adds, in the file of the third column, `#[cfg(test)]` and `mod <name>;`, and creates the contract file holding one doc line (`//! Contracts of stage <stage>; written by its contract writer.`). The worker owns that parent file for this line even where its other edits there are none. No module line carries `#[path]`: loom refuses a contract module declared that way, because it derives the module chain from the file path. So the declaring file of each row is the module that holds the contract file's directory. The four files directly under `units/` are declared by `units/mod.rs`; the main agent creates them and writes their lines with the module root. The stage's contract writer fills the file; no worker of any stage edits it. Where a surface brief of a stage tells that stage's main agent to write a contract module line, this table replaces that step.

| Stage | Contract file | Declared in | Worker |
| --- | --- | --- | --- |
| `admission` | `loom/src/units/admission/contract_tests.rs` | `loom/src/units/admission.rs` | k2 |
| `admission` | `loom/src/units/place/contract_tests.rs` | `loom/src/units/place.rs` | k3 |
| `admission` | `loom/src/quota/pressure/contract_tests.rs` | `loom/src/quota/pressure.rs` | k2 |
| `admission` | `loom/src/plan_stats/wait_contract_tests.rs` | `loom/src/plan_stats/mod.rs` | k6 |
| `admission` | `loom/src/commands/config/ceilings_contract_tests.rs` | `loom/src/commands/config/mod.rs` | n6 |
| `admission` | `loom/src/commands/config/tui/tests/ceilings.rs` | `loom/src/commands/config/tui/tests.rs` | n6 |
| `admission` | `loom/src/commands/status/web/config_api/ceilings_contract_tests.rs` | `loom/src/commands/status/web/config_api.rs` | n6 |
| `throttle-signals` | `loom/src/units/throttle_contract_tests.rs` | `loom/src/units/mod.rs` | k1 |
| `throttle-signals` | `loom/src/native_worker/machine/throttle_contract_tests.rs` | `loom/src/native_worker/machine/mod.rs` | n4 |
| `throttle-signals` | `loom/src/native_worker/acp/throttle_contract_tests.rs` | `loom/src/native_worker/acp/mod.rs` | n4 |
| `claude-units` | `loom/src/commands/hook/unit_claim_contract_tests.rs` | `loom/src/commands/hook/mod.rs` | k6 |
| `claude-units` | `loom/src/commands/hook/idle_stop_units_contract_tests.rs` | `loom/src/commands/hook/mod.rs` | k6 |
| `claude-units` | `loom/src/units/bind_contract_tests.rs` | `loom/src/units/mod.rs` | k1 |
| `claude-units` | `loom/src/units/watch_contract_tests.rs` | `loom/src/units/mod.rs` | k1 |
| `claude-units` | `loom/tests/integration/hooks_spawn_guard_units_contract_tests.rs` | `loom/tests/integration/mod.rs` | k6 |
| `native-lane` | `loom/src/native_worker/unit_admission_contract_tests.rs` | `loom/src/native_worker/mod.rs` | n5 |
| `native-lane` | `loom/src/hooks/guard/relay/control_subagents/fix_request_contract_tests.rs` | `loom/src/hooks/guard/relay/control_subagents/mod.rs` | n5 |
| `dispatch` | `loom/src/units/decide/ladder_contract_tests.rs` | `loom/src/units/decide.rs` | k4 |
| `dispatch` | `loom/src/units/request_contract_tests.rs` | `loom/src/units/mod.rs` | k1 |
| `dispatch` | `loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs` | `loom/src/orchestrator/core/unit_dispatch.rs` | k5 |
| `dispatch` | `loom/src/host_verify/submit_quiet_units_contract_tests.rs` | `loom/src/host_verify/mod.rs` | k1 |
| `dispatch` | `loom/src/commands/verify/units_contract_tests.rs` | `loom/src/commands/verify.rs` | k1 |
| `native-subagents` | `loom/src/native_worker/boundary/launch_switch_contract_tests.rs` | `loom/src/native_worker/boundary/mod.rs` | n4 |
| `native-subagents` | `loom/src/native_worker/acp/wire_contract_tests.rs` | `loom/src/native_worker/acp/mod.rs` | n4 |
| `native-subagents` | `loom/src/native_worker/acp/children_contract_tests.rs` | `loom/src/native_worker/acp/mod.rs` | n4 |
| `native-subagents` | `loom/src/native_worker/machine/children_contract_tests.rs` | `loom/src/native_worker/machine/mod.rs` | n4 |
| `native-subagents` | `loom/src/native_worker/subagent_gate_contract_tests.rs` | `loom/src/native_worker/mod.rs` | n5 |
| `native-subagents` | `loom/src/native_worker/subagent_probe_contract_tests.rs` | `loom/src/native_worker/mod.rs` | n5 |
| `native-subagents` | `loom/src/native_worker/index_children_contract_tests.rs` | `loom/src/native_worker/mod.rs` | n5 |
| `native-subagent-tokens` | `loom/src/tokens/discover_children_contract_tests.rs` | `loom/src/tokens/mod.rs` | n5 |
| `native-subagent-tokens` | `loom/src/commands/usage/codex_scope_children_contract_tests.rs` | `loom/src/commands/usage/mod.rs` | n5 |
| `doctrine` | `loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs` | `loom/src/orchestrator/signals/mod.rs` | k6 |

The contract file `loom/tests/queue_watch_contracts.rs` of stage `claude-units` is a test target of its own: it has no parent and no module line, so no skeleton worker creates it.

A parent file that has another name at the stage base (a module that became a directory, a test root that moved) is the one `rg` finds for the neighbouring modules; the worker reports the name.

## Requests of the surfaces this list does not merge

- The admission surface's `PlaceInput`, `ProviderView`, `PlaceView` derive `PartialEq` over `&Implementers` (which derives `PartialEq, Eq` at 62beb743c): no change.
- The dispatch surface's `UnitPorts::admit_unit` over `UnitStart`: replaced by the port over `NativeStart` (S5 b).
- The native-subagents surface's call sites passing `crate::units::throttle::classify_text`: replaced by S5 (a).
- The claude-units surface's `validate_unit_id`: replaced by `is_unit_id` (S1).
- The native-lane surface's line in `admit_unit` step 7 (`launch_decision`) is stage `native-lane`'s, not the skeleton's.
- The native-subagents surface's `stage_executor.rs` line `native_subagents: state_lines(&licensed)` is stage `dispatch`'s (worker w6); the skeleton writes `native_subagents: Vec::new()`.

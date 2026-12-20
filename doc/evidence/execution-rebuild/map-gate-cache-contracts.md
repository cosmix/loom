# Gate redesign: code map for areas 1 to 3

- Question: Where in the tree do the criteria runner, the host-job environment, the pass cache and the contract freeze live, and how large are the files involved?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

Everything below was read from the tree. Items marked (inferred) were not read directly.

**Size cap.** The cap is 400 lines per production file. `loom/maintainability-baseline.txt` has 49 lines, all `function` entries in test files, and no `file` entries. So no production file is over the cap. Two files sit exactly at 400, and any growth in either needs an extraction first:

- `loom/src/verify/criteria/confine.rs`
- `loom/src/host_verify/child_kept.rs`

**Files at 370 lines or more** (production only):

| Lines | File |
|---|---|
| 398 | `host_verify/freeze.rs` |
| 394 | `host_verify/wait.rs` |
| 392 | `host_verify/wait_report.rs` |
| 374 | `host_verify/child.rs` |
| 372 | `host_verify/runner.rs`, `commands/verify_timing.rs` |
| 398 | `stage_service/contracts.rs` |
| 394 | `stage_service/dispute.rs` |
| 392 | `stage_service/control_block.rs` |
| 388 | `verify/contracts/collection/rust/chain.rs`, `process/sandbox_probe.rs` |
| 385 | `verify/contracts/store.rs`, `orchestrator/signals/contract.rs` |
| 383 | `verify/contracts/completion.rs` |
| 377 | `verify/contracts/choices_validate.rs` |
| 374 | `verify/contracts/collection/rust/targets.rs` |
| 371 | `verify/contracts/freeze.rs` |

Files at 340 to 369 will trip the cap with small edits:

- `host_verify/kept.rs` 358
- `host_verify/verdict_complete.rs` 356
- `verify/integrity/moves.rs` 357
- `verify/contracts/format_gate.rs` 352
- `verify/contracts/refusal.rs` 366
- `verify/criteria/confine_seatbelt.rs` 350
- `host_verify/apply.rs` 349
- `host_verify/child_complete.rs` 343
- `commands/verify.rs` 339
- `verify/criteria/runner.rs` 336
- `host_verify/submit.rs` 332
- `host_verify/child_contracts.rs` 330

## Area 1: criteria runner and host-job environment

The confinement code is in `loom/src/os_confine/**`, not only under `verify/criteria`. The job lifecycle is in `loom/src/host_verify/**`.

| File (lines) | Role and key symbols |
|---|---|
| `host_verify/mod.rs` (309) | Shared records: `JobKind {Check, Complete, Freeze, VerdictComplete}`, `JobState`, `JobRecord`, `RunOrigin {Ran, Cached, Kept}`, `CriterionOutcome`, `JobResult` |
| `host_verify/submit.rs` (332) | `submit`, `submit_contracts`, `submit_at_base`, `cancel`, `cancel_if_id`, `Submission {Queued, Joined, Waiting, Superseded, Refused}` |
| `host_verify/submit_coverage.rs` (88) | `covers`, `waits_behind`, `widen` |
| `host_verify/pending.rs` (69) | Waiting slot: `live_locked`, `promote`, `cancel_locked` |
| `host_verify/store.rs` (333), `store/slots.rs` (104), `store/groups.rs` (293), plus `store/{order,retention,live_log,kept}.rs`, `store_fs.rs` (145) | `current.json`, `pending.json`, job copy, `lock_stage`, `kept.json` I/O |
| `host_verify/runner.rs` (372) | `HostJobRunner::{tick,start_queued,start}`, `DEFAULT_SLOTS = 2`, `job_deadline_secs`, `budget_for_job` |
| `host_verify/spawn.rs` (147), `signals.rs` (124) | Spawns the `loom stage verify-host` child; `is_session_variable` strips session variables |
| `host_verify/child.rs` (374) | `run_job`, `check`, `run_check`, `acceptance_config`, `completion_config`, `JobTree` |
| `host_verify/child_{base,contracts,complete,kept,policy,progress,watchdog}.rs` | Per-kind runs |
| `host_verify/wait.rs` (394), `wait_report.rs` (392), `wait_state.rs` (211) | Session-side wait: `wait_or_request`, `WaitSite`, `WaitOutcome` |
| `host_verify/apply*.rs` (apply 349), `digest.rs` (236) | Daemon application of an ended job; `tree_digest` |
| `verify/criteria/runner.rs` (336) | `run_acceptance_with_config`, `prepare_criterion`, `run_with_cache` |
| `verify/criteria/{criterion_eval,executor,executor_capture,result,runner_results}.rs` | Evaluation, spawn, capture |
| `verify/criteria/runner_digests.rs` (149) | `RunSetting`; per-criterion contract and execution digests |
| `verify/criteria/config.rs` (256) | `CriteriaConfig`, `DEFAULT_COMMAND_TIMEOUT = 300 s` |
| `verify/criteria/confine.rs` (400), `confine_host.rs` (309), `confine_seatbelt.rs` (350), `confine_levels.rs` (62) | `spawn_confined`, `prepare_reading_journals`, `apply_confined_environment`, `stage_network`, `NetworkAccess {Denied, Loopback, Provision}` |
| `verify/criteria/confine_{git,protected,policy,paths,spec}.rs`, `escapees.rs` (226), `process_table.rs` (158) | Boundary details, process-tree cleanup |
| `process/environment.rs` (294) | `STAGE_HOST_ENV_ALLOWLIST`, `apply_stage_environment[_from]` |
| `os_confine/{scratch,roots,bwrap,env,seatbelt}.rs` (315, 223, 83, 13, 98) | `CargoScratch`, `fixed_tool_env`, bwrap wrapper |
| `stage_cache/environment.rs` | `StageCache::environment` (cache variables) |

**Submit, queue, run, record.**

- `loom check` runs `commands/verify_relay.rs::request_or_wait`, which calls `wait::wait_or_request`. That emits a relay request.
- The daemon drains it in `orchestrator/core/inbox_drain/check.rs`, which calls `submit*`.
- The runner starts queued jobs in `queued_records` order while fewer than 2 are running. That limit is daemon-wide.
- The child writes `result.json`. The daemon applies it in `apply.rs`.
- `orchestrator/core/host_jobs.rs:172` calls `history::record_ended`.

**Jobs per stage.** There is one current slot (`current.json`) and one waiting slot (`pending.json`). The rules in `submit_selection` are:

- A request that `covers` the current job joins it.
- A check never cancels a Complete or Freeze job; it is refused with `CHECK_BEHIND_RUN`.
- A check from the same session and tree as a live check waits in the pending slot.
- Anything else cancels the current job ("superseded").
- Contracts and at-base checks are never covered and never cover another request.

**Criteria loop.** `runner.rs:43-51` is sequential: `for (index, criterion) in selected.filter(selects)` calls `run_criterion` and then `observer.notify`. Each criterion goes through `run_with_cache`: prepare, `is_cacheable`, `ExecutionIdentity`, fingerprint, lookup, execute.

**Environment** (host job, Linux):

- `confine.rs:351-378`, `apply_confined_environment`, calls `apply_stage_environment`, which does `command.env_clear()` and re-adds only names in the 60-line `STAGE_HOST_ENV_ALLOWLIST` (`process/environment.rs:47-115`).
  - The list includes `HOME`, `PATH`, `CARGO_HOME`, `RUSTUP_HOME`, `TMPDIR`, `SCCACHE_*`, `LANG`, `TERM*`, proxies and `SSL_CERT_*`.
  - `SSH_AUTH_SOCK` is deliberately withheld (lines 111-114).
  - `drop_credentialed_proxies` runs next. Then `PATH` is prefixed with the loom binary directory, and `LOOM_BIN` is set.
- `HOME` is the host's real `HOME`, passed through. Nothing sets it.
- `confine_host.rs:174-193`, `apply_environment`, sets:
  - `CargoScratch::apply_environment`: `CARGO_HOME`, `XDG_CACHE_HOME=<scratch>/cache`, `UV_CACHE_DIR`, `BUN_INSTALL_CACHE_DIR` (`os_confine/scratch.rs:187-195`).
  - Stage cache variables via `cache.environment(Consumer::HostJob, ...)`.
  - `env::fixed_tool_env(tmp)` (`os_confine/env.rs:6-13`): `GIT_CONFIG_GLOBAL=/dev/null`, `TMPDIR`, `TMP`, `TEMP`. On Linux `tmp` is `/tmp` (a private bwrap tmpfs). Elsewhere it is the scratch directory.
- Working directory: `.current_dir(cwd)`, with `stdin` null and piped output (`confine_host.rs:151-158`).
- Network: `bwrap::base` uses `--unshare-all`, and `--share-net` is added only for `Provision`. `stage_network` gives `Loopback` or `Denied`, and Loopback is rendered only under Seatbelt.
- Umask: no `umask` call exists anywhere in `verify/criteria`, `host_verify` or `process` (rg, no hits). The child inherits the daemon's umask (inferred).

**Mapping of `loom check` and related commands to job kinds.**

| Command | Job |
|---|---|
| `loom check <s>` | `Check`, `criteria = None`; also runs goal-backward, contracts if frozen, and the integrity gate (`child.rs:run_check`) |
| `--criterion n` | `Check` with `criteria = Some`; skips goal-backward, contracts and integrity |
| `--contracts`, `--replacement` | `Check` with `contracts = true`; replacements go to `replacements.json`; `child_contracts::run` or `trial` |
| `--at-base` | `Check` with `at_base = true`; `child_base::run` |
| `--static` | No host job: `verify_static::run` runs locally and `verify_relay::run` returns early |
| Contract freeze | `JobKind::Freeze` from `commands/stage/contracts.rs:146` and `stage_service/contracts.rs:100`; `freeze::run_freeze_job` |
| `loom stage complete` | `JobKind::Complete` from `commands/stage/complete_relay.rs:103` and `inbox_drain/complete.rs:52`; `child_complete::run` |
| Held stage after a verdict | `JobKind::VerdictComplete` from the daemon (`verdict_complete.rs`) |

**Tests pinning area 1.**

- Unit modules: `host_verify/tests_*.rs`, `tests_submit*`, `tests_runner*`, `tests_child*`, `tests_wait*`, `submit_cache_tests`, `verify/criteria/tests/*`, `confine_*_tests`, `environment_contract_tests`, `process/environment.rs` inline tests, `os_confine/contract_tests`.
- Integration targets: `host_verification_contracts`, `host_verification_e2e`, `daemon_completion_contracts`, `retry_bounds_contracts`, `criteria_authoring_contracts`, `gate_dedup_contracts`, `plan_environment_contracts`.

## Area 2: result reuse

**Pass cache.** The files are `cache.rs` (187), `cache_fingerprint.rs` (215), `cache_git_state.rs` (29), `cache_manifest.rs` (260), `cache_contract.rs` (304), `cache_executable.rs` (304) and `cache_ignore.rs` (153). Records live under `<work_dir>/acceptance-cache/<sha256>`.

- The key (`cache.rs:94`) is SHA-256 of `"acceptance-cache-key-v3"`, the contract digest, and the input fingerprint (`cache_fingerprint.rs:capture_with_budget`).
- The fingerprint hashes the `acceptance-cache-input-v5` tag, then in order:
  - the absolute `acceptance_dir` and `repo_root` (these differ per stage worktree);
  - the environment digest, taken from the unwrapped prepared command's env (the allowlist plus `LOOM_BIN` and `PATH`; scratch variables are not included, inferred);
  - the containment policy revision;
  - each executable's path and content;
  - a content manifest of the tree (`cache_manifest`);
  - the git state.
- **Branch name.** `cache_git_state.rs:22-28` hashes the literal text of the git admin `HEAD` file, which is `ref: refs/heads/<branch>` on a branch. Only that text is hashed, not the commit it names.
- The cache stores only certified passes (`store_pass`, `CachedCriterionPass::from_result`). `CachePolicy {Use, Refresh, Bypass}`; `LOOM_ACCEPTANCE_CACHE=0` forces Bypass.

**Kept-pass ledger.** `host_verify/kept.rs` (358), `child_kept.rs` (400), `store/kept.rs` (41), stored as `verification/<stage>/kept.json`.

- `KeptPasses { binding: KeptBinding {session_id, policy, base}, passes: {idx -> KeptPass {digest {contract, execution}, tree}}, trees }`.
- Binding to a session: `child_kept.rs:114-124` loads the stored ledger with `.filter(|s| s.binding == ledger.binding)`. A different session id, policy hash or merge base discards it.
- Only `Check` and `Complete` jobs of a plan_version 2 standard stage with `CachePolicy::Use` are eligible (`kept::eligible`).
- Callers:
  - `child.rs:check`, through `record_check_passes`;
  - `child_complete.rs`, through `run_completion_acceptance`, `run_after_acceptance` and `forget_unless_eligible`;
  - `verdict_reuse.rs`, which is referenced only in doc comments.

**History writer.** `history.rs` appends to `verification/<stage>/history.jsonl`, capped at 1 MiB. It holds labels and timings only, one line per ended Check, Complete or VerdictComplete (not contracts-only or at-base). The single caller is `orchestrator/core/host_jobs.rs:172`. `history::read` is used for plan statistics (callers not enumerated).

**Check refusals.**

- `commands/verify_timing.rs`: `REFUSED_EXIT = 3`; `refusal` and `next_step` are called only from `commands/verify_relay.rs` (around lines 195-205 and `write_next_step`).
- It refuses a check while a worker is out, a second full check once a review round is recorded, and an integration-verify full check without a clean round. `--force` overrides all of these. `--static` is never refused.
- `ORCHESTRATOR_GATE` is only a prompt string at `orchestrator/signals/cache/blocks.rs:75`, and it enforces nothing.
- `host_verify/gates.rs::refusal` wraps `daemon::check_completion_gates`. Its callers are `inbox_drain/complete.rs:43`, `verdict_complete.rs:148` and `:239`, `apply.rs:224` and `apply_binding.rs:69`.

**`loom stage complete` rerun decision.** `child_complete::verify` runs these steps in order:

1. Forget the ledger if the run is not eligible.
2. Capture the snapshot.
3. `run_static_phase`; a gap ends the run.
4. `child_kept::run_keeping`: criteria whose contract digest is unchanged are held.
5. The completion checks.
6. The last phase: `kept::must_run` reruns every held test-runner criterion, unless its execution digest is unchanged and the impact-selected tests vouch for every file changed since its pass.

Separately, the daemon's `verdict_reuse::decides` can complete a held stage from the latest passing Complete run, with no new run.

**Failing results.**

- Failures are not reused for an unchanged input. Both the pass cache and the kept ledger store passes only.
- Failures are kept in `result.json`, `history.jsonl` (labels), `impact_tests::record_observed` (dispute evidence), and `run_fingerprint::failing_fingerprint`, which is used by `churn.rs` and `wait_report.rs` to count repeat failures.
- One exception, which reuses a passing result: `verdict_reuse::run_counts` accepts a failed run when only the impact-tests check failed.
- In-memory only: `contracts::failed_builds::FailedBuilds` skips later contracts that share a failed build within one run.

**Tests.** Unit modules: `kept/tests.rs`, `tests_kept*.rs`, `kept_contract_tests`, `kept_reuse_contract_tests`, `child_kept_tests`, `verdict_reuse_tests`, `verdict_complete*_tests`, `history_contract_tests`, `tests_history`, `churn_tests`, `run_fingerprint_tests`, `verify/criteria/cache_*_tests`, `tests/cache_*`, `verify_timing_tests`, `verify_timing_iv_tests`. Integration targets: `kept_ledger_contracts`, `check_timing_contracts`, `check_timing_rule_contracts`, `gate_dedup_contracts`, `token_optimization_contracts`.

## Area 3: contracts and test integrity

| File (lines) | Role |
|---|---|
| `verify/contracts/store.rs` (385) | `FreezeRecord`, `load_freeze`, `write_freeze`, `refreeze_set`, attempts |
| `verify/contracts/store_generation.rs` (245) | Frozen-file generations |
| `verify/contracts/completion.rs` (383) | `check`, `run`, `run_contract`, `judge` |
| `verify/contracts/completion_report.rs` (73) | `ContractCheck`, `ContractVerdict`, `into_result`, `guidance` |
| `verify/contracts/drift.rs` (96) | `frozen_drift`, `drift_lines` |
| `verify/contracts/freeze.rs` (371) | `check_changes`, `judge_run`, `check_formatting` |
| `verify/contracts/trial.rs` (232), `trial_receipt.rs` (176) | Overlay trials |
| `verify/contracts/format_gate.rs` (352) | Format checks at freeze |
| `verify/contracts/{frozen_set,frozen_restore,record_view,run_dir,site,changes,refusal,choices*,failed_builds,special_walk}.rs` | Other pieces of the contract gate |
| `verify/contracts/collection/**` | Contract collection |
| `verify/review/frozen_cover.rs` | `frozen_cover` is under `review`, not `contracts` |
| `verify/integrity/{mod,statements,moves,moves_collect,lost,edits,count,gate,ratchet_diff}.rs` (185, 251, 357, 130, 21, 328, 177, 141, 39) | Test-integrity detector |
| `models/integrity.rs` | `IntegrityEvent`, `EventKind` |
| `stage_service/dispute_admission.rs` (327) | `check_filer`, `confirm`, `check_no_drift`, `check_trial` |
| `host_verify/freeze*.rs` (`freeze` 398) | Freeze job and its application |
| `host_verify/child_contracts.rs` (330) | Contracts and trial runs |
| `orchestrator/signals/contract.rs` (385) plus `contract/{choose,rules}.rs` | Contract-writer signal text |
| `testrun/**` (adapters `jest`, `vitest`, `pytest`, `cargo_test`, and others; `failed.rs`; `languages.rs`) | Runner parsing |

**What `freeze.json` records** (`store.rs:57-98`).

- Record fields: `version`, `stage_id`, `session_id`, `frozen_at`, `base`, `files: [{path, sha256}]`, `contracts`.
- Each contract entry: `id`, `adapter`, `outcome`, `exit_code`, and optional `file`, `cwd`, `test`.
- The frozen file bytes are in `contracts/files/` or `generations/`.

**Completion check against frozen hashes.**

- `completion::findings_with` loads the record and calls `drift_lines` (`frozen_drift`).
- `frozen_drift` re-hashes each recorded file with `read_bounded` and `sha256_hex`, reporting `Changed`, `Missing` or `Unreadable`. A new file matching a harness glob is not counted as drift.
- Each contract is then run through `run_contract`. The failure strings, built at `completion.rs:285-321` and rendered through `child_contracts::record_check` (`child_contracts.rs:102-125`), are:
  - `contract 'id' fails: \`cmd\``
  - `contract 'id' does not build: \`cmd\``
  - `contract 'id' ended with exit N (<runner> output not parsed): \`cmd\``
  - `contract 'id' timed out running \`cmd\``
  - `... not selected`
- These strings carry no test output and no file or line.

**`lost_statements`** (`integrity/lost.rs`).

- It looks up `languages::for_path(path)` and calls `statements_of` on both texts with `matchers(profile).assertion`. It returns the frozen statements that `unmatched` finds missing in the replacement.
- It is called only from `orchestrator/adjudication/prompt/contract_replacement.rs:108`.
- An unknown extension gives an empty list.
- Assertion regexes exist for 14 profiles (`testrun/languages.rs`): rust, go, python, javascript, java, kotlin, scala, csharp, ruby, php, swift, elixir, cpp, dart.

**Failure location.** It is not available in the parsed runner output.

- `RunSummary` holds only counts and `build_failed`.
- `TestRunnerAdapter` exposes `parse`, `failed_tests` (names only, with readers in `testrun/failed.rs` for libtest, nextest, go, pytest, vitest and jest), `unfinished_tests` and `passed_tests`.
- A repo-wide rg of `testrun` outside fixtures finds no parser of `panicked at file:line`, a Go `file_test.go:12:`, or a stack frame. File and line text exists only in recorded fixtures such as `fixtures/mocha/*.stdout`, `fixtures/pest/*.stdout` and `fixtures/jest/suite.stderr`.
- The raw `run.stdout` and `run.stderr` do reach `judge` in `ProbeRun`, but they are dropped before `ContractVerdict`.

**Tests.** Unit modules: `contracts/*_tests.rs`, `integrity/tests*.rs`, `statements_tests`, `moves_tests`, `lost_contract_tests`. Integration targets: `completion_gates_contracts`, `contract_collection_contracts`, `freeze_static_gate_contracts`, `assertion_scan_contracts`, `integrity_noise_contracts`, `writer_choices_contracts`, `refusal_adjudication_contracts`, `adjudication_e2e`, `integration` (`relay_dispute_replacement_*`).

## Proposed territories (file sets disjoint)

| Territory | Owns |
|---|---|
| A: runner and environment | `verify/criteria/**` except `cache*.rs`, `runner_digests.rs`; `process/environment.rs`; `os_confine/**`; `stage_cache/environment.rs` |
| B: job lifecycle | `host_verify/{mod,submit*,pending,runner*,store*,spawn,signals,wait*,apply*,digest,history,churn,child,child_base,child_policy,child_progress,child_watchdog,excerpt,gates}.rs`; `commands/verify.rs`, `verify_relay.rs`, `verify_selection.rs`, `verify_static.rs`; `orchestrator/core/{host_jobs,inbox_drain/*}.rs` |
| C: reuse | `verify/criteria/{cache*,runner_digests}.rs`; `host_verify/{kept,child_kept,child_complete,verdict_*,run_fingerprint}.rs`; `commands/verify_timing*.rs` |
| D: contracts and integrity | `verify/contracts/**`, `verify/integrity/**`, `verify/review/frozen_cover.rs`, `stage_service/dispute_admission.rs`, `host_verify/{freeze*,child_contracts}.rs`, `orchestrator/signals/contract*`, `testrun/**` |

Each module root or shared type has one owner:

| Shared file | Owner | Reason |
|---|---|---|
| `host_verify/mod.rs` | B | Defines the shared record types and `RunOrigin`; C and D add fields through B |
| `verify/criteria/mod.rs` | A | Re-export list; C and D request new exports |
| `verify/criteria/runner.rs` | A | Owns the loop and the `run_with_cache` call site; C owns the cache functions it calls |
| `host_verify/child.rs` | B | Hub that calls the `child_*` modules; at 374 lines, any new call there needs an extraction |
| `verify/contracts/mod.rs`, `integrity/mod.rs` | D | Module roots |
| `models/integrity.rs` | D | Event types |
| `commands/stage/complete_relay.rs`, `commands/stage/contracts*.rs` | B | Submit-side callers |
| `verify/completion/**` | not assigned | Calls `integrity::check` and `run_acceptance_with_config`; touch it only through the seams below |

Seams between territories:

| Seam | Provider to consumer |
|---|---|
| `JobRecord`, `JobKind`, `JobState`, `CriterionOutcome`, `JobResult`, `RunOrigin`, `Progress` | B to A, C, D |
| `run_acceptance_with_config`, `CriteriaConfig`, `CriterionObserver`, `CachePolicy`, `CriterionResult` | A to B, C, D (D uses it in `format_gate`, `completion` via `CriteriaProbe`) |
| `ExecutionIdentity`, `InputFingerprint`, `CriterionContract`, `lookup_pass`, `store_pass` | C to A (`runner.rs`) |
| `contract_digests`, `execution_digests` (names inferred) | A (`RunSetting`) to C (`child_kept::criterion_digests`); I put `runner_digests.rs` in C to keep them together, so A's `prepare` is the seam |
| `kept::{eligible, kept_indices, must_run, record_passes}`, `KeptRun` | C to B (`child.rs:check`) |
| `ContractCheck`, `ContractVerdict`, `completion::run`, `runs_in_full_check`, `drift_lines` | D to B (`child_contracts` is D; `child.rs` and `commands/verify*.rs` are B) |
| `ProbeRun` (stdout and stderr) and `TestRunnerAdapter::{parse, failed_tests}` | A and D (`testrun`) to D (`completion::judge`) |
| `IntegrityEvent`, `integrity::check`, `check_changes`, `lost_statements` | D to B (`child.rs:run_check`, `daemon::check_integrity_gate`) and to the adjudication prompt |
| `timing::refusal`, `next_step`, `REFUSED_EXIT` | C to B (`verify_relay.rs`) |

Where these overlap, a territory's work needs its neighbour first:

- Changing `run_with_cache` or the cache key touches A and C together.
- Adding a job kind or a `JobRecord` field touches B first and then every consumer.
- A failing-test location needs `testrun` (D) and `judge`/`ContractVerdict`/`record_check` (D and B's `child_contracts` call path); `CriterionOutcome.summary` is capped at 8 KiB by `SUMMARY_MAX_BYTES`.

Lookups used: `loom map --outline` on about 40 files, `loom map --find-all` on 8 symbols, and `loom map --impact`. The impact lookups on `verify_timing.rs` found no hits and the graph has 990 stale files, so I used rg for callers.

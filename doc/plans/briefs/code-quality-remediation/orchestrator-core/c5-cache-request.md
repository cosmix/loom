# orchestrator-core / C5: the cache policy crosses the relay as a policy, not a boolean

Tier: codex gpt-6.2-sol, effort high. Wave 2, alone: it starts after C1 returned and before the first C4 unit. Read `doc/plans/briefs/code-quality-remediation/common.md` first. Paths are relative to the `loom/` crate directory; run cargo there. No git, no `.loom/`, no tmux, no network.

## Goal

A session's request for a host job, the durable job record and the session's wait state carry one `CachePolicy` instead of the `no_cache` boolean. Today the session folds two different requests into that boolean: `loom check --no-cache` and `loom stage complete --no-cache` (refresh: run every criterion, still store verified passes) and `LOOM_ACCEPTANCE_CACHE=0` in the session's environment (bypass: neither read nor store). `child_policy::requested_cache` turns `true` into `Refresh`, so a session's bypass becomes a host job that writes the pass cache. Job reuse (`submit::covers`) and coalescing (`submit::widen`) compare or OR the same boolean, so a bypass request can also be answered by, or merged into, a refreshing job.

After this unit:

| Session asked | Policy on the wire, in the record and in the host child |
| --- | --- |
| nothing | `Use` |
| `--no-cache` | `Refresh` |
| `LOOM_ACCEPTANCE_CACHE=0` | `Bypass` |
| both | `Refresh` (an explicit `--no-cache` wins over the variable, Decision 5) |
| a merge resolver's check (any of the above) | `Bypass` |

## Files owned

`src/verify/criteria/cache.rs` (derives only), `src/relay/payload.rs`, `src/relay/payload_tests.rs`, `src/host_verify/**`, `src/commands/stage/acceptance_runner.rs`, `src/commands/stage/complete.rs` (`end_session_call` only), `src/commands/stage/complete_relay.rs`, `src/commands/verify_relay.rs` (`wait_site`, `request_or_wait`), `src/commands/verify_relay_tests.rs`, `src/commands/stage/contracts.rs`, `src/orchestrator/core/inbox_drain/**`, `src/stage_service/contracts.rs`, `src/git/cleanup/batch.rs`, and the struct and JSON literals of a job record, a host job request or a wait state in these test files (literal lines and the assertions on the renamed field only): `src/commands/hook/relay/tests.rs`, `src/commands/stage/contracts/freeze_choices_tests.rs`, `src/commands/stage/contracts/freeze_follow_tests.rs`, `src/commands/stage/merge/live_job_tests.rs`, `src/commands/stage/skip_retry_host_job_tests.rs`, `src/commands/stage/skip_retry_tests.rs`, `src/commands/stage/state_host_job_tests.rs`, `src/commands/stage/tests/complete.rs`, `src/orchestrator/adjudication/prompt/contract_replacement_tests.rs`, `src/orchestrator/core/event_handler/host_job_cancel_tests.rs`, `src/orchestrator/core/event_handler/recover_hung_latch_tests.rs`, `src/orchestrator/core/host_jobs_tests.rs`, `src/orchestrator/core/verdict_completion/tests.rs`, `src/orchestrator/monitor/hung_latch_hold_tests.rs`, `src/stage_service/contracts_choices_tests.rs`, `src/stage_service/dispute_trial_tests.rs`, `src/status/data/contract_testing_tests.rs`, `src/status/data/verdict_completion_tests.rs`, `src/verify/contracts/trial_admission_contract_tests.rs`, `src/verify/contracts/trial_receipt_tests.rs`, `tests/criteria_authoring_contracts/support.rs`, `tests/daemon_completion_contracts.rs`, `tests/daemon_completion_contracts/support.rs`, `tests/gate_dedup_contracts.rs`, `tests/host_verification_contracts.rs`, `tests/host_verification_contracts/support.rs`, `tests/host_verification_e2e.rs`, `tests/integration/relay_dispute_replacement_fixture.rs`. Run `rg -l '\bno_cache\b' src tests` first; every hit outside `src/cli/**`, `src/commands/verify_selection.rs` (`CheckArgs::no_cache`, the flag itself), `src/cli/dispatch_stage.rs` and `src/commands/clean/**` must be in this list. Report a hit that is not, and leave it.

## Read only

Frozen contract, never edit: `src/commands/stage/cache_flag_contract_tests.rs` (tests `no_cache_leaves_the_environment_alone` and `env_bypass_crosses_the_relay_as_bypass`). C1's result is on disk: `cache_policy_for`, the `cache: Option<CachePolicy>` parameters of the contract and impact runs, and `child_policy::explicit_refresh`.

## Steps

1. `verify/criteria/cache.rs`: add `serde::Serialize, serde::Deserialize` to the derives of `CachePolicy` and `#[serde(rename_all = "snake_case")]`, so the wire form is `"use"`, `"refresh"`, `"bypass"`. Change nothing else in the file.
2. `acceptance_runner.rs`: add `pub(crate) fn requested_policy(no_cache: bool, env: CachePolicy) -> CachePolicy`: `Refresh` when `no_cache`, else `env`. Callers pass `CachePolicy::from_env()`; the function reads nothing itself, so its test needs no environment write.
3. Wire and records. Replace the field `no_cache: bool` with `cache: CachePolicy` in `relay::payload::HostJobRequest` (doc comment: the policy the session asked for), `host_verify::JobRecord` (`host_verify/mod.rs`), `host_verify::submit::SubmitRequest`, `host_verify::wait::WaitSite` and `host_verify::wait_state::RequestState`. No `#[serde(alias)]`, no default and no reader for the old key: `deny_unknown_fields` refuses a payload or record that still names `no_cache` (CLAUDE.md: no compatibility code). `wait_state.rs` builds its request key with `{:?}` of the policy where it printed the boolean.
4. Session side. `complete.rs::end_session_call` sets `cache: requested_policy(no_cache, CachePolicy::from_env())` on `complete_relay::SessionCall` (its field `no_cache` becomes `cache: CachePolicy`; `complete_relay.rs` passes it on). `verify_relay.rs::wait_site` sets `cache: requested_policy(no_cache, CachePolicy::from_env())` where C1 left `no_cache || LOOM_ACCEPTANCE_CACHE == "0"`. `commands/stage/contracts.rs`, `stage_service/contracts.rs`, `git/cleanup/batch.rs`, `host_verify/store/order.rs` and `host_verify/verdict_complete.rs` write `cache: CachePolicy::Use` where they wrote `no_cache: false`.
5. Daemon side. `orchestrator/core/inbox_drain/check.rs`: `cache: if record.session_type == SessionType::Merge { CachePolicy::Bypass } else { request.cache }` (keep the comment: a resolver's job never reads or stores the pass cache, so its request must not join a job that does). `inbox_drain/complete.rs`: `cache: request.cache`. `host_verify/submit.rs`: give the private helper `fn strength(policy: CachePolicy) -> u8` (`Use` 0, `Refresh` 1, `Bypass` 2). `covers` replaces `(current.no_cache || !request.no_cache)` with `strength(current.cache) >= strength(request.cache)`: a job that reads the cache never answers a request that refused it, and a job that stores never answers a request that forbade storing. `widen` replaces `record.no_cache |= request.no_cache` with the stronger of the two policies, so a `Bypass` merged with a `Refresh` stays `Bypass`. Contracts checks and checks at the base are still never covered or widened (unchanged).
6. Host child. `child_policy.rs`: delete `requested_cache`; `check_cache_policy` returns `Bypass` for a Merge session, else `record.cache`. Rename C1's `explicit_refresh` to `explicit_policy(policy: CachePolicy) -> Option<CachePolicy>`: `None` for `Use` (the daemon environment's default applies, as today), `Some(policy)` for `Refresh` and `Bypass`; update its inline test (`Use` gives `None`, the other two pass through) and every caller. `child.rs` and `child_complete.rs` read `record.cache` where they called `requested_cache(record.no_cache)`; a completion job's acceptance run takes `record.cache` itself. The contract and impact runs of a job take `explicit_policy` of the job's own acceptance policy, so a resolver's job is `Bypass` throughout and a trial still forces `Bypass` in `probe_config`.
7. Test literals: in every file of the list, `no_cache: false` becomes `cache: CachePolicy::Use`, `no_cache: true` becomes `cache: CachePolicy::Refresh`, `"no_cache": false` becomes `"cache": "use"` and `"no_cache": true` becomes `"cache": "refresh"`; an assertion on the boolean becomes an `assert_eq!` on the policy with the same meaning (`assert!(x.no_cache)` is `assert_eq!(x.cache, CachePolicy::Refresh)`). A test named for `no_cache` keeps its name. Add the `CachePolicy` import each file needs.
8. New tests, in a new file `src/host_verify/submit_cache_tests.rs` (declared `#[cfg(test)] #[path = "submit_cache_tests.rs"] mod cache_tests;` in `submit.rs`; reuse the fixtures `tests_submit_pending.rs` uses): `a_bypass_request_is_answered_only_by_a_bypass_job` (a running `Refresh` job and a running `Use` job each leave a `Bypass` request waiting; a running `Bypass` job answers it; a `Use` request is answered by all three) and `widening_keeps_the_strongest_policy` (`Use` with `Bypass` gives `Bypass`, `Refresh` with `Bypass` gives `Bypass`, `Use` with `Refresh` gives `Refresh`). In `src/host_verify/child_policy.rs`'s inline tests: `a_merge_job_bypasses_whatever_it_asked` and `a_job_keeps_the_policy_its_session_asked` (`check_cache_policy` over a `TempDir` work dir holding a saved Merge session and a saved Stage session, for each of the three record policies). In `tests_child.rs`, beside `a_no_cache_job_runs_a_criterion_the_cache_would_answer` and with its `confinement_unavailable` guard: `a_bypass_job_runs_the_criterion_and_stores_no_pass` (seed the pass the cache would answer, run a `Bypass` check job, assert the criterion ran and the cache directory holds no record the job wrote) and `a_refresh_job_stores_the_pass_it_proved`. In `relay/payload_tests.rs`: a `HostJobRequest` with `cache: Bypass` round-trips as `"cache":"bypass"`, and a JSON object that names `no_cache` is refused.

## Traps

- `CheckArgs::no_cache` and `CompleteArgs::no_cache` are the CLI flag and keep their name; only the wire, the record and the wait state change.
- `end_session_call` and `wait_site` are the only places that read `LOOM_ACCEPTANCE_CACHE` on the session side, and they read it through `CachePolicy::from_env()`; never `std::env::set_var`.
- `covers` and `widen` run under the stage lock; change only the policy comparison.
- A job record written by an older binary names `no_cache` and no longer loads. Do not add a reader for it. Check whether `loom init` for a new plan replaces `<work dir>/verification/` and say which in your report; the plan's operator note tells the operator to run `loom clean` before the next `loom run`.
- The size ledger: run `rg -n 'host_verify|relay/payload|inbox_drain|acceptance_runner|verify_relay' maintainability-baseline.txt` and add no line inside a function that has a row.

## Done when

`rg -n '\bno_cache\b' src tests` finds only `src/cli/**`, `src/commands/verify_selection.rs`, `src/cli/dispatch_stage.rs`, `src/commands/stage/complete.rs` (the flag parameter of `complete` and `end_session_call`), `src/commands/verify.rs`, `src/commands/verify_relay.rs` (the flag parameter of `request_or_wait` and `wait_site`), the contract file, and test names; `rg -n 'requested_cache|explicit_refresh' src` finds nothing.

## Proof

The frozen contract `src/orchestrator/core/tick_state_contract_tests.rs` names `TickStates`, which a later unit creates; until then every `cargo test --lib` fails to compile. Never create, stub or alias an item outside your files. Prove your unit with:

```bash
cargo check --lib
cargo clippy --lib -- -D warnings
cargo check --test host_verification_contracts --test daemon_completion_contracts --test gate_dedup_contracts --test host_verification_e2e --test plan_lints_contracts --test writer_choices_contracts --test integration
```

The library's tests (`host_verify::`, `relay::payload`, `commands::stage::cache_flag_contract_tests`) run after the last wave; the main agent runs them. In your report say which tests were not run and why.

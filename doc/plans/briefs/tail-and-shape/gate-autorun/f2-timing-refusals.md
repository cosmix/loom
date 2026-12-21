Read doc/plans/briefs/tail-and-shape/common.md first.

# gate-autorun / f2-timing-refusals

Lane: codex terra (gpt-6.1-terra), effort high, about 20 minutes. Queued with `--after codex:f1-gate-foundation`: f1's `host_verify/submit_quiet.rs`, module `crate::host_verify::submit::quiet`, exists when you start. You write no git and nothing under `.loom/`.

## Problem

Decision C3: `loom check` in a stage session keeps one timing refusal, the one while a writing worker is out (with `--force`), and loses the rest: the refusal of a second full check once a review round is recorded (`rounds_refusal`), integration-verify's refusal before a clean round (`iv_review_refusal`) and, with it, integration-verify's refusal while a reviewer is out (`reviewer_refusal`), which exists only to hold the full check until that round. The daemon now starts the full check itself (C1) and an unchanged tree returns its recorded result (C2), so a repeated check is cheap and is never refused. Decision C2 also names `loom check --rerun`, which forces a run.

## Files you own

- loom/src/commands/verify_timing.rs
- loom/src/commands/verify_timing_tests.rs
- loom/src/commands/verify_timing_iv_tests.rs
- loom/src/commands/verify_selection.rs
- loom/src/commands/verify_relay.rs
- loom/src/commands/verify.rs
- loom/src/host_verify/tests_child_base.rs (only the field `rerun: false` in the `CheckArgs` literal of `at_base_needs_a_criterion_and_no_contracts`)
- loom/tests/check_timing_contracts.rs
- loom/tests/check_timing_rule_contracts.rs (deleted)

Read-only, never edited: loom/tests/check_timing_gate_contracts.rs (frozen by the contract session).

## Read-only context

- f1's `loom/src/host_verify/submit_quiet.rs` (module `crate::host_verify::submit::quiet`; import it from commands as `crate::host_verify::submit::quiet::tree_writers`): `pub(crate) fn tree_writers(work_dir: &Path, stage_id: &str, session_id: &str) -> TreeWriters` with `out: Vec<(String, String)>` (agent type, agent id of each writing subagent out), `native: Option<String>` (the native-unit blocker text) and `fn writing(&self) -> bool`; `pub(crate) fn workers_out(work_dir, stage_id, session_id, done: impl Fn(&StartedWorker) -> bool) -> Vec<(String, String)>`, the same function as at the stage base's `verify_timing.rs::workers_out`; `READ_ONLY_AGENT_TYPES` = reviewer, `loom-logic-prober`, `Explore`, `loom-advisor`.
- Callers of what you keep: `crate::commands::verify::unreturned_workers` is used by `commands/stage/verdict_wait/report.rs`, `commands/stage/verdict_wait/tests.rs` and `subagent_lifecycle/claude_running/contract_tests.rs`: keep its name, path, signature and behaviour (every unreturned subagent, reviewers included). `timing::refusal`, `timing::next_step` and `timing::REFUSED_EXIT` are called only from verify_relay.rs.
- `commands/verify_relay.rs::request_or_wait` and `wait_site` (the cache policy comes from `requested_policy(no_cache, CachePolicy::from_env())`); `commands/verify.rs::execute` (`cache_policy_for(args.no_cache)`).

## What to build

1. verify_timing.rs. Re-read the file first: the sibling agy plan changed its texts.
   - Delete `rounds_refusal`, `unreadable_text`, `iv_review_refusal`, `reviewer_refusal`, `outstanding_workers`, `workers_out`, `lifecycle_records`, the constant `IV_SELECTION_PASSED` and the imports only they used (`review_harvest`, `gate`, `store`, `json_lines`, `LifecycleRecord`, `HashSet`, and whatever the compiler names).
   - `refusal` keeps its signature. Body: return `None` outside `applies`, for `force`, and when `joins_pending()`; an integration-verify stage refuses only `CheckSelection::All`, a standard stage every selection except `AtBase`; the refusal is `worker_refusal(work_dir, stage_id, session_id)`.
   - `worker_refusal` reads `tree_writers(..)`: `None` unless `writing()`; the text keeps its first line, lists each `out` entry as `"\n  <type> <id>"` and the native blocker as `"\n  <text>"`, and keeps its closing sentences.
   - `unreturned_workers` stays `pub(crate)` with the same doc: `workers_out(work_dir, stage_id, session_id, worker_handed_back)` through f1's function.
   - Texts. `FULL_PASSED` becomes "Next: the gate passed on this tree. While the tree is unchanged, loom check returns this result and runs nothing. Fix review findings if any, then loom stage commit and loom stage complete, which verifies every criterion from the recorded results: a check that passed is held, one that failed or has no result runs again, and the completion checks run on the committed tree." (Stage gate-results deletes the impact gate's vouching and the kept-pass ledger, so the text names neither.) `SELECTION_PASSED` becomes "Next: selected criteria pass. Continue to the re-review, then loom stage commit and loom stage complete." and serves both stage kinds in `next_step`. `IV_FULL_PASSED` and `failed_step` do not change.
   - Rewrite the module doc to the new truth: one refusal (a writing worker of this session out, read through `host_verify::submit::quiet::tree_writers`; read-only agents never count), `--force` overrides it, `--static` and a call that joins its own pending request are never refused, then the next-step lines.
   - The file falls to about 200 lines.
2. verify_selection.rs `CheckArgs`:
   - Add after `no_cache`: `/// Run the gate again on an unchanged tree instead of returning its recorded result. Every criterion runs, as with --no-cache.` `#[arg(long = "rerun")] pub rerun: bool,`
   - `--no-cache` doc: append "It also skips the recorded result of an unchanged tree."
   - `--force` doc becomes "Override the refusal of a check while a worker this session started is out. Use it only when the named worker has returned."
   - The `check_selection` doc line "`--no-cache` and `--force` change nothing under `--static`" names `--rerun` too.
   - Add, beside `CheckArgs`: `impl CheckArgs { /// Whether this check runs every criterion under the refresh cache policy: --rerun or --no-cache. pub(crate) fn forces_run(&self) -> bool { self.no_cache || self.rerun } }`. It is the one place the two flags map to the policy.
3. verify_relay.rs `request_or_wait` call in `run`: pass `args.forces_run()` where it passes `args.no_cache`. verify.rs `execute`: `cache_policy_for(args.forces_run())`. The stage's wiring checks look for `args.forces_run()` in both files and for `self.no_cache || self.rerun` in verify_selection.rs. The one struct literal of `CheckArgs` outside verify_selection.rs is in `loom/src/host_verify/tests_child_base.rs` (`at_base_needs_a_criterion_and_no_contracts`): add `rerun: false`. The other test constructions parse flags and need nothing.
4. verify.rs keeps `pub(crate) use timing::unreturned_workers;`.

## Tests

verify_timing_tests.rs:

- Delete `a_recorded_round_refuses_a_full_check_only`, `an_unreadable_round_store_refuses_a_full_check_only`, `a_handed_back_reviewer_is_out_until_its_round_is_recorded`, `a_handed_back_reviewer_of_a_version_1_stage_is_not_out`.
- `a_scoped_round_does_not_refuse_a_full_check` becomes `a_recorded_round_does_not_refuse_a_full_check`: record an unscoped round, assert `None` for `All`.
- `force_passes_both_refusals` becomes `force_passes_the_worker_refusal` (no round).
- `completion_is_described_as_verifying_every_criterion`: drop the refusal half; keep the three line assertions.
- `a_passed_full_check_says_not_to_run_it_again` becomes `a_passed_full_check_says_the_result_is_recorded`: starts with "Next: the gate passed on this tree.", contains "runs nothing" and "loom stage complete".
- `a_passed_selection_says_not_to_run_a_full_check` becomes `a_passed_selection_continues_to_the_re_review`: starts with "Next: selected criteria pass.", contains "re-review", does not contain "Do not run".
- Add `a_logic_prober_or_explorer_out_does_not_refuse` (copy `a_reviewer_out_does_not_refuse`).
- Add `rerun_and_no_cache_each_force_a_run`: parse `CheckArgs` from flags with a copy of the `Probe` struct and the `args(flags)` helper of loom/src/commands/verify_static_tests.rs (it parses through clap); `forces_run()` is true for `["--rerun"]`, true for `["--no-cache"]`, true for both, and false for `[]` and for `["--force"]`. It rejects a mapping written as `no_cache && rerun` or one that ignores either flag.
- Remove helpers and imports nothing uses any more (`damage_round` only when `verify_timing_iv_tests.rs` no longer uses it; `load_rounds`).
verify_timing_iv_tests.rs keeps `no_other_selection_is_ever_refused`, `a_stage_the_review_gate_does_not_cover_is_refused_only_for_a_worker`, `the_next_step_after_a_full_pass_points_at_the_completion`, `a_worker_out_refuses_a_full_check_even_with_a_clean_round` (renamed `a_worker_out_refuses_a_full_check`, no round) and `force_passes_every_refusal` (only the worker case), and deletes every other test. Add `a_full_check_without_a_round_is_requested`, `a_reviewer_out_does_not_refuse_a_full_check` and `an_open_finding_does_not_refuse_a_full_check`, each asserting `None`. Delete helpers left unused.
loom/tests/check_timing_contracts.rs: delete `a_recorded_round_refuses_a_full_check_but_not_a_criterion`, `force_overrides_a_recorded_round` and `an_integration_verify_full_check_without_a_round_is_refused_before_any_ticket`; rewrite the file doc to the one refusal; keep the worker and reviewer tests. Delete loom/tests/check_timing_rule_contracts.rs: its checks are the deleted refusals, and the worker and reviewer cases it keeps are in check_timing_contracts.rs and the frozen check_timing_gate_contracts.rs.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo check --manifest-path loom/Cargo.toml --test check_timing_contracts
rustfmt --edition 2021 --check loom/src/commands/verify_timing.rs loom/src/commands/verify_timing_tests.rs loom/src/commands/verify_timing_iv_tests.rs loom/src/commands/verify_selection.rs loom/src/commands/verify_relay.rs loom/src/commands/verify.rs loom/tests/check_timing_contracts.rs
rg -n "rounds_refusal|iv_review_refusal|reviewer_refusal|IV_SELECTION_PASSED|check_timing_rule_contracts" loom/src loom/tests
```

The `rg` prints nothing. The main agent runs `cargo test --manifest-path loom/Cargo.toml --lib commands::verify::timing` and `--test check_timing_contracts` after you return.

## Traps

- The deleted tests are expected test-integrity events; the stage's INTEGRITY line names them. Change no assertion beyond those listed.
- Keep `REFUSED_EXIT = 3` and the `the_refusal_exit_code_is_not_one_the_check_uses` test.
- The sibling agy plan rewrote "native Codex workers" to "native workers" in `verify_timing_tests.rs` (`an_active_native_codex_worker_refuses`); keep what you find.
- Do not import `crate::commands` from outside `commands` or `cli`; you only import `crate::host_verify::submit::quiet` into commands, which is allowed.
- Skills, templates and signal texts that schedule `loom check` belong to the doctrine stage. Do not edit them.

## Report

Files changed with line counts; the deleted and renamed tests; each command above and its result; anything left undone.

# What a gate runs again after a fix

Question: after a gate run fails and one source file is edited to fix it, what does loom run again on the next run, and what can it answer without running anything? Read from the code at 561e89f03 on 2026-12-20 by a read-only agent. Every claim carries its path and line. Paths are relative to the repository root.

## 1. Checks run by one `loom stage complete` job

Entry is `host_verify/child_complete.rs:57-64` (`run`), then `verify()` at `:101-142`.

Standard stage, in order:

- Snapshot and HEAD check: `child_complete.rs:114-124`.
- Static phase: `run_static_phase` (`:228-254`) calls `verify/completion/static_gates.rs::run_gates` (`:71-94`). Labels: knowledge (`:78`), goal-backward if the plan has checks (`:80-81`), unwired (`:83`), duplicates (`:84`), frozen-files (`:86-87`), test-integrity (`:89-91`, skipped when `daemon_gates`). A gap stops the job before any criterion runs (`child_complete.rs:126`, `:253`).
- Acceptance: `run_completion_acceptance` (`:185-199`). Eligible jobs go to `child_kept.rs::run_keeping` (`:131-161`). Each criterion runs through `runner.rs::run_criterion`, which consults the pass cache at `runner.rs:202-226`.
- Completion checks, only if no criterion failed (`child_complete.rs:130-133`): `run_completion_checks` (`:258-277`) calls `verify/completion/mod.rs::run_checks_with` (`:123-169`). That runs knowledge (`:132-137`), goal-backward (`:138-141`, `run_goal_checks` `:171`), then `complete_verification_v2.rs::run_v2_with` (`:42-74`): contracts via `check_contracts` (`:51-53`, standard only), impact-selected tests via `run_impact_tests` (`:58-63`, standard only; `impact_tests.rs:134`). The integrity and review gates are skipped under `daemon_gates` (`:54-57`, `:67-72`). Then after-stage (`mod.rs:145-148`, `run_after_checks` `:210`), unwired (`:152-155`), duplicates (`:156-159`).
- Last kept phase: `child_kept.rs::run_last_phase` (`:198-214`), called from `child_complete.rs:165-169`.
- Store: `child_complete.rs:134-139`, `child_kept.rs::store_passes` (`:239-249`).

Integration-verify, in order: static phase as above; all criteria via `run_acceptance` (`child_complete.rs:193-195`, `child.rs:164-173`); then `run_checks_with`: knowledge, goal-backward, `reverify_reachable` (`complete_verification_v2.rs:64-66`, `:135`), after-stage, unwired, duplicates, and `aggregated.rs:15` (`mod.rs:160-167`). No contracts, no impact tests, no kept phase.

## 2. Pass cache (`verify/criteria/cache*.rs`)

- Key: `cache.rs:94-105`. SHA-256 of prefix `acceptance-cache-key-v3`, the contract digest, and the input fingerprint digest. Stored at `<work_dir>/acceptance-cache/<key>.json` (`cache.rs:167-169`).
- Contract digest: `cache_contract.rs:41-53` (command, kind, expected exit, stdout patterns, stderr-empty, timeout, confinement, zero-test flag); digest at `:110-113`.
- Input fingerprint: `cache_fingerprint.rs:82-111`. It covers the acceptance dir and repo root paths (`:98-99`), the environment digest (`:100`), containment policy (`:101`), each executable's path and content (`:103-106`), the whole-checkout manifest (`:107`, `cache_manifest.rs:73-88`), and the text of HEAD (`:108`, `cache_git_state.rs:21-28`).
- The manifest is every tracked file plus untracked non-ignored files, read from disk (`cache_manifest.rs:1-4`, `:90-109`). So editing any such file, even one the criterion never reads, changes every key. Commit identity, refs and index are not inputs (`cache_git_state.rs:2-5`).
- Unusable: any change to that manifest, HEAD text, an executable, the environment, the containment policy, or the contract (above).
- Not cached at all: commands with `$`, `~/`, `mktemp`, `http(s)://`, any word naming git, or an ignored path (`cache.rs:57-79`, `:83-91`). `Inherit` confinement (`cache_fingerprint.rs:43-45`). Memory journals (`runner.rs:249-252`). Only `CachePolicy::Use` reads (`cache.rs:37-39`, `runner.rs:216`).
- Failed results are never stored: `cache_contract.rs:222-233` returns `None` on exit mismatch or a verdict that does not certify (`:186-201`); `cache.rs:136-140` then writes nothing. A pass is stored only if the fingerprint is unchanged across the run (`runner.rs:281-287`).

## 3. Kept passes (`host_verify/kept.rs`, `child_kept.rs`)

A completion skips a criterion's command only in the last phase, and only when all of these hold:

- Eligibility: standard stage, plan_version 2, job kind Complete or Check, policy `Use` (`kept.rs:110-119`). Integration-verify is not eligible.
- Ledger binding: session id, policy hash and base equal the stored binding (`kept.rs:124-140`, `child_kept.rs:253-281`). Change set measured from the same base (`kept.rs:281-298`).
- The stored pass has an unchanged contract digest and a change set on record (`kept.rs:124-140`, `:254-259`).
- The criterion is a test-runner criterion (`child_kept.rs:302-310`, `:317-341`): exit 0, no output patterns, no `$`, backtick, braces, `~` or glob characters, no setup, and each invocation recognised by an adapter that also answers `selection_equivalent` and `selection_closed`.
- Its stored execution digest is present and equal to now. The impact gate's vouched set is conclusive (`Some`). Every path that differs between the pass's change set and now is in the vouched set (`kept.rs:206-242`).
- Checks passed (`child_kept.rs:206-209`).

Language and runner dependence: the test-runner test, the vouching, and the failing-test-name check all go through adapters. Only the cargo-test adapter implements `selection_equivalent` and `selection_closed` (`testrun/adapters/cargo_test.rs:212`, `:216`; defaults at `testrun/mod.rs:244`, `:252`). Only it implements `passed_tests` (`cargo_test.rs:208`; default `mod.rs:236`). So in the code today, skipping is effectively cargo-test only. Every other kept criterion reruns in phase two. Kept-pass code names no runner.

## 4. Scenario: job A fails criterion 3 of 6, one source file edited, job B runs

What A does (the failure is not an error, which matters):

- The ledger is removed at the start of A (`child_kept.rs:143`).
- Phase one runs criteria without a kept pass. `run_acceptance_with_config` returns `Ok` even with failures (`runner.rs:27-54`), and `run_configured` discards the result (`child.rs:220-224`). The kept criteria are held (`child_kept.rs:179-182`).
- The completion checks are skipped (`child_complete.rs:130`).
- The job still stores its passes (`child_complete.rs:134-139`, which does not look at failures). Criterion 3's pass is dropped (`kept.rs:165-177`). The other passing criteria are kept.

Job B, standard stage. Assumes no `loom check` between A and B and a changed file in the repo.

- Criterion 3: not kept, so it runs in phase one. Pass cache misses because the whole-tree key changed. It executes.
- Kept non-test-runner criteria: run again in phase two (`child_kept.rs:184-191`), each executing its command.
- Kept test-runner criteria: held to the last phase. Not run if the impact gate vouches for the changed files (`kept.rs:206-242`). Otherwise run through the runner, cache miss, executing.
- None of B's criteria is served from the pass cache, because the key changed for all of them.
- The impact-selected tests run as completion checks (`complete_verification_v2.rs:58-63`). They execute test commands but are not criteria.
- Caveat: a `loom check --criterion n` run on B's tree between A and B would store passes that B then serves from the cache (`runner.rs:216`).

Integration-verify, job B:

- No ledger: `eligible` is false (`kept.rs:110-119`). `forget_unless_eligible` does nothing for it (`child_complete.rs:176-180`).
- All six criteria run through the runner (`child_complete.rs:193-195`). Pass cache misses because the tree changed, so all six execute.
- The exception is a criterion whose exact tree already has a stored pass (for example from `loom check integration-verify --criterion n` on this tree).

## 5. Rerun of only the failed tests by name

Not found. No code path reruns a criterion's failed tests by name. Failed names are parsed per adapter (`failed_tests`: `testrun/mod.rs:230`; `cargo_test.rs:204`, `pytest.rs:157`, `go_test.rs:158`, `jest.rs:131`, `vitest.rs:132`, `cargo_nextest.rs:204`). The only consumer outside the adapters is the impact failure display field (`models/impact.rs:84`, `:105-110`, `:144`). No caller was found in `loom/src` outside `testrun/adapters`.

Nearest mechanisms:

- Impact selection: the cargo adapter builds `cargo test --lib -- --exact <names>` for impacted tests, not failed ones (`testrun/adapters/cargo_test.rs:154`).
- Passed names, used for vouching only (`cargo_test.rs:208`, `testrun/adapters/cargo_test/evidence.rs:40`).
- The `--criterion <n>` index selection, which reruns a whole criterion command (see 6).
- Contract tests run by id: not found.

## 6. `loom check` flags

Options are declared in `commands/verify_selection.rs`:

- `--criterion <index>`: repeatable, 0-based, runs only those acceptance criteria (`:35-39`). It skips goal-backward (`commands/verify.rs:167-178`). Selection built at `verify.rs:162-165`, dispatched at `:71`.
- `--contracts`: runs only the frozen contracts (`:41-44`). Dispatched at `verify.rs:57-64`, via `run_contracts_section` (`verify_selection.rs:152`).
- `--static`: runs only the tree-reading gates, with no criterion command (`:67-72`). Dispatched at `verify.rs:65-67`, to `commands/verify_static.rs` (its header says no criterion command runs there). It is refused with any other selecting flag (`verify_selection.rs:137-149`).
- Combinations are validated in `check_selection` (`verify_selection.rs:100-134`). The `CheckSelection` enum is at `:76-93`.
- `--no-cache` (`:32`) sets the cache policy used at `verify.rs:49`.

## Knowledge check

No direct contradiction with the code. Two omissions:

- `kept-pass-reuse.md:28` says a failed phase one "the job fails". The code also stores the passing criteria on that failed job (`child_complete.rs:134-139`, `child_kept.rs:179-182`), which the knowledge does not mention.
- `kept-pass-reuse.md:30` omits the knowledge check that runs before goal-backward (`verify/completion/mod.rs:132-137`) and the static phase (`static_gates.rs:78-91`).

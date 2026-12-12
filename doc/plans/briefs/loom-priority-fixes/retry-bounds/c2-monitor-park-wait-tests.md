# Brief: c2-monitor-park-wait-tests

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`. Wave C, `loom-software-engineer`. This row exists because codex runs no fixture-backed test: the code of `w1a-monitor-detection`, `w1b-park` and `w3-diagnostics-pending` is written; you write the tests that need stage files, review round files, job directories and a tick-driven scan, run them, and converge. Start after those three rows have reported. You also fix the production defects your tests expose in those rows' files (report each).

## INVARIANTS (the stage's; each test below aims at one clause)

Counted review rounds are the `counts_for_gate()` rounds harvested after `review_release_at`, never compared by round number, and `ReviewChurn.open` is the length of `store::open_among` over the same rounds, rulings and carried findings `verify/review/gate.rs` `check` reads, with no severity filter and no suggestion counted, so a stage parks only when the fourth counted round leaves one open; a park re-checks its cause on the freshly loaded stage and goes through the writer-takedown path that waits while a child is active; excerpts never read more than head plus tail bytes of a log and never split a UTF-8 character.

## Files you own

- loom/src/host_verify/tests_wait.rs
- Taken over after `w1a` and `w1b` returned (you start after them, so no two writers hold a file): loom/src/orchestrator/monitor/no_progress_scan_tests.rs and loom/src/orchestrator/core/loop_recovery/park_no_progress_tests.rs, each created and declared by its code row with one pure test; you extend them
- You may fix production code of `completion_blockers.rs`, `review_churn_watch.rs`, `park.rs`, `no_progress.rs`, `child_disposition.rs`, `wait.rs`, `wait_report.rs`, `child_complete.rs`, `child.rs`, `verify/criteria/output.rs` and `commands/stage/complete_relay.rs` when a test shows a defect; report each fix.

## Read-only

- Frozen contract file loom/tests/retry_bounds_contracts.rs; never edit it.
- Frozen by ownership: `completion_blockers_tests.rs` and `park_tests.rs` belong to `m0` (its `held: false` sweep) and are read-only to you; do not edit them.
- Fixture shapes: completion_blockers_tests.rs and park_tests.rs (copy their stage/session/checkpoint builders), `loom/src/verify/review/store_tests.rs` (writing ReviewRound files), `loom/src/host_verify/tests_complete_support.rs`.
- `park_tests.rs` pins `2 verified attempts` for blocker escalations: keep that text and test unchanged (you do not edit the file; a test of the unchanged blocker text goes in `park_no_progress_tests.rs`).

## Tests to write

1. no_progress_scan_tests.rs (scan, driven through `scan_with` with a fixed commit and `now`): a stage with `retry.failed_runs` 8 emits `CompletionBlocked` with `NoProgress` once (latched on the second scan); 7 emits nothing new; four unscoped review rounds each leaving findings open on a plan version 2 stage emit `ReviewNoProgress` with fingerprint `review-round-4` and repeat 4; the same four with the fourth resolving everything emit nothing; two scoped plus two unscoped rounds emit nothing; the same rounds with `retry.review_release_at` after round 2 emit nothing; a plan version 1 stage never emits `ReviewNoProgress`; a scoped round that resolves the last finding clears a standing cap on the next scan (the cache key moves with `next_round`); the cache does not reload when the key is unchanged (mutate the round files without changing the key and assert the cached value is returned); an unreadable checkpoint does not hide a `NoProgress` observation.
2. park_no_progress_tests.rs (copy the fixture shape of `park_tests.rs`): a `NoProgress` escalation on a stage whose `failed_runs` was released between scan and park parks nothing; one still exhausted reaches `NeedsHumanReview` with the failed-run reason text; the same for `ReviewNoProgress` (released by a moved `review_release_at`; still exhausted parks with `ReviewChurn::park_reason`); a stale session id parks nothing; an Active child defers the park (no status change); the blocker text `completion blocked ... after N verified attempts` is unchanged for a blocker escalation.
3. tests_wait.rs (job-directory fixtures): the pending report for a running job prints `running <elapsed> (queued <wait>), <n> criteria done` and keeps the running criterion's log line; a queued job prints `queued <elapsed>, not started yet`; the last-run line `The last finished <kind> run of this stage took <d>` appears when an earlier terminal record exists and not otherwise; a failed run whose acceptance log is 40 KiB ending in `ASSERT-LAST` prints the first line, `ASSERT-LAST` and `bytes omitted`; four such failures: the fourth prints only its first summary line and the log path (budget 24 KiB of excerpts); a multi-byte character at both cut points does not panic; the `Run limit:` text appears at counts 7 and 8 for a failed completion run (stage file in the fixture work dir, counts 6 prints nothing) and never for an uncounted check run; a 20 KiB check message keeps its last line in the outcome summary and is written whole to `<label>.log`; the rejected arm of `complete_relay` prints a multi-line `rejection.txt` whole when short, cut with `full text: <path>` when long, and falls back to `diagnostic_first_line` when the file is absent. The existing `1 criteria done` assertion stays.

## Rules

- `tempfile` directories only; no network; test functions under 50 lines (helpers). Include a fixture whose failing text comes from a non-cargo runner for the Run limit cases.
- Run only the scoped commands below; never the whole suite.

## Check commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::monitor:: orchestrator::core::loop_recovery:: host_verify::tests_wait verify::criteria::output commands::stage::complete_relay
cargo test --manifest-path loom/Cargo.toml --lib -- host_verify::
cargo test --manifest-path loom/Cargo.toml --test retry_bounds_contracts
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed; tests added with results; production defects found and fixed (file and what); any window between observation and park the re-check does not close; mistakes or surprises for the main agent to record with `loom memory`; anything unresolved.

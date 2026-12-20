# Why the kept-pass ledger kept nothing

- Question: why is `criteria_kept` zero in every recorded stage, and what does that imply for reusing a check result when only part of the tree changed?
- Date: 2026-12-20
- Scope: one installation. Read from the code and from the verification records of the plan that was running that day. The records themselves were not kept.
- Tree: commit e15c51f46. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (opus) while drafting the plan 2 section of `doc/plans/execution-rebuild/index.md`.
- Status: evidence, not instructions.

## Finding

Why it kept nothing, read from the code at e15c51f46 and from the running plan's `.loom/work/verification/` records on 2026-12-20:

- Only a `complete` job keeps; a `check` job only records (`child_kept.rs::record_check_passes`, `run_keeping`). A completion discards the stored ledger unless its `KeptBinding { session_id, policy, base }` equals the check's (`kept.rs::kept_indices`).
- Sessions change exactly at the tail. In `agy-worker-lane` the last check ran in one session and the two completions in two others, within 11 minutes. In `agy-boundary` the passing completion's session ran no check.
- On a passing completion a kept pass skips its run only in `kept::must_run`, and only for a test-runner criterion (`child_kept.rs::is_test_runner`). That needs an adapter answering `selection_equivalent` and `selection_closed`; only `testrun/adapters/cargo_test.rs` does, for `cargo test --lib` of one package with no path dependency and no other workspace member (`cargo_test/closed.rs`). Clippy, fmt, `--test` targets, shell, bun, go, pytest and every other runner rerun.
- The impact gate must also be conclusive and vouch for every file changed since the pass (`verify/impact_tests/reach/vouch.rs::classify`). It never vouches for prose, manifests, configuration, fixtures, a file without symbol-level graph coverage, a file with inline tests or item-level macros, or a file whose tests were served from the pass cache.
- A pass held while another criterion fails is reported as kept, but the job fails anyway. On an unchanged tree the pass cache already answers: `agy-worker-lane`'s passing completion served 32 of 34 criteria as `cached`, none as `kept`.
- Consequence for scoped reuse: impact selection can prove a criterion's inputs unchanged only for `cargo test --lib` of a single-package Cargo crate, over files with symbol-level graph coverage. For every other language and criterion kind it proves nothing, so the input set of a check cannot come from it.

## Summary

A completion keeps a pass only if the same session ran the earlier check, and sessions are replaced at the tail of a stage. Even then a kept pass skips its run only for `cargo test --lib` of a single-package crate whose changed files the impact gate vouches for. Impact selection therefore cannot prove a check's inputs unchanged for any other language or kind of check, and reuse scoped to a check needs another source for the set of files it reads.

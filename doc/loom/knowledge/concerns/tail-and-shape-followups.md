# Tail And Shape Followups

> Open gate and dispute limits

## Gate Results: Open Limits

Design: [record of results](../architecture/kept-pass-reuse.md).

- A `go test -v` criterion whose fail-fast comes from an exported `GOFLAGS` or `go env -w` prints what a finished run prints, so its failed tests are still rerun by name (`loom/src/testrun/accounting.rs`; only argv words are read by `testrun/rerun.rs::stops_early`). Closing it needs `go env GOFLAGS` read in the criterion's environment.
- A narrowed pass compares a count of tests, so a name that exists in two packages can stand in for a renamed one.
- Plain `cargo test` narrowing has no fail-fast guard: its early stop is invisible in argv, so a narrowed pass can be held for targets that never ran. The count check covers only fewer-than-names.
- `stops_early` applies the `=false` exemption to the whole word, so a multi-flag assignment ending in `=false` hides an earlier fail-fast flag.
- A narrowed Go run of a failed subtest cannot pass by name: the name count includes subtests, the executed count only top-level tests (`host_verify/child_rerun.rs`).
- Newer cargo-nextest releases may print a progress counter in `FAIL` lines, which would leave nextest never narrowing (`testrun/failed.rs`); confirm with a current recording.
- Whole reruns that cost time only: `go test` with no package argument (an `exit status 1` line between `FAIL` lines), and a vitest or pytest suite with one permanently skipped test.
- An execution identity of `None` on both sides holds a pass under `inherit` confinement or for a command the pass cache refuses (`host_verify/results.rs`).
- `RunClass::Answered` is never produced by `classify`; its arm in `plan_checks` is unreachable.
- A failed host-job cancel on `loom stage retry` is only a warning (`commands/stage/skip_retry.rs`), so the old job stays running after the record is dropped.

## Self-Starting Gate

- `submit_if_idle` checks idleness outside the stage lock and `submit` may already have superseded a job when it bails; rechecking under the submit lock would make never-supersede structural (`host_verify/submit_quiet.rs`).
- `tree_writers` has no stale-start bound: a writer that crashed without a stop or handback blocks the daemon check for good. The session has `--force`; the daemon has nothing. A max-age rule like the recently-active one for Claude starts would fix it.

## Failure Excerpt and Recorded Causes

- On timeout the causes-lookup thread is abandoned and killed at process exit, possibly while `refresh_snapshot` writes the context store; confirm those writes are atomic.
- `verify/contracts/failure_output.rs`: the cut marker lets the excerpt exceed its cap by a few bytes; four-byte test-name suffixes (`main`) matched by `contains` can use the budget before the panic section.
- `completion_report.rs::is_header` accepts any line shaped `contract '...':`, so a failure line of that form before the output label joins the span.
- `completion_output_tests.rs` has no case for two contracts in one span, a block quoting the label or a shorter fence, an unclosed fence, or the pointer and guidance when the second block is dropped.

## Disputes and Verdict Wait

- When the deadline's dispute-lock try fails, `verdict_wait/polling.rs` can still report `Resumed` without the lock, before a hand-back appended its failures; report `Busy` there.
- If a kept session's record is deleted before a completion job exists, the retirement fails every tick and the stage stays in `NeedsAdjudication` with one warning per tick (`orchestrator/core/verdict_completion.rs`). A line naming `loom stage reset` would make it visible.

## Review and Gate Tooling

- An integration-verify scoped review round whose scope names a path the stage has not changed is recorded as malformed, and that stage starts with an empty diff, so scoped dimension reviews of merged code get no finding ids.
- A skeleton stage's loud stubs (`todo!`, `NotImplementedError`) match the artifact stub patterns (`verify/goal_backward/artifacts/stubs.rs`), so a stubbed file listed in `artifacts` fails verification. Needs a plan-writer rule.
- `loom check <stage> --static` exits 1 inside a stage sandbox on test integrity alone, because the process cannot reach the daemon socket that computes change fingerprints; the daemon evaluates it at completion.

## Doctrine Wording

- `CLAUDE.md.template` and the codex/agy texts mention `gemini-4-carbon` "only on explicit request" in places that also send a failed agy unit up the ladder to carbon.
- `skills/loom-plan-writer/SKILL.md` Section 9 says "your filings" in third-person prose; `references/v2-contracts.md` Disputes bullet drops the condition that the daemon's rerun of the completion passes.
- `commands/subagents/fix_lane.rs` module doc still says native workers "write first implementations only".
- `orchestrator/signals/cache/blocks.rs` attaches "in the same message as the logic probe" to the hand-off instead of the spawn; `skills/loom-orchestration/SKILL.md` joins the review-order block and the `--static` instruction in one run-on sentence.
- The integration-verify override in `orchestrator/signals/cache.rs` still says later requests hit the pass cache; the results record decides what runs.

## Plan Shape Code

- `worker_table/tier.rs::worker_tier_counts` returns a tuple that `checks.rs` converts to `TierCounts`.
- Transitive dependency closures are recomputed per stage in `dependency_why.rs`, `shape.rs` and `structural_checks.rs`; negligible at plan sizes.

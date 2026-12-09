# Gate Pass Reuse Followups

> Open gate history, overview and guard items after the pass reuse plan

## Gate History and Statistics Suggestions

- `commands/plan/verify/dry_run_breadth.rs::suite_dir` does not normalise `..`, so a `cd ../x` spelling never matches an integration-verify suite. It only hides a warning.
- `orchestrator/core/host_jobs.rs::tick_host_jobs` runs `apply_pending` before `runner.tick()`: a held job cancelled by another process can be applied there and, with three newer job directories, pruned before it is reloaded, so its run goes unrecorded.
- Jobs cancelled by `stop_host_jobs` (daemon shutdown), interrupted by a restart or failed by `retry_runner` write no history line.
- `host_verify/history.rs::record_ended` also writes completions that ended before acceptance, with no criteria, and they count as failed gate runs; the plan decision read "jobs that ran acceptance".
- `fs/jsonl_spool.rs::append` does not check for a trailing newline, so a torn earlier write swallows the next line too. A leading newline when the last byte is not one limits the loss to the torn record.
- `fs/jsonl_spool.rs::contents` decodes the whole file as UTF-8, so one bad byte fails `history::read` and the stage's gate figures are dropped. Parsing line by line from bytes would skip only that line.

## Gate Overview Web Suggestions

- `plan-timeline.tsx::rowSummary` lowercases the gate sentence with `replace(/^Gate/, "gate")`, coupling it to `stageGateText`'s first word.
- `api/schema-gates.ts` accepts any label string. A pattern would guard the display on the web side too, at the cost of failing the whole record on an unexpected label.
- The totals tile (`plan-math.ts::gateRunsText`) always shows `0 failed`; `stageGateText` drops a zero.
- The timeline's gate tooltip fires only on the duration label (and the `skipped` label), not on the bar.

## Guard and Verdict Gaps

- **`loom stage verdict` refused with `mismatched Claude evidence: no exact SubagentStart row`** (exit 2) in two stages after every worker had handed back; the session ends its turn and the daemon applies the verdict. Not diagnosed. Same message as the open `loom subagents watch` item in [code-quality-and-hook-debt](code-quality-and-hook-debt.md#stage-practice-limits-seen-running-the-planner-plans).
- **`subagent-verify-guard` refuses a file-scoped `cargo fmt --check`.** A subagent uses `rustfmt --edition 2021 --check <leaf file>`; `rustfmt` follows `mod` children.

## Recurrences: Proposed Checks

- **Briefs listed project-wide checks as worker checks** (`typecheck`, `clippy --all-targets`), which the guard refuses, once with the formatter chained behind. Proposal: `loom plan verify` warns when a brief's worker commands include a project-wide verb.
- **The contract signal said "No scaffold edits" and the new contract files had no `mod` line** (both standard stages). The fix is the signal text: [Dispute Guards follow-ups](contract-autonomy-followups.md#dispute-guards-open-follow-ups).

## Recurrences From the Delegation and Agent Tree Run

- **Worker briefs listed project-wide checks** (`cargo fmt --check`, `cargo clippy --all-targets`), which `subagent-verify-guard` refuses. The `loom plan verify` warning proposed under [Recurrences](#recurrences-proposed-checks) covers it; the scoped forms are `rustfmt --edition 2021 <files>` and a main-agent clippy run.
- **A worker told "No git" ran `git diff --stat`.** Prose does not stop this. Proposal: a PreToolUse rule denies every `git` invocation from a subagent, read-only ones included, and names the worker's own edits as its change list.
- **A worker edited web files through an interpreter heredoc** although its brief allowed Read and Edit only ([earlier instance](../mistakes/subagent-orchestration.md)). Proposal: a PreToolUse rule refuses a subagent Bash command that feeds an interpreter a heredoc writing to tracked files, and names the Edit tool.

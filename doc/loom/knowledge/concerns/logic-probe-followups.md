# Logic Probe Followups

> Logic probe snapshot gaps, open suggestions and proposed recurrence checks

## Logic Probe: Open Reviewer Suggestions

- **IV review dimensions omit the probe.** `append_review_dimension_details`
  (`orchestrator/signals/cache/blocks.rs`) says to start every dimension in parallel, including the
  `loom check` runner, while the review gate says the probe runs first. One sentence would align them.
- **Snapshot path is stage-only.** `references/logic-probe.md` uses `$LOOM_SCRATCH_DIR/pre-probe` with no
  fallback, unlike the prober workspace.
- **Snapshot blind spots.** Content hashes miss tracked entries `sha256sum` cannot read (symlink to a
  directory, dangling symlink, gitlink), mode-only changes and index writes (a `git add` by the prober
  survives a restore); `sha256sum` escapes names with a backslash or newline, so those paths do not match
  the tar or git paths.
- **`before.sha` is unverified.** `dirty` and `dirty.tar` are checked; a truncated `before.sha` would send
  unchanged tracked files to restore rule 4 (`rm`), recoverable from `HEAD`. Candidate fix: rule 4 skips
  any path `git ls-files --error-unmatch` still knows.

## Recurrences: Proposed Checks

- **Prescribed shell commands the guards block** (an `env -u LOOM_MAIN_AGENT_PID` recipe reached the
  first real prober, after the same mistake in plan smoke commands). Proposal: a test that feeds every
  fenced `bash` block in `agents/` and `skills/` through `commit-filter` and the other PreToolUse guards.
- **`loom check` started in the background beside a reviewer.** The relay guard blocks it; if the
  reviewer's round records before the check is reissued, the timing guard then refuses the full check
  (`commands/verify_timing.rs`). Proposal: refuse a full check for a recorded round only once a full
  check has produced a result in this attempt.
- **Briefs name the plan file by its pre-run name** (`PLAN-*` while the run holds `IN_PROGRESS-PLAN-*`).
  Proposal: `loom plan verify` flags a brief that points at its own plan's `PLAN-` path.
- **Briefs list manifest-wide `cargo fmt` as worker verification**, which `subagent-verify-guard` blocks;
  workers fall back to `rustfmt --edition <edition> --check <files>`. Proposal: the same brief check flags
  a formatter or runner command the guard would refuse.

## Host Job Stderr Warning Matches Test Binary Names

A passing host job warned that stderr "contains sandbox"; the matches were test binary names such as
`plan_session_sandbox_contracts`, with no denial. Read the matching lines before treating it as one.

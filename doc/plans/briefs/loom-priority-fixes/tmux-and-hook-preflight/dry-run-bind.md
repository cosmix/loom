# Brief: dry-run-bind

> README hand-over: `README.md` is not in this stage's `files:`. Do not edit it. Where this brief names a README sentence, put the old and new text in your report instead; the plan's `knowledge-distill` stage applies every README sentence once all stages have merged.

Stage `tmux-and-hook-preflight` of `doc/plans/PLAN-loom-priority-fixes.md`; design in `stage.md` beside this file. You are a Codex worker (terra): every decision is settled below; finish inside 1500 s. Siblings `preflight-core` and `tmux-spawn` own other files.

## Rules you must follow (Codex opens no CLAUDE.md)

- No `git`, no `.loom/` path, no `loom memory` or `loom knowledge` writes.
- No placeholders, no new file, no new config key, no new dependency; no personal data or machine paths.
- `///` lines are checked with `RUSTDOCFLAGS="-D warnings"`.
- Compile and format only (commands below); do not run the whole suite.

## Problem

A stage whose tests bind a local port fails inside the macOS sandbox unless the plan sets `sandbox.network.allow_local_binding: true`. After a run the criteria runner prints a `refused bind?` note (`loom/src/verify/environment.rs`, `refused_bind_note`). `loom plan verify --dry-run` runs the same runner and sets `CriterionResult::loopback_refused`, but its classifier ignores the field, so a refused bind at the base commit shows as an ordinary red note. Make it an error finding that names the setting. Do not change the default of the setting.

## Files you own (write)

- `loom/src/commands/plan/verify/dry_run_classify.rs`
- `loom/src/commands/plan/verify/dry_run_describe.rs`
- `loom/src/commands/plan/verify/dry_run_tests.rs`
- `README.md` (one sentence)

## Read-only

- `loom/tests/dry_run_bind_contracts.rs` (frozen contract, never edit), `loom/tests/dry_run_contracts.rs`.
- `loom/src/verify/environment.rs` (`refused_bind_note`, `bind_refusal_hint`: reuse, do not edit), `loom/src/verify/criteria/runner.rs` (`refuses_loopback` sets the flag only on confined macOS with network denied), `loom/src/commands/plan/verify/dry_run.rs` (`outcome_of` compares against `DryOutcome::Failed` only: do not edit).

## Interfaces pinned

```rust
// dry_run_classify.rs, enum DryOutcome (derives Debug, Clone, PartialEq, Eq): add
/// A failed run whose output shows a refused bind on a confined macOS run without loopback;
/// the text is the note `verify::environment::refused_bind_note` builds.
RefusedBind(String),
```

## Steps

1. In `dry_run_classify.rs` change the import to `use crate::verify::environment::{environment_marker, refused_bind_note};`. In `classify_with`, directly after the `ZERO_TESTS` check and before `let failed_run = ...`, return `DryOutcome::RefusedBind(note)` when `refused_bind_note(result.loopback_refused, result.timed_out, result.exit_code, &result.stdout, &result.stderr)` is `Some(note)`. It does not consult `has_summary`: a run that reached a test count still gets the note.
2. In `severity`, add `DryOutcome::RefusedBind(_)` to the first arm with `Environment(_) | TimedOut`, returning `Some(DrySeverity::Error)` for both dependency shapes. Update the `DryOutcome` and `severity` doc comments only where they list the variants. (`DrySeverity::Warning` is dropped silently by `record()` in `dry_run.rs`; use `Error`.)
3. In `dry_run_describe.rs::describe` add `DryOutcome::RefusedBind(note) => note.clone(),`. `match` on `DryOutcome` is exhaustive in `describe` and `severity`; the compiler lists every site.
4. In `dry_run_tests.rs`: add `(DryOutcome::RefusedBind("x".into()), Some(Error), Some(Error))` to the table of `severity_follows_dependencies`; add `a_refused_bind_is_named_before_the_run` (a failing `CriterionResult` built with the helpers already in the file, then `loopback_refused = true`, `exit_code = Some(1)`, stderr `EADDRINUSE: address already in use 127.0.0.1:3000`; `classify` returns `RefusedBind` whose text contains `sandbox.network.allow_local_binding`); a test that the same output with `loopback_refused = false` is `DryOutcome::Failed`; and one that a node `EPERM` line with `loopback_refused = false` stays `Environment`. Use at least two ecosystems' output lines (bun `EADDRINUSE`, node `EADDRINUSE`/`EPERM`).
5. `README.md`, the `loom plan verify` paragraph: the sentence "It reports environment failures and timeouts as errors, an empty test selection as a note, ..." becomes true again by naming a refused bind (a failure whose output shows a refused-bind code on a confined macOS run without loopback, naming `sandbox.network.allow_local_binding`) among the errors. Change only that clause; keep every other word.

## Patterns

- `loom/src/verify/impact_tests/bind_refusal_contract_tests.rs` for realistic refused-bind output lines. Copy the text forms, not its platform gating: the dry-run classifier trusts the `loopback_refused` field.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
rustfmt --edition 2021 --check loom/src/commands/plan/verify/dry_run_classify.rs loom/src/commands/plan/verify/dry_run_describe.rs loom/src/commands/plan/verify/dry_run_tests.rs
```

## Report

Files changed; check results; anything unresolved.

# W5 guards, lane probe and web schema line

Tier: haiku, effort high. Starts after W0 returned, in parallel with W1 to W4. Two
mechanical groups with no shared file.

## Working rules

- Read doc/plans/briefs/agy-support/common.md first; it is not repeated here.
- Edit only the files under "Files you own". Never run git, never spawn subagents, never edit
  doc/loom/knowledge, never use auto-memory. Record a mistake, a surprise or a decision the
  brief left to you at once: `loom memory note "<text>"` or `loom memory decision "<text>"`.
- Format only the files you touched: `rustfmt --edition 2021 <file>...` (never a project-wide
  format command; doc/loom/knowledge/mistakes/codex-worker-briefing.md, "Briefs Named
  Project-Wide Commands the Subagent Guard Blocks, and the Wrong Edition (2026-12-02)").
- Keep every non-test file under 400 lines and every function under 50 lines;
  loom/maintainability-baseline.txt may never gain a row or a larger number.
- Run only the test commands this brief names, never the whole suite. Where the tree
  contradicts this brief, the tree wins: say so in your report.
- Contract files are frozen: never edit a file whose name ends in `contract_tests.rs` or
  `_contracts.rs` unless this brief lists it as yours. Make them pass.

## Files you own

Group A, guards:
- loom/src/hooks/guard/relay/control_subagents/grammar.rs, mod.rs (keeps the
  `#[cfg(test)] mod provider_contract_tests;` line the contract session's scaffold added; add it
  only if absent), tests.rs
- loom/src/hooks/guard/discipline/progress/subagents.rs,
  loom/src/hooks/guard/discipline/progress/tests.rs
- loom-hooks/_progress-classification.sh
- loom-hooks/tests/loom-control-subagents.sh, loom-hooks/tests/loom-relay-kinds.sh,
  loom-hooks/tests/poll-guard-subagent-waits.sh

Never touch loom-hooks/spawn-guard.sh, _spawn_policy.sh, subagent-start.sh or
_identity.sh: their `codex:` is the Claude Code plugin agent name, and the working tree
holds an uncommitted change to them.

Group B, lane probe and schema:
- loom/src/orchestrator/busy.rs, loom/src/orchestrator/busy_tests.rs
- loom/src/commands/status/web/schema_parity.rs
- web/src/api/busy-schema.ts, web/dist/** (rebuilt, never hand-edited)
- loom/src/orchestrator/scheduling_report.rs, scheduling_report_tests.rs,
  loom/src/orchestrator/scheduling_report_agy.rs (new)
- loom/src/orchestrator/core/orchestrator.rs (one field), core/stage_executor.rs
- loom/src/commands/run/checks.rs, loom/src/commands/run/mod.rs (one call),
  loom/src/context/refresh/semantic.rs (one doc line)

Read only: the frozen loom/src/hooks/guard/relay/control_subagents/provider_contract_tests.rs.

## Pinned interfaces

From W0 (already in the tree): `Implementers::includes_agy()`. From stage agy-boundary:
`crate::agy::{AgyLane { Unavailable(String), Native }, agy_lane}`.

You give:

```rust
// loom/src/orchestrator/busy.rs
pub enum BusyOp { BriefGeneration, MergeVerification, Provisioning, CodexLaneProbe, AgyLaneProbe }
// as_str: "agy-lane-probe"; ceiling: AGY_LANE_PROBE_CEILING_SECS = 120; describe: "probing the agy lane"

// loom/src/orchestrator/scheduling_report_agy.rs (copy of scheduling_report_codex.rs:1-32)
pub fn agy_lane_note<'a>(stages: impl IntoIterator<Item = &'a Stage>, lane: impl FnOnce() -> AgyLane) -> Option<String>;
pub(super) fn agy_lane_alert(report: &SchedulingReport) -> Option<Alert>;
// alert text: "Agy lane unavailable: {reason} — stages listing agy run on Claude"

// loom/src/orchestrator/scheduling_report.rs, SchedulingReport gains
#[serde(default, skip_serializing_if = "Option::is_none")]
pub agy_lane_unavailable: Option<String>,

// loom/src/commands/run/checks.rs: advisory_codex_lane_preflight is renamed
pub fn advisory_native_lane_preflight(work_dir: &Path);
```

## Tasks, group A

1. grammar.rs:164-168: `is_codex_worker` becomes `is_native_worker`, accepting `codex:` or
   `agy:` followed by an identifier; :171 label "codex:<unit-id> or agy:<unit-id>";
   :185 `--provider` accepts "codex" or "agy" (label "codex or agy"); :201-211 doc and the
   `--after` error "--after must be codex:<unit-id> or agy:<unit-id>". Every other rule
   (flags, quoting, model shape, efforts, counts, repeats) is unchanged.
2. mod.rs:45: "only the stage's main agent may start, message or cancel a native worker";
   update tests.rs:346.
3. tests.rs: update the expected texts at :213, :266 and :497 to the new labels; add the
   agy forms to `pins_the_exact_spelling_and_preserves_flags` (:52-79: an agy START, MESSAGE
   and CANCEL built like the constants at :12-14 with `--model gemini-helium --effort high`
   and `agy:parser-1`), a refused `--provider gemini`, a refused `gemini:parser-1` worker, and
   a mixed `--after codex:a --after agy:b` start (pattern `guard_allows_repeated_after`,
   :482-492).
4. progress/subagents.rs:82: `matches!(kind, "claude" | "codex" | "agy")`; add a test
   in progress/tests.rs beside the existing watch tests for an agy worker.
5. _progress-classification.sh:180 and :185: add `agy:?*` beside `codex:?*` (both
   patterns). The lines must read exactly
   `--worker=claude:?* | --worker=codex:?* | --worker=agy:?*) return 0 ;;` and
   `case "${LOOM_TOKENS[$i]}" in claude:?* | codex:?* | agy:?*) return 0 ;; esac`
   (the stage's wiring check looks for the text `codex:?* | agy:?*)`). loom-control-subagents.sh: add agy cases next to :84-99 (START, MSG, CANCEL
   with agy values, expected pinned) and a blocked `--provider gemini` case next to :140;
   loom-relay-kinds.sh:211-214: add the agy forms of status, result and watch (expected
   silent); poll-guard-subagent-waits.sh:122-137: add a watch with `--worker agy:u1` that
   is classified like the codex one. Keep bash 3.2 syntax
   (doc/loom/knowledge/mistakes/hooks-macos-and-bash32.md).

## Tasks, group B

6. busy.rs:31-80: add `AgyLaneProbe` to the enum, `as_str`, `parse`, `ceiling_secs` (new
   const beside CODEX_LANE_PROBE_CEILING_SECS) and `describe`; busy_tests.rs:9 and :53 gain
   the agy case. schema_parity.rs:138-151: add it to both the match and the list.
   web/src/api/busy-schema.ts:9: add `"agy-lane-probe"` to the enum.
7. scheduling_report_agy.rs: the two functions above with the tests of
   scheduling_report_codex.rs:34-82 rewritten for agy; declare it in scheduling_report.rs
   beside `codex` (find the `mod codex` line), re-export `agy_lane_note` next to :37, add the
   field next to :142 and `alerts.extend(agy::agy_lane_alert(&report))` next to :240.
   scheduling_report_tests.rs:26 and :133: add `agy_lane_unavailable: None` where a literal
   needs it and one test that an agy reason produces the agy alert.
8. core/orchestrator.rs:129 and :211: add `pub(super) agy_lane_note: Option<String>` beside
   `codex_lane_note`, initialised to None. core/stage_executor.rs:71-74 publishes
   `agy_lane_unavailable: self.agy_lane_note.clone()`; :115 also calls a new
   `refresh_agy_lane_note` shaped like :156-166 with `BusyOp::AgyLaneProbe`, label "agy" and
   `scheduling_report::agy_lane_note(stages, crate::agy::agy_lane)`.
9. run/checks.rs:113-133: rename to `advisory_native_lane_preflight`; it runs the Codex
   check exactly as today and then the same check for stages where `includes_agy()` with
   `crate::agy::agy_lane()` and the text "agy lane licensed for stage(s) {ids} but
   unavailable ({reason}) - agy-routed work will fall back to Claude subagents."
   (helper `agy_lane_advisory` beside `lane_advisory`; a test beside :234). Update the
   call at run/mod.rs:160 and the doc mentions at checks.rs:64 and :100 and
   context/refresh/semantic.rs:24.
10. Web bundle: `cd web && bun run format` on busy-schema.ts if format:check fails, then
    `cd web && bun run build` and leave the rebuilt web/dist in the tree
    (doc/loom/knowledge/mistakes/plan-authoring.md, "Web stages left the embedded bundle
    stale"). The stage gate never writes the bundle: it builds into a temporary directory and
    diffs it against web/dist, so a stale web/dist fails it; the main agent rebuilds and
    commits web/dist again if anything under web/ changes later.

## Traps

- doc/loom/knowledge/mistakes/plan-authoring.md, "A Wire-Type Change Breaks Parity Tests
  Across the Rust/Web Boundary": the Rust enum, the parity list and the zod enum change
  together.
- doc/loom/knowledge/mistakes/codex-worker-briefing.md, "A Bash Command Text Containing
  Both "loom" and Any "complete" Substring Gets Pinned, Even for Unrelated Commands": the
  guard pins exact command text; keep your new test commands to the subagents verbs.

## Checks

```bash
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::relay::control_subagents
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::discipline::progress
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::busy
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::scheduling_report
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::schema_parity
cargo test --manifest-path loom/Cargo.toml --lib commands::run::
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::stage_executor
cargo build --manifest-path loom/Cargo.toml
LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/loom-control-subagents.sh
LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/loom-relay-kinds.sh
LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/poll-guard-subagent-waits.sh
cd web && bun run typecheck && bun run lint && bun run format:check && bunx vitest run src/lib/daemon-line-busy src/plan/ui/busy-text
cd web && bun run build
cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh
```

## Report

Files changed, every guard text you changed (old and new), test and shell results, and
whether web/dist changed.

# agy-lane-guidance / w1-signal-renderer

Read `doc/plans/briefs/agy-support/common.md` first; this brief repeats nothing it says.

## Goal

A stage that lists agy in `implementers` gets a `## Agy Implementers` section in its signal,
rendered by the same code that renders `## Codex Implementers`. The Codex section stays byte
for byte what it is today, for every lane list and both lane states.

## Files owned

All under loom/src/orchestrator/signals/: format/codex.rs, format/codex_native.rs,
format/native_doctrine.rs (new), format/agy.rs (new), format/agy_tests.rs (new),
format/codex_golden_tests.rs (new), format/fixtures/** (new), format/mod.rs,
format/sections/semi_stable.rs, format/helpers.rs, format/sections_contract_tests.rs,
types.rs, generate.rs, generate/context.rs, parse.rs.

## Read-only

The frozen contracts `loom/src/orchestrator/signals/agy_lane_contract_tests.rs` and
`agy_doctrine_contract_tests.rs`; loom/src/orchestrator/signals/mod.rs, which holds the `#[cfg(test)] mod` lines of
those two contract files (the contract session's scaffold added them; never remove them);
`loom/src/agy*` (S1's module, merged before this stage);
`loom/src/models/stage/implementers.rs`; every test file not listed above. W2 owns
CLAUDE.md.template, the orchestration skill and the doctrine pin tests (tests_size.rs,
tests_doctrine_*.rs, tests_guidance_manifest.rs, delegation_doctrine_contract_tests.rs).

## Interfaces you use (from earlier stages)

`crate::agy::{AgyLane, agy_lane, AGY_MODEL_HELIUM, AGY_MODEL_NEON, AGY_MODEL_CARBON, AGY_MODELS,
AGY_IMPLEMENTER_EFFORT, AGY_SUBSTANTIAL_EFFORT}`, `Implementer::Agy`,
`Implementers::includes_agy()`, `crate::codex::limits::UNIT_DEADLINE_MS` (shared by both lanes).
`EmbeddedContext` derives `Debug, Clone, Default`, so `AgyLane` must implement `Debug`,
`Clone`, `PartialEq`, `Eq` and `Default` (= `Unavailable(String::new())`, as `CodexLane` does in
loom/src/codex_backend.rs). If any of these is missing, stop and report: `loom/src/agy*` is not
yours.

## Interfaces you provide (the contracts call them)

- types.rs: `EmbeddedContext` gains `pub agy_lane: crate::agy::AgyLane` after `codex_lane`, doc
  "Native agy availability from `crate::agy::agy_lane()` at context build time". Also correct the
  doc of `implementers` (it says "in preference order"): "Which agent lanes this stage may spawn
  subagents from, in the order the plan lists them; the order carries no preference."
- format/agy.rs: `pub(crate) fn format_agy_implementers_section(implementers: &Implementers,
  agy_lane: &AgyLane, codex_lane: &CodexLane) -> String` and
  `pub(crate) fn log_agy_lane_warning(stage: &Stage, lane: &AgyLane)`, re-exported from
  format/mod.rs the way the codex pair is (`pub(super) use agy::log_agy_lane_warning;`).

## Steps

### 1. Pin today's Codex text before touching it

1. Create four empty files under format/fixtures/: `codex_native_only.txt`,
   `codex_native_codex_first.txt`, `codex_native_claude_first.txt`, `codex_unavailable.txt`.
2. Add format/codex_golden_tests.rs (declared `#[cfg(test)] mod codex_golden_tests;` in
   format/mod.rs). One test per fixture compares `format_codex_implementers_section` with
   `include_str!("fixtures/<name>.txt")` for: [codex] Native; [codex, claude] Native;
   [claude, codex] Native; [codex] `Unavailable("native worker boundary is unqualified")`. Add a
   temporary `#[test] #[ignore] fn bless()` that writes each rendering to its file under
   `env!("CARGO_MANIFEST_DIR")`.
3. Run `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format::codex_golden_tests -- --ignored bless`,
   delete `bless`, run the module again: all four pass. Only now change codex.rs or
   codex_native.rs. Bless before the first edit to any file under format/: the goldens must
   hold the base rendering. The frozen contract codex-section-unchanged-for-every-list in
   agy_lane_contract_tests.rs holds the SHA-256 of the Codex section (from "## Codex
   Implementers" to the next "\n## ") at the stage base for five lane lists in both lane
   states. It also has to pass after every move: a mismatch means your refactor changed the
   Codex text, so fix the renderer and never re-bless a golden.

### 2. One renderer, two lanes

Move the lane-neutral parts of codex.rs and codex_native.rs into format/native_doctrine.rs
(`mod native_doctrine;` in format/mod.rs) behind a descriptor:

```rust
pub(super) struct NativeLane {
    /// Prose name: "Codex" or "agy".
    pub(super) name: &'static str,
    /// Bullet-label name: "CODEX" or "AGY".
    pub(super) upper: &'static str,
    /// `--provider` value and worker selector prefix: "codex" or "agy".
    pub(super) provider: &'static str,
    /// Default `--effort` in the START line.
    pub(super) effort: &'static str,
    /// Text after the lane statement; Codex forbids the plugin's rescue agent, agy has "".
    pub(super) plugin_rule: &'static str,
    pub(super) push_intro: fn(&mut String, &Implementers),
    pub(super) push_model_lines: fn(&mut String),
    pub(super) push_unit_size: fn(&mut String),
    pub(super) push_kit_and_blast: fn(&mut String),
    pub(super) push_scope_head: fn(&mut String),
}

pub(super) fn push_native_doctrine(content: &mut String, implementers: &Implementers, lane: &NativeLane);
pub(super) fn push_unavailable_fallback(content: &mut String, provider: &str, light: &str, heavy: &str, reason: &str);
```

Shared, with the lane's names substituted: the lane statement and START skeleton
(the `{{0,63}}` escape stays wherever the text goes through `format!`), the verdict bullet, CHAIN, WRITES FIRST
IMPLEMENTATIONS ONLY, WAIT plus the watch exit meanings, HARVEST, STEER OR STOP, the second
half of the sizing bullet from "At the deadline the host cancels" on, the fill and fan-out
bullets ("{provider} and Claude units may share a wave"), WRITE THE BRIEF, the BLAST RADIUS
tail from "It gets no git" on, the scope tail from "{name} takes these pieces when the stage
licenses it" on, the verification bullet, the licensed-lanes line, the bounded-exploration
paragraph and the "Regardless of the list" close. The Codex descriptor (`CODEX_LANE`) and its
provider parts stay in codex_native.rs; codex.rs keeps `format_codex_implementers_section`,
`log_codex_lane_warning`, `codex_lane_warning` and the Codex intro. Both files keep their
inline test modules unedited. The four golden tests must pass after every move.

### 3. The agy section (format/agy.rs)

`format_agy_implementers_section` pushes `## Agy Implementers

` and then:
- `AgyLane::Unavailable(reason)`: `push_unavailable_fallback(content, "agy", AGY_MODEL_HELIUM,
  AGY_MODEL_NEON, reason)`; it reads like the Codex fallback with "agy" and the two gemini
  model names. The word UNAVAILABLE, the "Reason: ..." line and both Claude fix-ladder names
  (loom-software-engineer, loom-software-developer) appear inside this section: the frozen
  contract agy-unavailable-routes-to-claude searches only the text after "## Agy
  Implementers", because other signal blocks name loom-software-engineer too.
- `AgyLane::Native` when `implementers.includes_codex()` and `codex_lane` is
  `CodexLane::Native`: the short form below, since the Codex section already carries every
  shared rule.
- `AgyLane::Native` otherwise: `push_native_doctrine` with `AGY_LANE`.

Agy provider parts, each as one push function (wrap lines near 100 columns like the Codex
text; keep every quoted command on one line):

- intro: the licensed-lanes line, then for a mixed list "This stage MIXES lanes. Choose the
  lane PER SUBAGENT, not once for the whole stage - list order means nothing and no lane is first
  or default. agy takes straightforward, well-specified pieces when its quota has room
  (gemini-helium: implementation, integration tests, boilerplate, scaffolding, simple unit tests;
  gemini-4-neon at effort medium: a substantial well-specified unit or a helium unit that failed
  once; gemini-4-carbon: only when the user or plan asks); Claude takes the rest." and for a single
  lane "agy takes this stage's straightforward, well-specified pieces: gemini-helium
  implementation, integration tests, boilerplate, scaffolding and simple unit tests; gemini-4-neon
  at effort medium a substantial well-specified unit or a helium unit that failed once;
  gemini-4-carbon only when the user or plan asks. The Claude escalation paths below were never
  implementation lanes and still apply."; then the shared bounded-exploration paragraph and close.
- model lines: "`--model gemini-helium` for implementation, integration tests, boilerplate,
  scaffolding and simple unit tests;", "`--model gemini-4-neon --effort medium` for a substantial
  well-specified unit or a helium unit that failed once;", "`--model gemini-4-carbon` only when
  the user or plan asks." (model and effort strings from the constants).
- unit size: "Each unit starts near 13,000 tokens. No per-change rates are measured for agy:
  give a gemini-4-neon unit about 4 to 6 file-sized changes and a gemini-helium unit about 12,
  as on Codex sol and terra. Use `--effort xhigh` only for a unit the plan marks as algorithmically
  hard. Keep peak context at most about 250,000 tokens and finish well inside the
  {UNIT_DEADLINE_MS} ms deadline." The "Use `--effort xhigh` only for a unit the plan marks as
  algorithmically hard" words stay exactly so; no other sentence names xhigh.
- kit and blast: "AGY ALREADY CARRIES A NAVIGATION KIT: each worker's private agy state
  directory holds loom's AGENTS.md doctrine as its rules file (`loom map --find-all`,
  `loom map --outline`, `loom map --impact` and `loom knowledge context --query` anchors); it never
  reads CLAUDE.md or doc/loom/knowledge/ - do not re-paste that guidance. Its one blind spot: the
  index reflects the branch point, so it cannot see a sibling worker's edits this session - name
  the file." and "BLAST RADIUS: a worker runs in the same boundary as a Codex worker, with a
  private agy state directory (no operator agy settings, rules or login load), and edits anything
  under the worktree without asking, except `.loom`, `.git`, `.claude`, `.codex`, `.agents` and
  `.gemini`, which are read-only.
  No Loom or Claude hook runs for its commands. agy has no command-level network isolation of its
  own: the boundary's allowlist proxy is its only network limit. " followed by the shared tail.
  Confirm the read-only entries and the proxy against S1's agy launch code (`loom map --find-all`
  on its launch function); if they differ, word the bullet after the code and report it.
- scope head: "WHAT AGY IS FOR: gemini-helium takes implementation, integration tests,
  boilerplate, scaffolding and simple unit tests; gemini-4-neon takes substantial units and failed
  helium units; gemini-4-carbon only on request. agy writes first implementations only: a failing
  test, failed criterion or review finding in code agy wrote goes to a Claude fix worker
  (`loom-software-engineer`, then the ladder), never back to agy." followed by the shared tail.

Short form (both native lanes available and licensed), in this order:
"Agy units follow every rule of the Codex Implementers section above: start, verdict, chain,
one watch per wave, harvest, steer and cancel, unit size and deadline, the shared limit of 6
running workers, first implementations only, the brief, the blast radius and verification. Only
these differ:" then bullets: the lane choice ("agy takes the pieces codex would take; choose the
lane per piece by its nature and each lane's quota. List order means nothing and no lane is first
or default."); START (`loom subagents start --provider agy --unit-id <unit-id> --brief <absolute brief path> --model <model> --effort high`,
then the three agy model lines and the xhigh sentence); SELECTOR ("agy units are
`--worker agy:<unit-id>` in watch, result, status, message and cancel; name them in the wave's
one watch. `--after` takes `codex:` and `agy:` units alike."); SIZE (the 13,000-token start
and the no-rates sentence); STATE AND RULES (the private state directory and its AGENTS.md
rules file); NETWORK (the no command-level isolation sentence). The short form never repeats
the WAIT bullet, so a signal has one "WAIT with ONE background" line.

`log_agy_lane_warning` mirrors `log_codex_lane_warning` with the text
"Warning: stage {id} lists agy in implementers but the agy lane is unavailable: {reason}; its
agy work goes to Claude" (no ": {reason}" when the reason is empty), and only when the stage
lists agy and the lane is unavailable.

### 4. Wiring

- generate/context.rs: `agy_lane: crate::agy::agy_lane(),` beside `codex_lane` in
  `build_embedded_context_with_stage` (recovery signals use the same builder).
- generate.rs, in `build_signal_context` after `log_codex_lane_warning(stage, ...)`:
  `log_agy_lane_warning(stage, &embedded_context.agy_lane);`, imported beside it.
- format/sections/semi_stable.rs, after the Codex block: `if embedded_context.implementers.includes_agy()`
  push `format_agy_implementers_section(&embedded_context.implementers, &embedded_context.agy_lane,
  &embedded_context.codex_lane)`. Gate on `includes_agy()` only, never on the lane verdict.
- `ULTRACODE_SECTION` in the same file: replace the sentence naming the Codex models with

```text
Workflow fan-out spawns CLAUDE subagents only: the native lanes (codex: gpt-6.1-terra /
gpt-6.2-sol / gpt-6.3-astra / gpt-6-luna; agy: gemini-helium / gemini-4-neon /
gemini-4-carbon) are NOT addressable from a Workflow script. On a stage licensed for
one, its work follows that lane's Implementers section's launch rules, outside the Workflow.
```

  keeping the text before and after it as is.
- parse.rs: add "Agy Implementers" after "Codex Implementers" in the known section list.
- format/helpers.rs: in `format_subagent_timeout_section` "(and for Codex workers)" becomes
  "(and for native workers)"; in `STALL_HOLDS` "a native Codex worker that has not stopped"
  becomes "a native worker that has not stopped" (the hold comes from
  `native_worker::index::stage_disposition`, which reads every unit of the stage whatever its
  provider).

### 5. Tests (format/agy_tests.rs, `#[cfg(test)] mod agy_tests;` in format/mod.rs)

The warning text with and without a reason, and no warning for a Native lane or a stage without
agy; the Unavailable form with an empty reason has no "Reason:" line; the full form's START line
carries `--effort high`; the short form holds no "WAIT with ONE background"; a signal with
`ultracode: true` names every `AGY_MODELS` entry; `build_embedded_context_with_stage` sets
`agy_lane` to `crate::agy::agy_lane()` (copy `signal_context_resolves_native_codex_lane` in
tests_cache.rs). Fixture pattern: `signal_with_implementers` in tests_cache.rs.

### 6. Re-record the section digests

`format/sections_contract_tests.rs` records length and SHA-256 per section. Its standard
context sets `ultracode: true` and a 900 s timeout, so the new Ultracode sentence and the
response-budget wording change "standard semi-stable". Re-record each row whose text changed
for those reasons only (print the actual values from the failing assertion), and report each
row you changed and why. The re-recorded standard semi-stable row must differ from the base
text only in the Ultracode sentence and the response-budget wording; the reviewer diffs the
rendered text, and the section digest of "## Codex Implementers" does not move.

## Traps

- doc/loom/knowledge/mistakes/schema-reuse-and-silent-skips.md, "A Scalar Config Field Silently
  Asserts 'Exactly One'": gate the section on the stage's list, never on a single lane value.
- doc/loom/knowledge/mistakes/plan-authoring.md, "Doctrine Surfaces Wrote Codex as the Default
  Lane": no agy text calls a lane first, preferred or default; run
  `rg -n -i 'preferred|default lane' loom/src/orchestrator/signals/format` at the end.
- doc/loom/knowledge/architecture/signal-generation.md "Signal Sections: Semi-Stable,
  Dynamic, Recitation and EmbeddedContext" describes the section order and gates; read it before
  editing semi_stable.rs.
- Keep every file under 400 lines and every function under 50 (`--test maintainability`).

## Checks

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals
cargo test --manifest-path loom/Cargo.toml --test maintainability
rustfmt --edition 2021 --check <each .rs file you changed>
```

W2 edits the doctrine files and their pin tests at the same time: a failure in tests_size,
tests_doctrine_*, tests_guidance_manifest or delegation_doctrine_contract_tests is W2's; report
it, do not fix it.

## Report

Files changed with line counts, the fixture files, each re-recorded digest row, every check's
result, and any interface from S1 that did not match this brief. Record mistakes and decisions
with `loom memory note` / `loom memory decision`; never edit doc/loom/knowledge.

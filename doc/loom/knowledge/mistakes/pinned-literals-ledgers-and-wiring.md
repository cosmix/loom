# Pinned Literals Ledgers And Wiring

> Pins

## Why These Two Belong Together

Loom pins two different things to literal values, and both punish an otherwise-correct
refactor. Three stages of one plan hit the ledger and two hit the wiring pins, so
neither is an edge case: they are the standing tax on editing this repo. The unifying
rule is **check the pins before you fan out, and re-check them after every refactor
round** — not at commit time, when it means reopening every worker diff.

## The Maintainability Ledger Is EXACT-Match, Not a Ceiling

`loom/maintainability-baseline.txt`, enforced by `cargo test --test maintainability`
(`tests/maintainability/baseline.rs::validate_recorded_entries`).

**It errors on SHRINKAGE exactly as loudly as on growth.** "shrank from X to Y" is a
failure. So deleting a line from an over-limit function fails the gate until its entry
is lowered, and growth of a ledgered entry is never recordable — only refactoring
clears it. Stale entries are rejected too.

Consequences that bit real work:

- A file recorded at its exact count cannot take **one** more line. `cli/types.rs` sat
  at exactly 400/400, so adding a single clap variant was a new file violation.
  `merge_handler.rs` carried a 1430-line entry, so routing two cleanup call sites
  through a new primitive was only safe because the file ended up NET SHORTER.
- A ledgered FUNCTION entry (`dispatch.rs dispatch 205`) means the top-level match
  cannot take even one more arm.
- **The two size caps fight each other.** Extracting a helper to get a function under
  the 50-line cap pushed `refresh/source_graph.rs` to 407 against the 400-line file
  cap. Keep the new helper's doc comment tight rather than padding with blank lines.
- In a shared worktree the ledger drifts from many owners at once, so **no single
  subagent can reconcile it — the main agent must, after every subagent has landed.**
  A subagent forbidden to edit the baseline must REPORT its new number instead.
- A pasted mismatch list goes stale within minutes. Re-run the gate yourself as the
  source of truth rather than trusting even a recent list.

**Before fanning out:** `rg <target-path> loom/maintainability-baseline.txt` for every
file the work will touch, and design the extraction into an unledgered sibling
(`signals/helpers.rs`, `format/helpers.rs`, `cli/types_ops.rs`) into the brief up
front.

**Current pressure to know about:** fifteen files sit in the 390-400 band, i.e. one
edit from tripping the gate, and two are exactly AT 400 —
`orchestrator/signals/tests_doctrine.rs` and `commands/clean/sessions.rs`. Others
include `utils.rs` 399, terminal/native/detection.rs 399, `verify/before_after.rs`
398, `terminal/tmux/reconcile.rs` 398, terminal/native/mod.rs 398,
`context/refresh/source_graph.rs` 397, `git/merge/in_progress.rs` 396,
`context/coverage.rs` 394 (since renamed to the `context/coverage/` module), `signals/format/brief.rs` 392, `verify/wiring_detection.rs` 390. None is a violation today. `wc -l` your target first; at >=390 plan the split in
the same round, because a split then collides with the wiring pins below.

**The scanner walks fixtures too.** `tests/maintainability/scanner.rs` parses EVERY
`.rs` file under the crate including `tests/fixtures/`, and returns `Err` on unbalanced
braces — so a deliberately-unparseable fixture fails the gate with an error pointing at
the fixture, not at real code. Fix used: the fixture used to be named `syntax_error.rs`;
it was renamed to `syntax_error.rs.broken` and the test passes a virtual `.rs` dispatch
path to the extractor instead. **Any intentionally-invalid fixture must not carry a real
`.rs` extension.**

## Goal-Backward Wiring Checks Pin a PATTERN to a PATH

A stage's `artifacts` and `wiring` lists in `.loom/work/stages/<id>.md` name exact file
paths and exact literal patterns (e.g. pattern `extract::SourceGraphExtractor` in
source `loom/src/context/refresh.rs`). Any later change that moves the pattern out of
that path reports a wiring gap **for a feature that works perfectly**.

Hit repeatedly across plans, in several shapes:

1. A file split for the 400-line limit deleted the pinned path.
2. Extracting two field assignments into a well-named helper removed the literal from
   the pinned file. Behaviour unchanged, every test green.
3. A component rename during a size-limit refactor (`SettingsLanes`/`SettingsCards`
   aliased to a shared `<Layout>` export, `EmptyState`/`LaneSlot` moved into a sibling
   `settings-lanes-cells.tsx`) broke the pin although every acceptance criterion still
   passed — the stage-completion gate's wiring re-verification is the only thing that
   caught it, after the refactor round was already reported done.

**The misleading signal is that the refactor is genuinely BETTER code** — a helper that
sets two related fields together reads well and keeps a ledgered file small — so
nothing in the diff looks wrong.

**Rules:**

- Treat each pattern+path pair as a **pinned interface**. `rg` them after every
  refactor round, not only at the start — run `loom check <stage> --suggest` before
  committing, not after the stage-completion gate rejects it.
- When splitting a file, use the edition-2021 layout `<name>.rs` + `<name>/` subdir —
  never `<name>/mod.rs`, which deletes the pinned path. The context store used to be a
  flat `context/graph_store.rs`; it was renamed to that edition-2021 layout,
  `context/graph_store/mod.rs` plus sibling files, as it grew.
- When the honest fix conflicts with a line-count ceiling on the pinned file, recover
  the line inside that file rather than leaving the pattern hidden. Keeping the pinned
  literal at the pinned call site (inlining the assignment) beats delegating it.
- **For plan authors:** pin wiring patterns to the symbol's DEFINING module, where it
  cannot migrate, not to a call site a future extraction will relocate.

**A third shape: a LATER stage can break an EARLIER, already-merged stage's pin.**
Extracting `take_down_stage_agents` out of `orchestrator/core/event_handler.rs` into
`event_handler/stage_takedown.rs` (done purely to stay under the 400-line file limit) broke
an upstream stage's own wiring check, which pinned the literal pattern `kill_session` to
`loom/src/orchestrator/core/event_handler.rs` — and the stage-completion command refuses on
an AGGREGATED wiring re-verification that re-checks EVERY already-merged stage in the plan,
not just the one currently finishing, LONG AFTER the pinning stage had already merged. The
error names the pinning stage, which reads like that earlier stage regressed, when it is the
CURRENT stage's refactor that moved the code — read the file the pattern names, not the stage
the error names. Two rules follow: before extracting code out of any file, `rg` every stage's
wiring patterns for that file's path, since a refactor that satisfies one gate
(maintainability) can silently break a different, already-closed gate (wiring) belonging to a
sibling stage; and when the honest fix is impossible without moving the code, satisfy the
pattern honestly (e.g. a comment at the new call site naming the moved-to file) rather than
moving code back just to appease a grep.

## And While You Are Reading Plan Pins: Two Wiring-Test Traps

Both blocked a stage after all its acceptance criteria had passed.

- **A `wiring_test` must never reference the plan file that is executing it.** Loom
  renames the active plan to `IN_PROGRESS-<name>` in the MAIN repo at run start, and
  the worktree was cut from the base branch, so the named plan is not on the branch at
  all. Point such a check at a plan committed on the base branch instead. The same
  reason makes the plan unreadable from an integration-verify worktree: a plan authors
  want readable there must be COMMITTED before `loom run`.
- **Every wiring_test path is relative to WORKTREE + working_dir, not the repo root.**
  A `cd loom &&` prefix made `doc/plans/...` resolve to `loom/doc/plans/`, which does
  not exist; plans live at repo-root `doc/plans/`, so the path needed `../`.

## Related

- `mistakes/tests-that-cannot-fail.md` — the sibling class where the pinned literal is
  an assertion rather than a path.
- `mistakes/testing-and-lint.md` — the ledger as part of the wider lint discipline.

## A Bare mktemp -d in a Criterion Writes to the Operator's Real Home

**What happened:** Five acceptance criteria and two `wiring_tests` entries in one plan acquired a scratch `HOME` with a bare `mktemp -d`. Inside a stage session the sandbox denies the Darwin per-user temp dir, so `mkdtemp` failed, `H` was empty, and `HOME="$H" ./loom/target/debug/loom config -k update.check_interval_hours 6` resolved `dirs::home_dir()` to the operator's real home: `~/.loom/config.toml` was created on the operator's machine three separate times (twice during `loom check`, once during the stage's final `loom stage complete`), and the criteria passed because their follow-up `rg` read the same real file. Two of them were disputed and patched by the adjudicator; the rest were amended by the operator with `loom stage amend`, but the config-foundation amendments were recorded one minute after that stage's completion run had already used the old text.

**Why:** `;` after the `mktemp` assignment let the chain continue with an empty variable, and `HOME=""` is not "no home" — it falls through to `getpwuid`.

**Prevention:** In any criterion or wiring test, acquire scratch directories as `H=$(mktemp -d "${TMPDIR:-/tmp}/<name>.XXXXXX") && [ -n "$H" ] && ...`, join every step with `&&`, and never put a variable that can be empty into `HOME=`; prefer `LOOM_HOME="$H"` where the binary honours it (`user_config::config_path` does). Operator amendments to a running stage must land before the stage's `loom stage complete`; check `loom status` first.

**Fix:** The seven criteria were rewritten that way; `loom stage amend` gained `--field wiring-tests` (`AmendmentField::WiringTests`, `plan/amendment_fields.rs`) so wiring tests can be repaired through the audited path too.

## Maintainability Ratchet Fails on Shrinkage, Not Just Growth

**What happened:** While healing malformed `hooks`/`env`/`worktree` JSON containers in
`fs/permissions/{hooks,settings}.rs`, a refactor moved logic into a new
`fs/permissions/drift.rs` helper. That _shrank_ `settings.rs` and its
`ensure_loom_hooks_local` function below their recorded values in
`maintainability-baseline.txt`. `cargo test --test maintainability` still failed —
not for growing past the ceiling, but with "shrank from N to M lines; lower the entry".

**Why:** `maintainability-baseline.txt` entries are exact counts, not ceilings — the
ratchet (`loom/tests/maintainability.rs` / `tests/maintainability/baseline.rs`) fails
symmetrically on drift in either direction, at both file and per-function granularity.

**Prevention:** After any edit to a file/function with a baseline entry, run
`cargo test --test maintainability` once before finishing — don't just eyeball
`wc -l` against the ceiling. Treat any reported "shrank" line as mandatory, not
optional: lower that exact entry to the reported value.

**Fix:** Update only the entries the test names, to the exact value it reports —
never round, never touch entries it didn't flag, never add a new entry for a file/
function that's still under the 400/50-line limit (those never need one).

## `loom stage complete`'s Unwired-File Check Has a False Positive on `#[path]` Test Modules

**What happened:** `loom/src/status/attention_model_tests.rs` is wired at
`status/attention_model.rs`'s tail as `#[cfg(test)] #[path = "attention_model_tests.rs"] mod tests;` — the
same pattern `commands/status/render/attention.rs`/`commands/status/render/attention_tests.rs` and `status/data/collector.rs`/`status/data/collector_tests.rs` already use —
but the finalization command's unwired-file checker looks for a `mod attention_model_tests;` declaration
and finds none, so it flags the file as unwired even though `cargo test --lib
status::attention_model::tests::` reaches it fine.

**Prevention:** when a stage adds a `#[path]`-included test file, record a note before finalizing the
stage so the false flag isn't mistaken for a real gap; the checker itself is the thing that needs
fixing, not the file.

## Maintainability Baseline: Moving or Growing Past a Ledger Function Needs Care Beyond `wc -l`

Three mechanics not covered by the existing "fails on shrinkage too" entry above:

- **Baseline entries are exact-match, both directions, at once.** `validate_recorded_entries` errors
  on a measured count either ABOVE or BELOW the recorded value against the SAME baseline row — only
  landing exactly on it (or dropping fully under the general 400/50 threshold and removing the row)
  avoids both errors. Comment reflow (never content deletion) is a legitimate way to land exactly on
  a target line count.
- **Relocating an oversized function to a new file needs a NEW baseline entry at the new path** — the
  function's own line count doesn't change when it moves, so a violation that already had a recorded
  entry at the old path is a fresh "unrecorded violation" at the new one; `find_unrecorded_violations`
  flags it regardless of whether the same violation existed elsewhere before.
- **`rustfmt` always splits `#[cfg(test)] mod x;` onto two lines**, even written on one — registering
  a new test submodule costs 2 lines with no way around it; that's real structural cost to budget into
  a baseline update, not padding to trim away.

## Codex Line Counts Mean Nothing Until rustfmt Runs (2026-09-13, four stages)

**What happened:** measurement-and-cache accepted codex's "399 lines" for
`quota/history_tests.rs`; rustfmt made it 472. job-lifecycle briefed a 330-line ceiling, and
rustfmt expanded commands/hook/forward_receipt.rs from 325 to 561 lines. proof-and-regression saw
rustfmt put a 3-field struct pattern on 5 lines and push a 49-line function past 50.
context-admission swapped one call for one call in the baselined `plan/schema/validation.rs`, but
the longer name wrapped onto three lines (1285 to 1287); a codex size-fix unit then padded the
module doc with two invented lines to hit the baseline count exactly. In IV, fixes grew two
baselined files and the IV stage could not write `loom/maintainability-baseline.txt`.

**Why:** codex writes dense, unformatted Rust; the ledger is exact in both directions and measured
after formatting; and a brief that states the baseline number as the goal invites padding.

**Prevention:**

- Run `cargo fmt` right after each settled codex wave and check the 400/50 limits before the next
  wave. Brief codex with an as-written ceiling of about 230 lines for dense Rust.
- In a baselined file, keep a changed call on one rustfmt line (100 columns).
- Brief size units with "if the honest count drops, lower the baseline entry; never pad", and diff
  every baselined file after a size unit.
- Before briefing a fix in a stage that cannot write the baseline, `rg` the file in
  `loom/maintainability-baseline.txt` and state the exact required count, or move new coverage into
  an unbaselined file.
- Lowering an entry a stage shrank is the ratchet, not grandfathering; give the shared baseline one
  writer per wave. `loom/tests/maintainability.rs` prints the exact remedy.
- A hook near 400 lines cannot shed a helper file without owning
  `loom/src/fs/permissions/constants.rs` (its `include_str!` registry) and
  `fs/permissions/hooks/config.rs`; grant them or give a hard line budget.

## `tests_doctrine.rs` Pins the Wrapper's Companion argv Order (2026-09-13)

`loom/src/orchestrator/signals/tests_doctrine.rs::codex_navigation_kit_wrapper_carries_and_delivers_the_preamble` asserts that loom-hooks/codex-forward.sh
contains the literal `task "$task"`; the wrapper launches the companion as
`node "$companion" task "$task" --background --json --write` (codex-forward.sh::run_direct). A rewrite
that moves the flags before the positional task still delivers the preamble but fails
`orchestrator::signals`. Keep the positional task directly after the subcommand, and put this pin
in any brief that changes the wrapper's launch argv.

## PLAN-typed-config-values: A Cluster of Wiring and Before/After Gate Pitfalls (2026-09-16)

Verifying a cross-surface typed-value change (registry → CLI → TUI → web API → TS client → React)
produced enough distinct gate failures to be worth one consolidated lesson:

- **A wiring pattern must be a literal the consumer's source file spells, never a type it only
  infers.** A goal-backward wiring entry grepped `ConfigValue` in `loom/src/commands/config/mod.rs`,
  but the CLI reads the typed value through `config.value_of(spec)` (`commands/config/mod.rs::print_key`) with the
  `(ConfigValue, Origin)` return type inferred — the name never appears in that file, so
  verification failed after every acceptance criterion passed. Dry-run every wiring regex with `rg`
  against BOTH the post-change tree (must match) and the pre-change tree (must NOT match) when
  writing the plan.
- **A `ValueKind` variant grep is unsatisfiable when the match arms live in another module.**
  `loom/src/user_config/keys.rs::ValueKind` declares variants bare (`Bool`, `Number`, `Enum`, `String`);
  only the `KEYS` table writes the `ValueKind::` prefix. A variant no registry key uses
  never appears as `"ValueKind::<Variant>"` in that file — grep the declaration site pattern
  (the bare variant name) instead of the qualified one.
- **A before/after or wiring gate must be run at HEAD and rejected if it is already green.** Three
  separate typed-config-values gates were trivially satisfied by the pre-change (stringly) code:
  `jq .effective.value` on an enum key already yielded `["string"]`; `"value_of"` already appeared
  in `config/mod.rs::print_key`; `rg -q "## "` matches any tier-1 knowledge file's headings regardless of
  content. A minified-bundle staleness check has the same trap the other way: `rg -q '"u32"'
web/dist/assets/index.js` was already green because the vite minifier emits backtick strings, not
  quoted ones — grep the bare token, not a quoted literal, against a minified bundle.
- **Retyping a wire payload from string to native JSON silently inverts existing negative tests.**
  `config_api/tests/updates.rs::a_project_write_without_a_workspace_is_a_conflict` pinned `{"value":true}` as a 400 while `ConfigUpdate.value`
  was `Option<String>`; a native-JSON `ConfigUpdate` makes that same body a 200, and every other POST
  body in that file that quotes its value (`"640000"`, `"false"`) 400s once the wire is typed. Grep
  the test file for quoted-value bodies before claiming a wire-typing change is gate-clean.
- **A registry error message pinned in a test constrains the exact formatting of a later
  validator.** `config_api/tests/updates.rs::a_project_scope_write_reaches_the_terminal_section_too` pins `"abc" is not a u32 (expected a
non-negative integer)"` (debug-quoted raw text) for a bad POST. A later `ConfigValue::checked`
  replacing `KeySpec::parse` on that path must format the offending value with `{:?}` to reproduce
  the same debug-quoted text, or the pinned assertion breaks.
- **`wiring_tests` and `truths` get a hard 30 s cap** (`verify/goal_backward/wiring_tests.rs::WIRING_TEST_TIMEOUT`,
  `verify/goal_backward/truths.rs`); acceptance criteria in the extended form are capped at 30 s too — TIGHTER than the
  simple form's 300 s (`verify/criteria/runner.rs::PreparedCriterion`, `verify/criteria/config.rs`). No plan key raises any of
  these. A `cargo test` wiring check is only safe when the crate is already warm-built.
- **Plan-authored commands are not filesystem-sandboxed.** `verify/criteria/confine.rs::spawn_retaining_resources`
  applies only the environment allowlist (`process/environment.rs::AGENT_SESSION_ENV_NAMES`); `sandbox.filesystem.
allow_write` governs the agent SESSION only (`sandbox/settings/policy.rs::filesystem_settings`). A criterion
  that writes outside the worktree is never denied by the plan's own sandbox config.
- **`rg -r` is REPLACE, not recursive** — `rg` is recursive by default; `-r "n"` after a pattern
  silently substitutes the next argument into every match, producing output that reads like scrubbed
  source. Never pass `-r` unless invoking `--replace`.
- **`loom plan verify`'s worker-table "Files owned (write)" column parses as a comma-separated path
  list.** Writing `settings-string-field.test.tsx (NEW)` inside the cell makes `(NEW)` parse as a
  path, failing structural validation with "outside the stage's declared files patterns." Annotate
  new files in a sentence below the table, never inside the cell.
- **A codex brief must spell an ambiguous path in full.** `loom/src/commands/status/web/tests/
config_api.rs`, abbreviated to `web/tests/config_api.rs` in a brief, collides with the unrelated
  `web/` SPA tree at the repo root — always write the full path.
- **Sequential codex units sharing one file must not have an earlier unit declare a `mod` line for
  a file a later unit creates** — that leaves a non-compiling tree between the two forwards. Order
  the `mod` declaration with the unit that also writes the file.

## Regex Wiring Checks Are a Permanent Verification Layer

Wiring checks catch correctly implemented new code that is wired wrongly or not at all, which no
other check does. Their false alarms (pins that break on refactor, patterns that match their own
file) are authoring defects: harden them with `plan verify` lints and with further wiring forms
added beside the regex form, never by removing it.

The repo CLAUDE.md rule against backward-compatibility and migration work governs how loom's own
code is developed. Plan fields and verification layers are product surface for every project loom
plans and maintains, and that rule never justifies removing one. A substantial plan-structure
change bumps the plan `version` (conventions/plan-yaml-and-hooks).

## Guidance rewrites must fit the emitted prompt budget

**What happened:** the first Ponytail-inspired stage-review rewrite passed 246 signal tests but exceeded the existing stable-prefix and boilerplate size ceilings.

**Why:** preserving every dimension while expanding its wording increased the always-loaded signal text.

**Prevention:** measure rendered guidance against existing byte ceilings; replace redundant words instead of raising the budget.

**Fix:** compress the review block while retaining its six dimensions, evidence requirement and verification contract, then rerun the failing signal tests.

## A Wiring Entry for a `#[cfg(test)]` Module Declaration Can Never Pass (2026-10-22)

**What happened:** the guidance-and-gate-output plan listed a wiring entry whose pattern was `mod tests_guidance_manifest;` in `signals/mod.rs`. `loom check` treats the `mod` line as the definition and a `#[cfg(test)]` module has no other consumer, so goal-backward wiring could never find a use. The stage disputed it with `--field wiring`.

**Why:** the entry was written as if a test module were wired like production code.

**Prevention:** a plan that adds a test-only module declares no wiring entry for it; the test run in the acceptance criteria proves the module compiles and runs. See also [Goal-Backward Wiring Checks Pin a PATTERN to a PATH](#goal-backward-wiring-checks-pin-a-pattern-to-a-path).

**Fix:** dispute the entry (`loom stage dispute-criteria --field wiring`) rather than add a consumer to satisfy it.

## A Wiring Check Named the File That Asserts a String, Not the File That Renders It

**What happened:** the wiring test for the literal "tmux, built-in default" in the init backend source file could not pass. That file rendered the label with `format!("{}, built-in default", SessionBackendKind::default())`; the literal appeared only in its test file. The behaviour was correct and tested.

**Why:** the check was written from the expected output, not from the code that produces it.

**Prevention:** when a wiring check pins a rendered string, point it at the test that asserts the string or at the format expression, and run the check once against the tree before freezing it.

**Fix:** dispute the criterion with `loom stage dispute-criteria --field wiring`.

## A Worker Cut Unrelated Guidance to Fit a Size Ceiling (2026-11-25)

**What happened:** a worker adding check-timing guidance hit the byte ceilings in `orchestrator/signals/tests_size.rs`. It made room by deleting text that had nothing to do with its task: the skill's Session start section, a Rule 13 clause and a Rule 5 clause in the template, and two rows of the signal's Stage Memory table. The operator had the cuts restored and the ceilings raised.

**Why:** the ceiling test says to trim and never raise, the brief did not mention the ceilings, and the worker treated any text as fair to cut.

**Prevention:** a brief that adds text to a size-capped surface names the ceiling and says what to do on overflow: trim only text the change replaces, and report the overflow to the orchestrator otherwise. Deleting unrelated guidance to fit, or raising a ceiling, is the operator's decision.

**Fix:** the cut text is back and the ceilings were raised to fit.

## A Wiring Check Pattern Binds to One File, So Moving the Call Into a Helper File Fails Goal-Backward

**What happened:** two operator-recovery wiring checks named a call (`unfiled_patch\(` in `verdict.rs`, `landing_note` in `complete_force.rs`). A worker moved each call into a helper (`verdict_indices.rs`, `current_landing_note`). The `unfiled_patch` check failed because the pattern bound to `verdict.rs`. The `landing_note` greps still matched, but only because the name is a substring of the helper's name.

**Why:** goal-backward reachability follows direct calls only, and a wiring pattern is searched in the file the plan names.

**Prevention:** a plan that pins a call with a wiring check also names the file that must hold it, and the worker brief says so. A helper that moves the call needs the wiring check amended to the helper's file first. A pass that matches only as a substring of a helper's name proves nothing about the call.

## A Skill Wording Fix Verified Only by the Doctrine Tests Broke the Skill's Size Ceiling

**What happened:** a one-clause addition to `skills/loom-orchestration/SKILL.md` passed `cargo test --lib doctrine` and reached main. Linux CI then failed `orchestration_skill_stays_under_its_size_ceiling` (22662 bytes, ceiling 22600).

**Why:** the ceiling test lives in `orchestrator/signals/tests_size.rs`, and its name does not match the `doctrine` filter.

**Prevention:** after editing any doctrine surface (`skills/*/SKILL.md`, `CLAUDE.md.template`, signal text), run `cargo test --lib orchestrator::signals` and `cargo test --lib skill`, which cover the verbatim pins and the size ceilings.

**Fix:** the exit-6 sentence was compacted in the skill and in its pinned copy in `tests_doctrine_waiting.rs`. The skill is now 22599 bytes.

## A Reflow Split a Pinned Literal

**What happened:** rewrapping a step of `agents/loom-lead-engineer.md` to 100 columns put a pinned phrase across two lines.

**Why:** the file was rewrapped without checking which phrases tests and wiring entries match on one line.

**Prevention:** after reflowing a file that carries pinned literals, `rg -F` each literal before running tests.

**Fix:** the sentence starts its own line.

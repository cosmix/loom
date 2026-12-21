Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w2-paths: path claims (P1) and path and brief resolution (P2)

Stage `plan-claims`, worker `w2-paths`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: the token rule is measured and its false-failure fixtures need test iteration; about 30 minutes). Builds decisions P1 and P2 (design G2, G3). Runs beside w1-git-tree, w3-symbols and w4-verify-wiring.

## Files you own

- `loom/src/plan/claims/paths.rs` (new; the main agent created it holding the `//!` line and the three pinned signatures with stub bodies)
- `loom/src/plan/claims/paths_tests.rs` (new; declared in `mod.rs` as `#[cfg(test)] mod paths_tests;`)

## Files you read only

- `loom/src/plan/claims/mod.rs`: `TreeView`, `StageUnits`, `ClaimText`, `ClaimKind`, `ClaimFailure`. Never edit it.
- `loom/src/models/stage/units.rs` (`UnitSpec`, `UnitFacts`, `Lane`; re-exported from `crate::plan::schema`).
- `loom/src/plan/claims/symbols.rs` and `loom/src/plan/claims/consumers.rs` belong to w3; w3 calls your `owned_by` and `resolve_paths` by the pinned signatures.

## Code map (read at 62beb743c; read it again at the stage base before the first edit, anchor by symbol and never by line number, and report a name that moved)

| File | Symbol | Today |
| --- | --- | --- |
| loom/src/plan/claims/mod.rs | `TreeView { tracked_files, files_holding_word, exists }` | stage `compiled-skeleton` pins it; `exists` answers a tracked file or a directory holding one |
| loom/src/plan/claims/mod.rs | `StageUnits<'a> { stage_id, units, waive }` (Copy) | one stage's units |
| loom/src/plan/claims/mod.rs | `ClaimText { source, text }` | `source` is the repository-relative path of the plan file or a brief; `text` is its content |
| loom/src/plan/claims/mod.rs | `ClaimFailure { kind, stage_id, unit_id, claim, reason }`, `ClaimKind::{Path, Brief, ...}` | a failed claim |
| loom/src/models/stage/units.rs | `UnitSpec { id, owns, creates, changes, brief, after, lane, facts, check, why }` | `owns` holds paths or globs |
| Cargo.toml (crate loom) | `glob = "0.3.4"` | already a dependency: `glob::{Pattern, MatchOptions}` |

Plan 1 and plan 2 may change files near these; the signatures above are pinned by this plan's stage `compiled-skeleton`.

## Pinned signatures

```rust
// loom/src/plan/claims/paths.rs
pub(super) fn path_claims(text: &str, top_level: &std::collections::BTreeSet<String>) -> Vec<String>;
pub(super) fn owned_by(path: &str, owns: &[String]) -> bool; // glob match of path or a path under it
pub(super) fn resolve_paths(
    tree: &dyn TreeView,
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
    texts: &[ClaimText],
) -> Result<Vec<ClaimFailure>>;
```

## The rule (P1, measured at 3d7d3271f: 6,195 backticked spans in the 35 briefs of plan 1, 241 pass step 2, 231 are claims after step 3, one false failure)

A path claim is a backticked token of the plan file or of a brief. Bare prose is never read.

1. Span reading. Skip every fenced code block (a line starting with three backticks opens it, the next such line closes it). In the remaining lines read single-backtick spans: scan a line, a run of exactly one backtick toggles a span, a run of two or more backticks is skipped; a span never crosses a newline; an unclosed span is dropped.
2. Cut, in this order, on the span: everything from the first `::`; everything from the first `#`; a trailing `:<digits>` or `:<digits>-<digits>`; then trailing characters in `.,;:)` repeatedly; then one trailing `/`.
3. Keep the result when ALL hold: it holds a `/`; it holds no whitespace and none of `<`, `>`, `*`, `?`, `{`, `$`; it does not start with `/`, `~`, `./` or `../`; it does not start with a URL scheme (ASCII letters, then `://`); its first component (text before the first `/`) is in `top_level`.
4. `path_claims` returns the kept tokens sorted and deduplicated. It decides nothing about existence.
5. In `resolve_paths`, a kept token is a claim only when its parent directory (the text before the last `/`) exists (`tree.exists(parent)`) or `owned_by(token, all_owns)` holds, where `all_owns` is every `owns` entry of every unit of `plan` together with every `exempt_paths` entry of every stage of `plan` (contract files and harness globs, which the contract writer writes, and the plan's regenerated globs, which a command writes: no unit owns either, so a claim under them resolves). A token whose parent is absent and that no unit owns is no claim. This drops crate-relative or shortened paths such as `commands/stage/verdict_wait.rs` whose first component happens to be a top-level directory (the first form of the rule gave 18 false failures).
6. A claim fails when `tree.exists(token)` is false and `owned_by(token, all_owns)` is false. Failure: `kind: ClaimKind::Path`, `claim`: the token, `reason`: exactly `does not exist at the base and no unit owns it`.

Doctrine for fixtures (the doctrine stage writes it into the skill; you only test it): a path inside a fixture or another project is written with a placeholder root such as `<project>/doc/x.md`; rule 3 skips it.

## `owned_by(path, owns)`

True when, for some entry `e` of `owns`: (a) `e` equals `path`; or (b) `glob::Pattern::new(e)` parses and `matches_with(path, MatchOptions { case_sensitive: true, require_literal_separator: true, require_literal_leading_dot: false })`; or (c) `e` starts with `path` plus `/` (the claim is a directory above an owned path); or (d) `path` starts with `e` with trailing `/` removed, plus `/` (the unit owns a directory). An `e` that does not parse as a glob matches only through (a), (c) and (d). `w3` calls it for `creates` against one unit's `owns`.

## `resolve_paths`

1. `tree.tracked_files()?`; `top_level` is the set of first components (a file at the root counts by its whole name).
2. Brief owners: for each unit of `plan` in order, `unit.brief` maps to that unit's `(stage_id, unit_id)`; when several units share a brief the first wins.
3. Checked stages: `only_stage == None` means every stage of `plan`; `Some(s)` means the stage with `stage_id == s`.
4. Brief claims, for each unit of a checked stage: `ClaimFailure { kind: ClaimKind::Brief, stage_id, unit_id, claim: unit.brief, reason: "is not a plan input" }` when no `ClaimText` has `source == unit.brief`. A unit's brief is checked as a plan input is checked today (the file exists in the checkout; an uncommitted one is a note), never against HEAD, and never through `tree.exists`. `resolve_paths` reads no checkout, so that check sits in the caller: `loom/src/plan_check/claims.rs` (w4) builds `texts` only from input files present in the checkout, so a missing brief is absent from `texts` and fails here; the uncommitted note is printed by `input_findings` in `loom/src/plan_check/inputs.rs` (its private `file_findings` calls `uncommitted_reasons` of `loom/src/plan/inputs.rs`), so nothing here mirrors it. Every other path claim (rule steps 5 and 6) is checked against the tree at HEAD. One failure per unit at most.
5. Path claims, for each `ClaimText` in order: its owner is the entry of step 2 for `source`. A text with an owner in a checked stage reports under that stage and unit. A text with an owner in a stage that is not checked is skipped. A text with no owner (the plan file, or a brief no unit names) reports with `stage_id` and `unit_id` empty, and only when `only_stage == None`. Run steps 3 to 6 of the rule on its `path_claims`.
6. Return the failures in the order produced (units first, then texts).

## Steps

1. Write `path_claims`, a private `cut(span: &str) -> &str`, a private `keep(token: &str, top_level) -> bool`, `owned_by`, `resolve_paths` in `paths.rs`, replacing the stub bodies (the stub text `replaced by stage plan-claims` must not remain in the file). Split into helpers so every function stays under 50 lines and the file under 400.
2. `claims/` never reads the filesystem and runs no process; the caller passes the texts.
3. No pattern is built from plan text except `glob::Pattern::new` over an `owns` entry; a parse failure is handled as stated, never unwrapped.

## Tests (`paths_tests.rs`; a private `FakeTree` holding `Vec<String>` and implementing `TreeView`, `files_holding_word` returning `Ok(vec![])`; a helper building a `UnitSpec` with `facts: UnitFacts::default()`, `lane: Lane::Haiku`, empty `creates`, `changes`, `after`, `check`, `why`)

Three fixture trees, each used by the tests that read a project: Python (`src/store/load.py`, `tests/test_load.py`), Go (`internal/store/load.go`, `go.mod`) and Rust (`loom/src/lib.rs`, `loom/src/plan/mod.rs`).

- `a_missing_path_named_in_a_brief_fails`: a brief text naming `src/store/missing.py` (Python), `internal/store/missing.go` (Go) and `loom/src/plan/missing.rs` (Rust), each with an existing parent; no unit owns them; three `Path` failures with the reason `does not exist at the base and no unit owns it`, reported under the unit whose `brief` is that text's source. Rejects an extractor that ignores briefs and one that accepts any path with a tracked first component.
- `a_new_file_a_unit_owns_passes`: units own `src/store/migrate.py`, `internal/store/migrate.go` and `loom/src/plan/claims/new.rs` (the last parent absent in the tree, parent owned through (c)); the brief names all three; no failure. Rejects a resolver that only asks the tree.
- `a_crate_relative_path_is_no_claim`: tree `src/commands/mod.rs`; a text naming `src/commands/status/web/config_api/tests.rs` (first component tracked, parent absent, no owner), and the Go path `internal/handlers/auth/login.go`; no failure and `path_claims` still returns them. Rejects the first form of the rule (tracked first component alone).
- `a_path_inside_a_tests_temporary_project_uses_a_placeholder_root`: tree `doc/loom/knowledge/mistakes.md`; the text `<project>/doc/loom/knowledge/mistakes/umask-fixtures.md` gives no claim; the same text without the placeholder (`doc/loom/knowledge/mistakes/umask-fixtures.md`) names a missing path whose parent exists and gives one failure. Pins the doctrine and the measured false failure.
- `placeholders_urls_and_globs_are_no_claims`: `path_claims` over spans `<project>/a/b.py`, `https://example.com/src/x.py`, `src/**/*.py`, `/abs/src/x.py`, `~/src/x.py`, `./src/x.py`, `../src/x.py`, `src/{a,b}.py`, `$HOME/src/x`, `src/a b.py`, `src/x?.py`, `load.py` (no slash) returns an empty list.
- `a_suffix_is_cut_before_the_check`: spans `src/store/load.py::load_store`, `src/store/load.py#L10`, `src/store/load.py:42`, `src/store/load.py:42-60`, `src/store/load.py,`, `(src/store/load.py)` and `src/store/` give `["src/store", "src/store/load.py"]`. Rejects a missing cut.
- `fenced_blocks_and_bare_prose_are_not_read`: a text with a fenced block holding `\`src/store/gone.py\`` and a bare line `see src/store/gone2.py` gives no claim; the same span outside the fence gives one.
- `a_brief_outside_the_inputs_fails`: a unit whose `brief` is tracked at the base but no `ClaimText` has that source gives one `ClaimKind::Brief` failure with the reason `is not a plan input` (the tree is never asked about the brief); a unit whose brief has a `ClaimText` and is absent from the fake tree gives no brief failure. Rejects a brief check against HEAD.
- `only_stage_limits_the_check`: two stages, each brief naming a different missing path; `only_stage: Some("a")` returns only stage a's failure; `None` returns both; the plan-file text (no owner) is read only for `None`.
- `a_generated_file_under_a_regenerated_glob_resolves`: a brief names `web/dist/app.js` (a TypeScript-flavoured tree) and `api/gen/client.py` (a Python-flavoured tree), absent at the base; `exempt_paths` holds `web/dist/**` and `api/gen/**`; no failure. With `exempt_paths` empty both fail. Rejects a resolver that knows only units and the base tree.
- `owned_by_matches_globs_directories_and_literals`: `src/store/*.py` owns `src/store/load.py` and not `src/store/sub/x.py`; `src/store/migrations/0001.py` makes `src/store/migrations` owned; `src/store/` as an entry owns `src/store/load.py`; `src/[x` (no parse) owns only `src/[x`.

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/plan/claims/paths.rs loom/src/plan/claims/paths_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib plan::claims::paths_tests
```

## Traps

- `commands` and `doc` are top-level directories in this repository, so shortened paths pass rule step 3; only the parent test drops them (design trap).
- A fenced block opened by three backticks inside a markdown span test string needs care in Rust string literals: build the text with `concat!` or a raw string.
- A brief can be untracked at HEAD (a plan whose briefs are not yet committed): it is an input present in the checkout, so it gives no failure here; `input_findings` prints the uncommitted note. A path claim naming such a brief inside another text is a path claim and is checked against HEAD like any other. Report this to the main agent; do not special-case it.
- `stage_id` and `unit_id` are empty for plan-file claims; w4 turns an empty stage into `None`.
- Do not strip control characters here; w4 strips at print.
- Do not edit `mod.rs`, `tests.rs`, `git_tree*.rs`, `symbols.rs` or `consumers.rs`.

## Report back

Files changed, compile and test tails, any name that moved, whether any measured class could not be reproduced by a fixture, and anything unresolved. Nothing for plan 5.

# Brief: minor-demotion

Stage `minor-findings-and-check-timing` of `doc/plans/PLAN-loom-priority-fixes.md` (item 14). Codex astra, algorithmically hard (effort xhigh). Every decision below is settled; do not redesign. Finish inside 1500 seconds.

## Rules you must follow (you cannot open CLAUDE.md or skills)

- Touch only the files under "Files you own". No git commands, no `.loom/` paths, no edits to knowledge files.
- No placeholders, stubs, `todo!()`, empty bodies or pseudocode. Complete code only.
- Production files stay under 400 lines, functions under 50 lines. `report.rs` must end under 400 lines.
- No backwards-compatibility or migration code. Comment only non-obvious constraints; plain declarative prose; never mention an AI system.
- Added `///` or `//!` lines must pass `RUSTDOCFLAGS="-D warnings" cargo doc`; do not run it, keep the doc comments plain.
- Run only the compile and test commands listed under "Check commands". Never the whole test suite.

## Stage invariant you implement

A review finding blocks completion unless its severity, trimmed and ASCII-lowercased, is exactly `minor`, and that case never reaches the findings list: the harvest records it as a `[minor]` suggestion, so the gate keeps blocking on every open finding, and a missing, empty or unknown severity stays `unspecified` and blocks, own or carried. A record written before the change that holds a `minor` finding still blocks (nothing to migrate: you do not touch the store or the gate).

## Files you own (write)

- `loom/src/verify/review/report.rs`
- `loom/src/verify/review/report_tests.rs` (new; the inline `mod tests` of `report.rs` moves here)

## Read-only

- Frozen contract file `loom/tests/review_severity_contracts.rs` (contracts `minor-finding-becomes-a-suggestion`, `unknown-severity-blocks`); it may not exist yet when you start. Never edit it.
- `loom/src/commands/hook/review_harvest.rs` (`build_round`, `suggestion_entry`: a `Suggestion` becomes a journaled entry `<file>:<line> <text>`; no edit needed), `loom/src/verify/review/gate.rs`, `store.rs`, `loom/src/models/review.rs`: unchanged. Add no severity predicate, no `blocks_completion`, no filter anywhere else.
- `loom/src/commands/hook/review_harvest_tests.rs` belongs to another worker; its `REVIEW_ALT` fixture holds a `minor` finding and is edited there after you return.

## The rule

A finding of a `loom-review` block that is valid (it has `file`, `line` of 1 or more, `claim`, and a `scenario` or a `rule`) and whose `severity`, trimmed and ASCII-lowercased, is exactly `minor` is not recorded as a finding. It becomes a reviewer suggestion whose text is `[minor] ` followed by its claim, with its `file` and `line`. Every other valid finding stays a finding: `critical` and `major` keep that value (after trim and lowercase); a missing, empty or unknown severity becomes `unspecified`. A finding that is not valid is already a suggestion today and stays exactly as it is, with no prefix and its severity unread.

## Interfaces pinned

```rust
pub const MINOR_PREFIX: &str = "[minor] ";
fn minor_suggestion(file: String, line: u32, claim: &str) -> Suggestion
// Suggestion { file: Some(file), line: Some(line), text: format!("{MINOR_PREFIX}{claim}") }
```

`parse_review`, `ParsedReview`, `Suggestion` keep their shapes and visibility. `parse_finding` (private) keeps its signature.

## Steps

1. Move the `#[cfg(test)] mod tests { .. }` block of `report.rs` (at HEAD from the `#[cfg(test)]` line after `parse_suggestion` to the end of the file) into `report_tests.rs`, keeping its `use super::{parse_review, Finding, Suggestion};` (adjust imports if a name moves). Replace it in `report.rs` with `#[cfg(test)]`, `#[path = "report_tests.rs"]`, `mod tests;`. Copy the declaration form from the last lines of `loom/src/verify/review/store.rs`. Run the report tests before any other change; they must pass.
2. In `parse_finding`'s valid branch, read the severity as `string_field(object, "severity")?.unwrap_or_default().trim().to_ascii_lowercase()`. When it equals `"minor"`, push `minor_suggestion(file, line.unwrap_or_default(), &claim)` into `review.suggestions` and return `Ok(())`. Otherwise keep `"critical"` and `"major"` and map every other value to `"unspecified"`. Leave the invalid branch untouched. Keep `parse_finding` under 50 lines: extract `fn normalize_severity(raw: &str) -> Option<&'static str>` (`None` for `minor`) only if needed. `Finding.severity` must never hold `minor`.
3. Tests in `report_tests.rs` (keep every existing test unchanged): `minor_finding_becomes_a_minor_suggestion` (one valid minor finding: `findings` empty, one suggestion with text `[minor] <claim>`, file and line kept); `severity_is_trimmed_and_case_folded_before_the_minor_test` (`" Minor "` and `"MINOR"` demote); `empty_and_unknown_severity_stay_findings` (absent, `""`, `"trivial"` give severity `unspecified`; `"critical"` and `"major"` keep theirs; `" Major "` gives `major`); `a_minor_finding_without_a_scenario_or_rule_is_a_plain_suggestion` (invalid branch, text without the prefix).

## Patterns

- `loom/src/verify/review/store.rs`, last lines: `#[path = "store_tests.rs"]` test module declaration.
- Existing `parse_finding` valid and invalid branches: keep their structure, change only the severity handling.

## Traps

- Do not demote in the gate, the store or any consumer. `run_evidence_stages.rs`, `comparison_quality.rs`, `verify_timing.rs` and `loom stage review status` must see no minor finding because none exists in a new round.
- Apply `trim()` then `to_ascii_lowercase()`, then compare to exactly `"minor"`. `"minorish"` and `"Minor-ish"` are unknown severities and block.
- Before finishing run `rg -n '"severity\\\\?":\\\\?"minor' loom/src loom/tests` and report every hit outside your files that parses a review block. Fixtures that write a round record directly with severity `minor` model old records and are fine.

## Check commands

```bash
cargo build --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib -- verify::review::report
rustfmt --edition 2021 loom/src/verify/review/report.rs loom/src/verify/review/report_tests.rs
```

## Report

Files changed; check results (command, pass and fail counts); tests added; any consumer outside your files that still reads `minor` from a parsed block; surprises; anything unresolved.

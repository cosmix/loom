# Brief: text-and-doctrine (codex terra, effort medium)

> README hand-over: `README.md` is not in this stage's `files:`. Do not edit it. Where this brief names a README sentence, put the old and new text in your report instead; the plan's `knowledge-distill` stage applies every README sentence once all stages have merged.

Stage `approve-and-reachable-dispute` of the loom plan `PLAN-loom-priority-fixes`. Repository: the current checkout. This stage adds a `reachable` dispute route and makes `loom stage human-review --approve` release every parking budget. You edit the text a session or a person reads so it says so, and nothing else. Every replacement below is given in full; apply it, nothing more. Finish inside the 1500 s deadline.

## Rules you must follow

- Edit only the files listed under "Files you own". Never edit a file under "Read-only".
- Do not run git commands and do not touch `.loom/`. Do not mention any AI tool in any file.
- Use `rg`, never `grep`. Plain declarative prose; no emojis. A Markdown fenced block always carries a language.
- Rust: complete code, no TODO or stub; non-test files at or under 400 lines and functions at or under 50 lines; a `///` comment writes CLI placeholders (`<n>`) inside backticks.
- Run only the check commands below; do not run `cargo test`.

## Files you own

- `loom/src/orchestrator/signals/format/sections/goal_backward_section.rs`
- `loom/src/cli/types_stage.rs`
- `README.md`
- `skills/loom-plan-writer/references/verification-rules.md`

## Read-only

- `loom/src/models/dispute_criterion.rs` (`CriterionField::Reachable`, label `reachable`)
- `loom/src/cli/types_stage_amend.rs` (the `amend` CLI already accepts `--field reachable`)

## Steps

1. `goal_backward_section.rs` `format_reachable_subsection`: iterate `stage.reachable.iter().enumerate()` and print each entry as ``- [reachable {index}] **{description}**: `{symbol}` reachable from `{from}` `` (the existing text with the label `[reachable {index}] ` placed after `- `), where `index` is the entry's position in the plan's `reachable` list: it is the number `loom stage complete` prints in `[reachable n]` and the index `loom stage dispute-criteria --field reachable --criterion-index` takes. Keep the optional `(min confidence ...)` suffix. In the file's inline `mod tests`, add a test: a stage with two `ReachableCheck` entries renders both `[reachable 0]` and `[reachable 1]`, each before its own description.
2. `loom/src/cli/types_stage.rs`, the doc line on the `approve` argument of `human-review`: replace `/// Approve: resume execution with fresh fix attempts` with `/// Approve: resume execution with every parking budget released (fix attempts, stalls, handbacks, contract respawns, disputes, amendments)`.
3. `README.md` (find each with `rg -n`; each sentence below is quoted so `rg -nF` finds it):
   - CLI Reference synopsis `loom stage dispute-criteria <stage-id> [--field acceptance|wiring|wiring-tests|artifacts] --criterion-index N`: insert `|reachable` after `artifacts` inside the brackets.
   - CLI Reference synopsis `loom stage amend <stage-id> --field acceptance|wiring|wiring-tests|contracts|harness|artifacts --op`: insert `|reachable` after `artifacts`.
   - The sentence "`--field wiring`, `--field wiring-tests` or `--field artifacts` makes the index point into those lists instead of `acceptance`." becomes "`--field wiring`, `--field wiring-tests`, `--field artifacts` or `--field reachable` makes the index point into those lists instead of `acceptance`; `loom stage complete` labels a failure `[criterion n]`, `[wiring n]`, `[wiring_tests n]`, `[artifact n]` or `[reachable n]`, and `n` is the index to file."
   - The sentence "Fix the cause, then run `loom stage human-review <stage-id> --approve`, which resets the stall count and re-queues the stage." becomes "Fix the cause, then run `loom stage human-review <stage-id> --approve`, which re-queues the stage and releases every budget that parked it: fix attempts, stall recoveries, merge handbacks, contract respawns, each dispute kind and the amendment cap."
4. (Not yours: the `skills/loom-plan-writer/SKILL.md` field-list sentence is applied by stage `retry-bounds`, which also edits that file.)
5. `skills/loom-plan-writer/references/verification-rules.md`: "with `loom stage amend --field acceptance|wiring|wiring-tests|artifacts`." becomes "with `loom stage amend --field acceptance|wiring|wiring-tests|artifacts|reachable`."
6. (Not yours: the `skills/loom-plan-writer/references/v2-contracts.md` zero-test guard row is applied by stage `retry-bounds`.)

## Traps

- Do not touch `skills/loom-orchestration/SKILL.md` or any template: they are size-capped and say none of this.
- `loom/src/orchestrator/signals/format/sections/goal_backward_section.rs` is also edited by another plan stage that owns the signal's memory text; keep your edit to `format_reachable_subsection` and the one new test so a merge stays trivial.
- Keep README table and list formatting intact: edit only the quoted words.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib --tests --message-format short 2>&1 | rg 'sections/goal_backward_section.rs|cli/types_stage.rs'
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/orchestrator/signals/format/sections/goal_backward_section.rs loom/src/cli/types_stage.rs
rg -nF 'artifacts|reachable]' README.md
rg -nF 'releases every budget that parked it' README.md
rg -nF 'artifacts|reachable' skills/loom-plan-writer/references/verification-rules.md
```

The first command must print nothing; each `rg` must print a line.

## Report

Write `report.md`: files changed; the output of each check command; surprises; anything unresolved.

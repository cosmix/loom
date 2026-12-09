# k5-guidance-text: say what completion now runs

Agent: `loom-software-engineer`. Wave 1, beside k1, k2 and k4.

## Goal

Several agent-facing texts say `loom stage complete` "runs every criterion". After this stage a
completion of a version 2 standard stage verifies every criterion, and runs only these: the
criteria that failed or never ran, every criterion that is not a test-runner criterion
(formatters, linters, type checkers, scripts, a command chain that is not test runners
throughout, a criterion with an output expectation, a test command with flags or environment
the impact-selected tests do not reproduce), the impact-selected tests, and the
test-runner criteria whose change the impact-selected tests do not vouch for. Every other
completion (a version 1 plan, integration-verify, a knowledge stage, `--no-cache`) still runs
every criterion. Correct the texts so that each stays true for both. The orchestrator's steps
do not change: one full `loom check` beside the final review, `--criterion` re-checks after
the fix round, no check between the last review round and completion.

## Files you own

- `loom/src/commands/verify_timing.rs`, `loom/src/commands/verify_timing_tests.rs`
- `loom/src/orchestrator/signals/format/helpers.rs`
- `loom/src/orchestrator/signals/v2_section_review.rs`,
  `loom/src/orchestrator/signals/v2_section_tests.rs`,
  `loom/src/orchestrator/signals/tests_doctrine_v2.rs`,
  `loom/src/orchestrator/signals/tests_doctrine_gate.rs`,
  `loom/src/orchestrator/signals/tests_doctrine_blocks.rs`
- `skills/loom-orchestration/SKILL.md`, `skills/loom-usage/SKILL.md`

Not yours: `CLAUDE.md.template` (its Rule 4 text stays true), `loom/src/orchestrator/signals/cache/blocks.rs`
(`ORCHESTRATOR_GATE` stays true), `loom/src/orchestrator/signals/tests_size.rs` (ceilings do not
move), `loom/src/relay/payload.rs` (its message is about selections and stays true),
`README.md` and knowledge files (the knowledge-distill stage rewrites them).

## Edits

1. `verify_timing.rs` `FULL_PASSED`. Replace the clause "which runs every criterion and reuses
   passes on an unchanged tree" with: "which verifies every criterion: it runs again what a
   change since this check can affect and, in a version 2 plan, keeps the test passes the
   impact-selected tests vouch for". The message is printed for version 1 stages and after a
   `--no-cache` check too (`applies` tests only the stage type and the session type), so it
   must not promise a kept pass. Update the module doc at the top of the file to match.
2. `SELECTION_PASSED` does not change: a `--no-cache` re-check stores nothing for completion,
   so the message makes no claim about stored passes.
3. The refusal of a second full check in `refusal`: "It runs every criterion on the final tree
   and reuses passes on an unchanged tree." becomes "It verifies every criterion on the final
   tree."
4. `verify_timing_tests.rs`: no existing assertion quotes the clauses that change
   (`a_passed_full_check_says_not_to_run_it_again` asserts the start of the line and two
   phrases you keep). Alter no existing assertion. Add one test that the full-check line
   contains "verifies every criterion" and "version 2", and that neither it nor the refusal
   text contains "unchanged tree".
5. `orchestrator/signals/format/helpers.rs:251`: "completion runs every criterion" becomes
   "completion verifies every criterion".
6. `orchestrator/signals/v2_section_review.rs:20` `REVIEW_ORDER`: "`loom stage complete` runs
   every criterion" becomes "`loom stage complete` verifies every criterion". Make the same
   edit in the copies that tests compare against it: `BLOCK_E` in `v2_section_tests.rs:13` and
   `tests_doctrine_v2.rs:37`, and `skills/loom-orchestration/SKILL.md:280`. The four copies
   must stay identical (`block_e_agrees_across_every_surface` in `tests_doctrine_v2.rs`).
7. `skills/loom-orchestration/SKILL.md:53-54`: "`loom stage complete` runs every criterion
   itself and reuses passes on an unchanged tree, so no" becomes "`loom stage complete` verifies
   every criterion itself and runs again only what a change can affect, so no". The old text
   wraps after "reuses passes on an"; the words that follow, "so no `loom check` runs between
   the last review round and it", are pinned by `tests_doctrine_gate.rs` and must stay on one
   line.
8. `skills/loom-usage/SKILL.md:681`, in the `loom check` bullet: "`loom stage complete` runs
   every criterion itself and reuses passes on an unchanged tree, so a `loom check` just before
   completion is redundant" becomes "`loom stage complete` verifies every criterion itself. In a
   version 2 standard stage it runs the criteria that failed or never ran, every criterion that
   is not a test-runner criterion, the impact-selected tests, and the test-runner criteria
   whose change those tests do not vouch for; it keeps the other test passes. Every other
   completion runs every criterion. A `loom check` just before completion is therefore
   redundant". The bullet goes on after a semicolon ("in a standard stage's session `loom check`
   refuses it ..."); keep that part.
9. Comments: `tests_doctrine_gate.rs:59` and `tests_doctrine_blocks.rs:199` say completion runs
   every criterion; change "runs" to "verifies".

## Constraints

- Byte ceilings: `loom/src/orchestrator/signals/tests_size.rs` pins
  `ORCHESTRATION_SKILL_MAX_BYTES` and ceilings for the signal's stable prefix; read the values
  there (on 2026-12-09 the skill was 25,380 bytes against 25,600, and edits 6 and 7 add about
  15). Check the file sizes after your edits (`wc -c`). If an edit passes a ceiling, shorten
  words inside the same paragraph; never raise a ceiling and never drop a rule.
- The stage's `after_stage` check is `rg -qU 'reuses passes on an\s+unchanged tree' loom/src
  skills` with exit code 1: the phrase must be gone from every file under both trees, the
  copies wrapped across two lines included.
- Cross-surface pins: `tests_doctrine_gate.rs:63` requires the sentence "no `loom check` runs
  between the last review round and it" in the standard prefix and in the skill. Keep it
  verbatim.
- Writing style (the template's Rule 19): no stock words, no contrastive "not X but Y", no
  closing summary lines.
- Markdown: the pre-commit hook runs `markdownlint-cli2 --fix` on staged `*.md`; keep fenced
  blocks labelled with a language.

## Verify before you return

```bash
web/node_modules/.bin/markdownlint-cli2 skills/loom-orchestration/SKILL.md skills/loom-usage/SKILL.md
cargo test --manifest-path loom/Cargo.toml --lib commands::verify::timing
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::v2_section
rg -n 'runs every criterion' loom/src/commands loom/src/orchestrator skills
rg -nU 'reuses passes on an\s+unchanged tree' loom/src skills
```

The first is the stage's lint criterion for the two skills, run WITHOUT `--fix`; its output
starts with a `markdownlint-cli2 v` banner, and a run without the banner never ran the tool.
The sixth command prints only lines you decided to keep (the `--no-cache` help text in
`loom/src/commands/verify_selection.rs` and the plan-writer reference stay true); list each
with the reason. The seventh prints nothing. The stage's `after_stage` also requires the text
"verifies every criterion" in `verify_timing.rs`, `v2_section_review.rs` and both skills. If the crate
does not compile only because other workers are mid-change in `loom/src/host_verify/` or
`loom/src/verify/`, say so and name the errors. Report: files changed, the lint result, the four test results,
the byte counts of both skill files.

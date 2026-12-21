Read doc/plans/briefs/tail-and-shape/common.md first.

# doctrine / gate-text

## Problem

The stable prefixes and the failed-completion guidance tell the orchestrator to run "the stage's one `loom check` passed, beside the final review", never to check while a worker is out or run a second full check, that integration-verify's full check is refused until a review round is clean, and to run `loom stage verdict` after filing a dispute. Decisions E4, E5 and E7 of common.md replace them: the daemon starts the gate when the last worker returns (for integration-verify, when the session starts), after a fix only the checks that failed run again, `loom check <stage-id>` returns the gate's current result and runs nothing on an unchanged tree (`--rerun` runs every check), one `loom stage verdict <stage-id> --wait 540` after the filings confirms each filing reached loom, reports a refused one with the command to rerun and prints the verdict, and the two refusals (a second full check after a review round, and integration-verify's full check before a clean round) are deleted from the code. The text must say what the merged tree does.

## Files you own

loom/src/orchestrator/signals/cache.rs, loom/src/orchestrator/signals/cache/blocks.rs, loom/src/orchestrator/signals/format/helpers.rs, loom/src/orchestrator/signals/tests_doctrine_gate.rs, loom/src/orchestrator/signals/tests_doctrine_prefixes.rs, loom/src/orchestrator/signals/tests_commit_timing.rs, loom/src/verify/completion/guidance.rs, loom/src/verify/completion/guidance_tests.rs

Read only: doc/plans/briefs/tail-and-shape/common.md, doc/plans/briefs/tail-and-shape/doctrine/blocks.md (G1 is defined there), the contract file loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs. The workers skill-template and signal-blocks write the skill's, the v2 review gate's and the exit block's copies of the same decisions at the same time. Never edit them. `guidance.rs` and `guidance_tests.rs` sit outside the signals module; no code stage changes them, so they are yours.

## Edit table

Find each sentinel with `rg -nF "<sentinel>" loom/src/orchestrator/signals loom/src/verify/completion` and read the range again before editing.

| ID | Sentinel | File | Rule |
| --- | --- | --- | --- |
| N1 | const CODE_STAGE_GATE | cache.rs | "the stage's one `loom check` passed, beside the final review" becomes "the stage's gate passed on the final tree". |
| N2 | const IV_STAGE_GATE | cache.rs | "the stage's one full `loom check integration-verify` passed, run after the review round came back with no open finding" becomes "the stage's full `loom check integration-verify` passed on the final tree". |
| N3 | It runs that full gate ONCE | cache.rs (INTEGRATION_VERIFY_OVERRIDE) | Replace the three sentences from "It runs that full gate ONCE: after every reviewer and worker has returned" through "an edit voids it." (they hold "`loom check` refuses a full run earlier (exit 3)" and "Until then a fix is proved with `--criterion <n>` and `--static`") with R-IV below. In the same constant replace "The IV orchestrator runs `loom check integration-verify`; it carries the COMPLETE suite" with "`loom check integration-verify` carries the COMPLETE suite" (the daemon starts the run, so the orchestrator no longer runs it); the parenthesis that follows stays. Leave every other sentence of the constant as it is, including "a full run from a subagent is refused" and "later requests hit the pass cache" (the pass cache stays). |
| N4 | const ORCHESTRATOR_GATE | cache/blocks.rs | Replace the string with G1 of blocks.md followed by " The full suite runs only through `loom check`, never a bare runner." and the existing "\n\n". No bold markup. Update the doc comment above it if it says "the gate is `loom check`". |
| N5 | Stage end sequence (in this order, nothing skipped) | format/helpers.rs | The recitation holds one literal line: after the heading it runs from "every subagent returned" through the second sentence "Run no `loom check` between the last review round and `loom stage complete`, except `--static` before `loom stage commit`: completion verifies every criterion." Replace that whole span, both sentences, with R-SEQ below, so the retired "Run no `loom check` between" sentence does not survive. Keep the heading words "Stage end sequence (in this order, nothing skipped):" (tests_commit_timing.rs finds them) and the closing "A commit before this point is premature." Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| N6 | A check no correct implementation could pass | verify/completion/guidance.rs | The quoted sentence runs over two source lines through a Rust `\` continuation ("Commit first, file each dispute, then run `loom stage verdict {stage_id} --wait 540` \" then "in the foreground (shell-call timeout above 540 s) and continue with what it prints:"): find the line with the short sentinel and replace across the continuation. Replace "Commit first, file each dispute, then run `loom stage verdict {stage_id} --wait 540` in the foreground (shell-call timeout above 540 s) and continue with what it prints:" with R-GUIDE below, keeping the trailing colon, the Rust line continuations and the dispute command lines that follow. |
| N7 | the needle list of failure_guidance_names_every_route | verify/completion/guidance_tests.rs | Keep "loom stage verdict s1 --wait 540"; add "reports a refused filing with the command to rerun". |
| N8 | only_the_standard_prefix_carries_the_loom_check_gate_block | tests_doctrine_prefixes.rs | The needle "**The gate is `loom check`**" becomes "The gate runs itself". The IV prefix must still not contain it. Rewrite the doc comment above the test to say the standard prefix carries the gate paragraph and integration-verify keeps its own. |
| N9 | integration_verify_prefix_assigns_one_canonical_gate_owner | tests_doctrine_prefixes.rs | In the needle list replace "The IV orchestrator runs `loom check integration-verify`; it carries the COMPLETE suite" with "`loom check integration-verify` carries the COMPLETE suite", replace "It runs that full gate ONCE" with "The daemon starts that gate with the session" and "refuses a full run earlier" with "runs nothing on an unchanged tree". Keep the other needles. |
| N10 | gate_block_and_orchestration_skill_state_the_check_flow | tests_doctrine_gate.rs | The needles `["loom check", "--criterion"]` become `["loom check", "The gate runs itself"]` (the skill carries G1 through skill-template). |
| N11 | signal_and_skill_forbid_a_check_before_completion | tests_doctrine_gate.rs | Rename it `signal_and_skill_state_that_completion_verifies_every_criterion`. The asserted sentence "no `loom check` runs between the last review round and it" becomes "verifies every criterion itself", present in both the standard prefix and the skill. Add a second assertion over the same two surfaces that "no `loom check` runs between" is absent. Update its doc comment. |
| N12 | tests_commit_timing.rs | tests_commit_timing.rs | Edit only an assertion that fails on N1, N2 or N5. None is expected; N15 adds a test. |
| N13 | const CODE_STAGE_REVIEW | cache.rs | "The mini adversarial code review has RETURNED, every finding is FIXED, and failed criteria are re-checked with `--criterion` after those fixes." becomes "The mini adversarial code review has RETURNED, every finding is FIXED, and the gate passed again after those fixes." The constant feeds both the standard and the integration-verify prefix (append_commit_timing_rules); the old sentence contradicts G1 and the review order, which send a fix round back to the daemon's full check. |
| N14 | failed criteria are re-checked with | tests_doctrine_prefixes.rs (the needle list of the integration-verify prefix test, with "Build/test/sandbox") | The needle "failed criteria are re-checked with `--criterion` after those fixes" becomes "the gate passed again after those fixes". |
| N16 | Review Dimension Details | cache/blocks.rs (append_review_dimension_details) | Decision E7. The line "**Review Dimension Details** — spawn these as PARALLEL subagents; `loom-code-reviewer` is READ-ONLY, so hand its findings to an engineer to fix:" gains, before the colon, ", in the same message as the logic probe when the plan has one; they do not wait for its report". Its doc comment keeps its text. |
| N15 | stage_end_sequence pins | tests_commit_timing.rs | Add one test over the standard stage signal (the text append_commit_timing_rules writes): it contains "which verifies every criterion." and contains none of "ONCE, beside" and "Run no `loom check` between", the last two built with `concat!` split in the middle (doc/loom/knowledge/mistakes/doctrine-and-acceptance.md, "A Checker That Enumerates Forbidden Strings Must Not Contain Them Contiguously"). Name it `stage_end_sequence_has_no_retired_check_timing`. The test fails on the stage base, where the sequence still carries both. |

### R-IV (integration-verify override)

```text
The daemon starts that gate with the session, so the failures it reports and the first review round's findings go to one fix worker together. After a fix only the checks that failed run again, and `loom stage complete` confirms once by running every check on the final tree unless a run that executed every check already passed on it. `loom check integration-verify` returns the gate's current result and runs nothing on an unchanged tree; no check starts while a worker that writes files is out: an edit voids it.
```

### R-SEQ (stage end sequence, standard stage)

```text
every subagent returned (the daemon starts the gate) → format → the review round runs beside the gate (and beside the logic probe, when the stage has one) → ONE fix worker takes every finding and every failed criterion → once it returns, `loom check <stage-id> --static` → one re-review → `loom stage commit` (orchestrator only, one logical commit per concern) → `loom stage complete <stage-id>`, which verifies every criterion.
```

### R-GUIDE (failed-completion guidance)

```text
Commit first, then file each dispute, one after another, then run `loom stage verdict {stage_id} --wait 540` once, in the foreground (shell-call timeout above 540 s). It waits for your filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict; run it again while it prints `pending`. The dispute commands:
```

## Pins that change with the text

| Test | What it pins | Change |
| --- | --- | --- |
| tests_doctrine_prefixes.rs | The standard prefix carries the gate block, integration-verify does not; the IV ownership needles | N8, N9, N14. |
| tests_doctrine_gate.rs | The check flow on the prefix and the skill; the completion sentence; "The full suite runs only through `loom check`" in the prefix; "Never re-run what the check covers" absent | N10, N11. The full-suite sentence comes from N4; keep it. |
| tests_commit_timing.rs | "Stage end sequence (in this order, nothing skipped)" appears after "## Immediate Tasks"; the gate and review strings interpolated by append_commit_timing_rules | N12. |
| guidance_tests.rs | The routes named by failure_guidance | N7. |
| tests_guidance_manifest.rs | The relocation needle "The gate runs itself" in the standard prefix (set by skill-template) | None by you. N4 makes it true. |
| exit_doctrine_contract_tests.rs | The standard prefix stays under 8219 bytes | None by you. N4 adds the full-suite sentence and removes the old gate text; the worker ceilings resets the constant after the wave. Report the prefix size. |

## Byte ceilings

You own none. Run `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size` and report any `regrew` message with its byte count; the worker ceilings sets the constants after the wave. The prefix text you write must not grow the standard prefix by more than the text it replaces: N4 replaces a paragraph of about 445 bytes with G1 plus one sentence of about the same total size, so the gate paragraph changes the prefix by only a few bytes; the stage end sequence and the exit block carry any net change.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_prefixes
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_gate
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_commit_timing
cargo test --manifest-path loom/Cargo.toml --lib verify::completion::guidance_tests
rustfmt --edition 2021 --check loom/src/orchestrator/signals/cache.rs loom/src/orchestrator/signals/cache/blocks.rs loom/src/orchestrator/signals/format/helpers.rs loom/src/verify/completion/guidance.rs
rg -nF -e "beside the final review" -e "ONCE, beside" -e "Never check while" -e "refuses a full run" -e "run after the review round" -e "re-checked with" -e 'Run no `loom check` between' loom/src/orchestrator/signals/cache.rs loom/src/orchestrator/signals/cache loom/src/orchestrator/signals/format/helpers.rs loom/src/verify/completion/guidance.rs
```

The `rg` prints nothing. A test that fails on text owned by skill-template or signal-blocks (the skill's G1, the exit block) is reported, never fixed: those workers run beside you, and the main agent reruns the module after all return. A compile error naming a file you do not own: wait two minutes, run once more, then report.

## Traps

- doc/loom/knowledge/mistakes/pinned-literals-ledgers-and-wiring.md, "Guidance rewrites must fit the emitted prompt budget": the standard prefix is held to an exact size. Measure with the tests_size run above; shorten your text before reporting a growth.
- doc/loom/knowledge/mistakes/doctrine-and-acceptance.md, "After Landing a Doctrine, Grep for the Phrasing It RETIRES": after the edits, search `loom/src` for "one `loom check`", "second full" and "exit 3" outside tests. Hits in commands/ and verify_selection.rs are the code stages' comments and are not yours; a hit in a prefix, a section or a guidance string is yours or another doctrine worker's: report it.
- The integration-verify reviewers still run `loom check integration-verify --criterion <n>` and a full run from a subagent is refused. Do not change those sentences (cache/blocks.rs, build/test/sandbox dimension).
- The codex section (`format/codex.rs`, and after the sibling plan `format/native_doctrine.rs`: "The gate is the orchestrator's single `loom check`") is owned by the worker lanes-readme, which rewrites that sentence (its row C5). Do not edit it.
- Rust string literals: do not rewrap a line inside a constant; the tests compare bytes.
- Plain declarative sentences; no stock phrases.
- Paste a replacement text that the brief gives as one line as one line, and when you must wrap a line, never let the text outside backticks start a line or follow an odd backtick with the word `loom`: `loom/src/orchestrator/signals/tests_doctrine_commands.rs` (read-only) reads inline code line by line and resolves every `loom` command it finds against the CLI, so a wrapped span is read as a command that does not exist.

## Report

Files changed; the exact sentences replaced; the prefix size from tests_size; every test you renamed; any failure that names a file you do not own.

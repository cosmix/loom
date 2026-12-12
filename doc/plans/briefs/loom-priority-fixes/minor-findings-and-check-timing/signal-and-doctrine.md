# Brief: signal-and-doctrine

Stage `minor-findings-and-check-timing` of `doc/plans/PLAN-loom-priority-fixes.md` (item 14). Codex terra, effort medium. Every sentence is settled below; do not redesign. Finish inside 1500 seconds.

## Rules you must follow (you cannot open CLAUDE.md or skills)

- Touch only the files under "Files you own". No git commands, no `.loom/` paths, no knowledge files.
- Plain declarative prose; never mention an AI system; no new headings or sections. Every fenced block in markdown names a language.
- Rust: functions under 50 lines, production files under 400 lines; no placeholders.
- Run only the commands under "Check commands". Never the whole test suite.

## What changes and why

The review severity `minor` no longer blocks completion: loom now records a finding whose severity, trimmed and lowercased, is exactly `minor` as a suggestion `[minor] <claim>`. Every other finding blocks, a missing or unknown severity (`unspecified`) included. Five sentences that say "every finding blocks whatever its severity" become false and are replaced here.

## Files you own (write)

- `loom/src/orchestrator/signals/v2_section_review.rs`
- `loom/src/orchestrator/signals/v2_section_tests.rs`
- `agents/loom-code-reviewer.md`
- `skills/loom-orchestration/SKILL.md`
- `skills/loom-plan-writer/references/v2-contracts.md`
- `skills/loom-code-review/SKILL.md`

## Read-only

Every other file. `README.md` states no all-severity rule and is not edited. `loom/src/orchestrator/signals/tests_size.rs` and `delegation_doctrine_contract_tests.rs` hold the size ceilings; do not edit them.

## Steps

1. `v2_section_review.rs`, `append_review_gate`: replace the sentence "Every finding blocks completion, whatever its severity; suggestions never do." (inside the `push_str` after `## Review Gate`) so the paragraph reads: "`loom stage complete` fails until the latest review round matches the current state of the worktree and no finding is open. A `minor` finding is recorded as a `[minor]` suggestion and never blocks; every other finding blocks, one whose severity is missing or unknown (`unspecified`) included. Suggestions never block." Keep the string-continuation style of the surrounding literal. Touch nothing else in the file (the dispute bullet, `REVIEW_ORDER`, `IV_REVIEW_ORDER_NOTE` and the carried-findings text stay byte-identical). Update the module doc only if it restates the old sentence.
2. `v2_section_tests.rs`, test `review_gate_block_carries_block_e_verbatim`: replace `assert!(content.contains("Every finding blocks completion"));` with two asserts: the content contains ``a `minor` finding is recorded as a `[minor]` suggestion`` and contains `no finding is open`.
3. `agents/loom-code-reviewer.md`, the `findings` bullet that holds the `severity` sentence: replace the text after "Set the one you do not use to `null`." with: "`severity` is `critical`, `major` or `minor`. Every finding except a `minor` one blocks the stage from completing, so each one must stand on its scenario or its rule; loom records a finding with neither as a suggestion, and a `minor` finding as a `[minor]` suggestion that never blocks. A missing or unknown severity blocks. Every Critical or Important item above is a finding (`critical` or `major`); a Suggestions item is a `minor` finding when it has a scenario or cites a rule." Leave the next bullet ("Suggestions never block a stage; integration-verify weighs them.") as is.
4. `skills/loom-orchestration/SKILL.md`, review item 3: replace "Findings block completion at every severity; suggestions do not." with "Findings block completion; a `minor` one is recorded as a `[minor]` suggestion." This file is at its ceiling: the earlier stage `retry-bounds` set its two caps (`ORCHESTRATION_SKILL_MAX_BYTES` in `loom/src/orchestrator/signals/tests_size.rs`, `ORCHESTRATION_SKILL_CAP` in `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`) to its byte count: measure `wc -c skills/loom-orchestration/SKILL.md` before and after; the file must not end larger than it started. If the new wording makes it larger, shorten the rest of the same item ("Fix and re-review or dispute each finding. A later `resolved`, or a judge's `dismiss` or `defer`, closes it; `uphold` leaves it open.") without dropping a rule.
5. `skills/loom-plan-writer/references/v2-contracts.md`, "Review gate" bullet: replace "Every finding blocks completion whatever its severity." with "A finding blocks completion unless its severity is exactly `minor`: loom records that one as a `[minor]` suggestion, and a missing or unknown severity blocks." The next sentence ("Each suggestion becomes a `suggestion` memory entry and never blocks.") stays.
6. `skills/loom-code-review/SKILL.md`, "Review protocol" bullet: replace "Every recorded finding blocks completion regardless of severity; suggestions do not." with "Every recorded finding blocks completion except a `minor` one, which loom records as a `[minor]` suggestion; suggestions do not block." Leave the severity table below it (it covers reviews outside the stage protocol).
7. Search for leftovers: `rg -n 'every severity|whatever its severity|regardless of severity|Every finding blocks' README.md skills agents codex commands loom/src`. Report every hit you did not edit.

## Traps

- Pinned tests that read these files: `loom/src/orchestrator/signals/tests_size.rs` (orchestration skill ceiling), `allocation_contract_tests.rs` and `tests_doctrine_v2.rs` (read the reviewer agent, the code-review skill and `v2-contracts.md`), `loom/tests/token_optimization_contracts.rs` (agent front matter). Do not edit their expectations; they must pass.
- Use the exact backtick forms above; the acceptance checks search for the literal `[minor]` in each of the four doctrine files.

## Check commands

```bash
cargo build --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::signals::v2_section orchestrator::signals::tests_size orchestrator::signals::tests_doctrine_v2 orchestrator::signals::allocation_contract_tests
rustfmt --edition 2021 loom/src/orchestrator/signals/v2_section_review.rs loom/src/orchestrator/signals/v2_section_tests.rs
wc -c skills/loom-orchestration/SKILL.md
```

## Report

Files changed; the byte size of `skills/loom-orchestration/SKILL.md` before and after; check results (command, pass and fail counts); leftovers from step 7; anything unresolved.

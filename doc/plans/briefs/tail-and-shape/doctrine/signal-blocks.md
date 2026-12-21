Read doc/plans/briefs/tail-and-shape/common.md first.

# doctrine / signal-blocks

## Problem

The text a v2 stage's signal renders and the exit block of every stable prefix repeat the retired gate order and the retired dispute wait: "run `loom check` once beside the final review", "no `loom check` runs between the last review round and it", "Ending your turn gets you replaced", a dispute wait that says nothing of a refused filing, and a replacement step that lists contract ids. Decisions E4 and E5 of common.md replace them. Two literal blocks are shared across surfaces: BLOCK-E (the orchestration skill, v2_section_review.rs, tests_doctrine_v2.rs, v2_section_tests.rs) and BLOCK-F (three stable prefixes, tests_doctrine_v2.rs). The worker skill-template writes the skill's copy of BLOCK-E at the same time from the same text. You write every other copy.

The code stages built the behaviour: the daemon starts the gate when the last worker returns, after a fix only the checks that failed run again, one `loom stage verdict <stage-id> --wait 540` after the filings confirms each filing reached loom, reports a refused one with the command to rerun and prints the verdict, and `dispute-contract` names the contracts of each replaced file itself. The installed `loom` predates this plan: read help text from the worktree's build, never from the installed binary. Confirm the last with `cargo run --quiet --manifest-path loom/Cargo.toml -- stage dispute-contract --help`: a filing with `--replacement` and no `--contract` is accepted there (decision A1, stage dispute-fast-path). If the merged flags differ from the text in blocks.md, stop and report; do not reword.

## Files you own

loom/src/orchestrator/signals/helpers.rs, loom/src/orchestrator/signals/v2_section_review.rs, loom/src/orchestrator/signals/v2_section.rs, loom/src/orchestrator/signals/tests_doctrine_v2.rs, loom/src/orchestrator/signals/v2_section_tests.rs, loom/src/orchestrator/signals/verdict_doctrine_contract_tests.rs, skills/loom-plan-writer/references/plan-template.md, skills/loom-plan-writer/references/bookend-stages.md, skills/loom-plan-writer/references/v2-contracts.md

The three references moved here from the plan-writer worker because tests_doctrine_v2.rs pins their needles and their text is the v2 gate text; rows V17 to V22 below are the plan-writer brief's former P17, P18, P20, P21 and the v2-contracts.md half of P22. The plan-writer worker never edits them.

Read only: doc/plans/briefs/tail-and-shape/common.md, doc/plans/briefs/tail-and-shape/doctrine/blocks.md (the ids E, IV, D, F and V are defined there; copy them byte for byte), the contract file loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs. Never edit the skill, the template, cache.rs, cache/blocks.rs or format/helpers.rs.

## Edit table

Find each sentinel with `rg -nF "<sentinel>" loom/src/orchestrator/signals` and read the range again before editing; the sibling plan agy-support changed this module's neighbours. Several quoted "from" texts below (G2, G3, G4, G8, X3) sit inside Rust string literals whose `\` line continuations break a sentence over several source lines and swallow the next line's indentation. The short sentinel finds the line; replace the whole sentence across the continuations and keep the continuation style of the lines around it.

| ID | Sentinel | File | Rule |
| --- | --- | --- | --- |
| G1 | const REVIEW_ORDER | v2_section_review.rs | Replace the string with E of blocks.md. Keep the doc comment above it. |
| G2 | const IV_REVIEW_ORDER_NOTE | v2_section_review.rs | Replace the string with IV of blocks.md. Replace the doc comment's second sentence ("its full `loom check` is refused until a review round is clean, so it runs last") with "its full check starts with the session". |
| G3 | const LOGIC_PROBE_BULLET | v2_section_review.rs | Apply P of blocks.md. "and before the first review round and the one `loom check`; never on a re-review" becomes "and in the same message as the first review round; never on a re-review". Add after it: "The reviewers do not wait for the probe." Replace "then paste its `## Probe Report` into the first reviewer brief that covers those files" with "then paste its `## Probe Report` into the fix worker's brief with the round's findings and into the follow-up reviewer's brief". "Integration-verify runs one over the plan's changed files in those areas before its `loom check`." becomes "Integration-verify runs one over the plan's changed files in those areas beside its reviewers." Update the doc comment above the constant ("once, before the first review round" becomes "once, beside the first review round"). Keep "once every worker that writes a logic-risk file has returned" (v2_section_tests.rs pins it). |
| G4 | for the one `loom check` | v2_section_review.rs (scoped-review bullet in append_review_gate) | "A scoped round never satisfies the gate and never ends the window for the one `loom check`; the final round is unscoped and covers the whole change." becomes "A scoped round never satisfies the gate; the final round is unscoped and covers the whole change." Keep the Rust line continuations. |
| G5 | A finding you judge wrong can be disputed | v2_section_review.rs (append_dispute_commands, first bullet) | Replace the bullet with V of blocks.md. Keep the second bullet (test-integrity events) and the third as they are. |
| G6 | const STAGE_EXIT_RULES | helpers.rs | Apply spans 1 and 2 of F in blocks.md. Every other word stays. |
| G7 | verifies every criterion itself: no | helpers.rs (append_settled_completion_rules) | Replace the line with "- `loom stage complete` verifies every criterion itself.\n" (the Rust string keeps its trailing \n). |
| G8 | Every change to a frozen file travels as a replacement | v2_section.rs (append_frozen_contract_commands) | Replace "file ONE `loom stage dispute-contract {id} --contract <contract-id> [--contract <contract-id> ...] --replacement <frozen-file>=<path> --reason "..."` naming every affected contract, with the same `--replacement` values." with "file ONE `loom stage dispute-contract {id} --replacement <frozen-file>=<path> --reason "..."` with the same `--replacement` values; loom names the contracts of each replaced file." Keep the bullet's other sentences. The earlier bullet for a contract disputed without a replacement ("--contract <contract-id> [--contract ...] --reason" and "One filing names every contract with the same cause.") stays. |
| X1 | const BLOCK_E | tests_doctrine_v2.rs and v2_section_tests.rs | Replace the constant with E of blocks.md. |
| X2 | const BLOCK_F | tests_doctrine_v2.rs | Apply spans 1 and 2 of F. |
| X3 | the replacement needle "dispute-contract s1 --contract <contract-id> [--contract <contract-id> ...] \ --replacement" | v2_section_tests.rs (test frozen_contracts_block_teaches_the_replacement_dispute) | Change the asserted text to the G8 text with the stage id s1. The test that asserts "--reason" for the contract-without-replacement bullet stays. |
| X4 | REQUIRED | verdict_doctrine_contract_tests.rs | Keep both needles, "loom stage verdict <stage-id> --wait 540" and "again while it prints `pending`" (F and V carry both). Add a third needle, "reports a refused filing with the command to rerun" (D of blocks.md). Append "Ending your turn gets you replaced" to RETIRED (it has two entries at the stage base). Rename the doc comment's claim to "tell the agent to file its disputes and then run the verdict wait once, which reports a refused filing and prints the verdict". |
| X5 | the needles of verdict_completion_doctrine_agrees_across_every_surface | tests_doctrine_v2.rs | For skills/loom-plan-writer/SKILL.md and references/v2-contracts.md change the needle "lets the daemon complete the stage without a session" to "while the session that waited keeps waiting" (the plan-writer worker writes it as H1 of blocks.md, row P22). Keep the orchestration-skill needle "lets the daemon complete a passing tree" and the prefix needle. In the `stale` list add "a failing rerun starts a fresh session", built with `concat!` split in the middle. Update the doc comment above the test: a verdict that changes nothing lets the daemon complete the stage while the waiting session is kept. |
| V17 | refuses a full run earlier | skills/loom-plan-writer/references/plan-template.md (integration-verify stage text) | Replace the BUILD & TEST sentence with R-IV below. In the LOGIC PROBE line, "before the reviewers, one logic prober ... its ## Probe Report goes into exactly one first-round reviewer brief, the reviewer covering those files" becomes "beside the first review round, one logic prober ... its ## Probe Report goes into the fix worker's brief and the follow-up reviewer's brief". |
| V18 | loom refuses it earlier | skills/loom-plan-writer/references/bookend-stages.md ("Build & test" bullet and "Logic probe" bullet) | Replace "The full `loom check integration-verify` runs once, after a review round has returned with no open finding; loom refuses it earlier, and fix rounds use `--criterion <n>` and `--static`." with "The daemon starts the gate with the stage session; its failures and the first review round's findings go to one fix worker together, and `loom stage complete` confirms once by running every check on the final tree." In the Logic probe bullet, "before the code review, one logic prober ... goes into exactly one first-round reviewer brief, the reviewer covering those files" becomes "beside the code review, one logic prober ... goes into the fix worker's brief and the follow-up reviewer's brief". In the Build & test bullet add: "the repository's unscoped lint, typecheck and build run here and in no standard stage". Keep the words "performance" and "build/test/sandbox" (tests_doctrine_v2.rs pins them) and do not add "test coverage". |
| V20 | beside the final review round | skills/loom-plan-writer/references/v2-contracts.md (Section 6, bullet "Review order.") | Replace the first sentence ("Format the tree, then run one `loom check <stage-id>` beside the final review round; fix every finding ... then complete.") with R-ORDER below. Keep the rest of the bullet. |
| V21 | Dispute in batches. | skills/loom-plan-writer/references/v2-contracts.md (Section 6) | Replace the bullet with R-BATCH below. |
| V22 | then waits with `loom stage verdict` | skills/loom-plan-writer/references/v2-contracts.md (Section 5, bullet "Disputes.") | Replace "files every dispute it has, then waits with `loom stage verdict <stage-id> --wait 540` (in the foreground, with a shell-call timeout longer than the wait; again while it prints `pending`) and continues with what it prints; a session that ends its turn instead is replaced" with DS of blocks.md; then apply H1 and H2 of blocks.md to "lets the daemon complete the stage without a session when the committed tree" and to "; every other verdict reaches the waiting session ... starts a fresh session with the verdict.". tests_doctrine_v2.rs's needle moves (X5) to "while the session that waited keeps waiting", which H1 carries word for word. After the edit `rg -nF -e "without a session" -e "starts a fresh session with the verdict" skills/loom-plan-writer/references/v2-contracts.md` prints nothing. |
| V23 | the necessity test in ../SKILL.md | skills/loom-plan-writer/references/plan-template.md (the opening paragraph) | The plan-writer worker deletes the Stage Necessity Test (its row P3), and this sentence names it in lower case, so a search for the heading misses it. Replace "add stages only when the necessity test in ../SKILL.md requires them." with "add stages only when the change is too large for one session; the shape rule in ../SKILL.md Section 5 says how to split it." |
| V24 | dependencies: ["knowledge-bootstrap"] | skills/loom-plan-writer/references/plan-template.md (the example implementation stage) | Decision D4. Directly under the line `dependencies: ["knowledge-bootstrap"]` of the example stage add one comment line at the same indentation: `# dependency_why: { <dependency id>: "<one sentence>" }  only for a dependency that itself depends on an implementation stage: what this stage needs from that stage's finished work`. It is a comment because the example's only dependency is a knowledge stage, which needs no reason. Confirm the key's spelling as blocks.md, id SH, says. |

## Replacement texts for V17 to V22

### R-IV (plan-template.md, BUILD & TEST sentence of the integration-verify description)

```text
BUILD & TEST (zero tolerance — fix ALL warnings/errors): the daemon starts the gate with the session; read it with `loom check integration-verify`, and send its failures and the first review round's findings to one fix worker together. After a fix only the checks that failed run again, and `loom stage complete` confirms once by running every check on the final tree. It carries the full suite, lint as errors and the build; a specific test's proof goes in stdout_contains on the full-suite criterion, not a second filtered run.
```

### R-ORDER (v2-contracts.md Review order)

```text
Format the tree. The daemon starts the gate when the last worker returns, and the review runs beside it; after a fix only the checks that failed run again. Fix every finding and failed criterion in one fix worker, run `loom check <stage-id> --static`, re-review the changed files, then complete.
```

### R-BATCH (v2-contracts.md Dispute in batches)

```text
- **Dispute in batches.** File one `dispute-findings` per review round with every disputed finding in it, and file every other dispute the stage has, each kind with its own command, one after another: each filing costs a judge session. Then one `loom stage verdict <stage-id> --wait 540` covers every filing and its verdict.
```

## Pins that change with the text

| Test | What it pins | Change |
| --- | --- | --- |
| tests_doctrine_v2.rs block_e_agrees_across_every_surface | BLOCK_E in the v2 review gate and in the skill; "ONE fix worker before ONE re-review on the follow-up model" in both | X1. The skill copy is written by skill-template; the test passes when both are done. |
| tests_doctrine_v2.rs block_f_agrees_across_every_surface | BLOCK_F in the three stable prefixes | X2 with G6. |
| tests_doctrine_v2.rs verdict_completion_doctrine_agrees_across_every_surface | "loom reruns completion on your last-completed tree" in the standard prefix; "lets the daemon complete the stage without a session" and "lets the daemon complete a passing tree" in the plan-writer and orchestration surfaces | X5. F span 2 keeps the first phrase; the two plan-writer needles move because the daemon keeps the session that waited. |
| v2_section_tests.rs | BLOCK_E verbatim; "File every dispute from one review round in one command"; "`loom stage verdict s1 --wait 540`"; "once every worker that writes a logic-risk file has returned" | X1, X3. V keeps the other three. |
| verdict_doctrine_contract_tests.rs | Every prefix and the v2 signal name the verdict wait | X4. |
| exit_doctrine_contract_tests.rs | The standard prefix states "A refused commit never stops a filing" and "it outranks a plan instruction" and stays under 8219 bytes | None by you. F keeps both phrases. The worker ceilings resets the byte constant. |
| tests_doctrine_gate.rs | "no `loom check` runs between the last review round and it" | gate-text rewrites the test for G7. |

## Byte ceilings

You own none. F makes the standard prefix shorter than at the stage base; the worker ceilings measures it after the wave. Report the prefix change: run the check below and quote the `regrew` line if it appears.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_commands
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_v2
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::v2_section_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::verdict_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::exit_doctrine_contract_tests
rustfmt --edition 2021 --check loom/src/orchestrator/signals/helpers.rs loom/src/orchestrator/signals/v2_section_review.rs loom/src/orchestrator/signals/v2_section.rs loom/src/orchestrator/signals/tests_doctrine_v2.rs loom/src/orchestrator/signals/v2_section_tests.rs loom/src/orchestrator/signals/verdict_doctrine_contract_tests.rs
rg -nF -e "beside the final review" -e "once beside" -e "Ending your turn gets you replaced" -e "returns its verdict" loom/src/orchestrator/signals/helpers.rs loom/src/orchestrator/signals/v2_section_review.rs loom/src/orchestrator/signals/v2_section.rs
```

markdownlint-cli2 on the three references is part of the check: `web/node_modules/.bin/markdownlint-cli2 skills/loom-plan-writer/references/plan-template.md skills/loom-plan-writer/references/bookend-stages.md skills/loom-plan-writer/references/v2-contracts.md`.

The `rg` prints nothing (the retired phrase "Ending your turn gets you replaced" lives only in the RETIRED list of X4, split as the file does). The block-E test needs the skill's copy: if it fails only on "skills/loom-orchestration/SKILL.md", wait two minutes, run once more, then report. A failure in a file another worker owns is reported, never fixed.

## Traps

- doc/loom/knowledge/mistakes/doctrine-and-acceptance.md, "A Checker That Enumerates Forbidden Strings Must Not Contain Them Contiguously": write retired phrases with `concat!` split mid-phrase, as tests_doctrine_blocks.rs does.
- Rust string literals: line continuations (a trailing backslash) swallow the next line's indentation. Keep every continuation as the file writes it; do not rewrap.
- BLOCK_F is one literal on one line; its quotes stay escaped. Both copies (helpers.rs and tests_doctrine_v2.rs) are compared byte for byte.
- No function over 50 lines and no file over 400 lines (loom/tests/maintainability.rs). These edits shorten text; if a file grows, extract.
- Plain declarative sentences; no stock phrases.
- Paste a replacement text that the brief gives as one line as one line, and when you must wrap a line, never let the text outside backticks start a line or follow an odd backtick with the word `loom`: `loom/src/orchestrator/signals/tests_doctrine_commands.rs` (read-only) reads inline code line by line and resolves every `loom` command it finds against the CLI, so a wrapped span is read as a command that does not exist.

## Report

Files changed; the exact sentences you replaced; the `regrew` or size output if any; every failure that names a file you do not own; any spelling you corrected after reading the merged `--help`.

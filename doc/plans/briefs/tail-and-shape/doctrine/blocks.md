Read doc/plans/briefs/tail-and-shape/common.md first.

# Shared texts of the doctrine stage

Read doc/plans/briefs/tail-and-shape/common.md first. This file holds the exact text that more than one worker writes. Copy it byte for byte: tests compare it across surfaces. Every other brief names a text here by its id.

A worker that finds the tree contradicts a sentence below stops and reports; it does not reword it.

## G1: the gate paragraph (decision E4, the gate rule)

Used in: the orchestration skill (Rule 4) and the standard stable prefix constant ORCHESTRATOR_GATE. Plain text, no bold markup, so the two copies share these bytes. The prefix constant appends one more sentence after it, because tests_doctrine_gate.rs pins it: "The full suite runs only through `loom check`, never a bare runner." The skill does not carry that sentence.

```text
The gate runs itself. When your last worker returns, the daemon starts the stage's gate. After a fix, only the checks that failed run again (failed tests by name where the runner names them), and a check that passed is not run again in this stage attempt. `loom check <stage-id>` returns the gate's current result and runs nothing on an unchanged tree; `loom check <stage-id> --rerun` runs every check. A failed report prints the failing output and the recorded causes that match it: read both before you brief a fix. Never run a check while a worker is out.
```

## E: BLOCK-E, the review order (decision E4)

Used in: the orchestration skill, the REVIEW_ORDER constant of v2_section_review.rs, the BLOCK_E constant of tests_doctrine_v2.rs and of v2_section_tests.rs. One line, no wrapping.

```text
**Review order (plan v2):** the gate runs itself and the review runs beside it. One fix worker handles all findings and failed criteria; when it returns, the daemon starts the gate again and only the checks that failed run. Read `loom check <stage-id>` and run `loom check <stage-id> --static` after each fix round and before the commit, then one re-review on the follow-up model, then complete. `loom stage complete` verifies every criterion from the recorded results. After the final round, code edits including formatting need re-review. Prose markdown outside skills/, agents/, commands/, loom-hooks/, tests and fixtures needs none; comment-only and blank lines need none on an unchanged base. Block comments and every other edit need re-review. Commits do not change it.
```

## IV: the integration-verify note (decision E4)

Used in: IV_REVIEW_ORDER_NOTE of v2_section_review.rs.

```text
Integration-verify differs in one step: the daemon starts its gate with the session, and the failures it reports and the first review round's findings go to one fix worker together; after a fix only the checks that failed run. On completion one confirming run executes every check on the final tree unless a run that executed every check already passed on it. Then `--static`, the commit and `loom stage complete`.
```

## D: the dispute wait sentence (decisions A2 and E5)

Every surface that tells a session how to dispute carries this sentence after the filing instruction, with the stage id spelt as the surface spells it (`<stage-id>`, `{stage_id}` or `s1`). The doctrine contract `dispute_doctrine_waits_once_for_filing_and_verdict` requires the phrase "reports a refused filing with the command to rerun" on the template, the orchestration skill, the three stable prefixes and both review gates. A dispute command inside a stage session is relayed after it exits, so its filing reaches the daemon only after it exits; no surface says it prints the verdict.

```text
It waits for your filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict; run it again while it prints `pending`.
```

## F: BLOCK-F, when the stage cannot finish (decision E5)

Used in: STAGE_EXIT_RULES of helpers.rs and BLOCK_F of tests_doctrine_v2.rs. The text is a Rust string literal: the quotes around the block reason stay escaped as they are at the stage base. Only two spans change; every other word stays.

Span 1, the dispute-contract clause. The merged CLI accepts a filing with `--replacement` and no `--contract` (decision A1, stage dispute-fast-path); every doctrine text of this stage teaches that form, and `--contract <id>` stays only where a contract is disputed without a replacement. At the stage base it reads: dispute-contract, then in parentheses "(repeat `--contract <id>`; `--replacement <file>=<path>` for frozen files)" (with the backticks). It becomes:

```text
`dispute-contract` (`--replacement <file>=<path>` for each frozen file you replace; loom names that file's contracts)
```

Span 2, the filing and waiting sentences. At the stage base they run from "File each kind with its own command (a round's findings in one), then run" through "completes on a pass." They become:

```text
File each kind with its own command (a round's findings in one), one after another, then run `loom stage verdict <stage-id> --wait 540` once, in the foreground, shell timeout above 540 s. It waits for your filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict; run it again while it prints `pending`. If the verdict changes nothing, loom reruns completion on your last-completed tree and completes on a pass.
```

## S: dispute step of the review loop (decision E5)

Used in: the orchestration skill, review-loop step 4. It replaces step 4 from "File every dispute you have" through "lets the daemon complete a passing tree." The sentence that starts "A fourth dispute of one kind" stays.

```text
4. File every dispute you have, each kind with its own command, one after another; a round's findings in one:
   `loom stage dispute-findings <stage-id> --finding <id> ... --reason "..."`.
   Then run `loom stage verdict <stage-id> --wait 540` once, in the foreground, with a shell-call timeout above the wait. It waits for your filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict; run it again while it prints `pending`. A verdict that upholds no finding lets the daemon complete a passing tree.
```

## V: the review gate's dispute bullet (decision E5)

Used in: append_dispute_commands of v2_section_review.rs. The first bullet becomes (the Rust line continuations stay as the file writes them; {stage_id} is the format argument already there):

```text
- A finding you judge wrong can be disputed instead of fixed: `loom stage dispute-findings {stage_id} --finding <id> ... --reason ...`, repeating `--finding` for each finding. File every dispute from one review round in one command and every other dispute you have with its own command, one after another. Then run `loom stage verdict {stage_id} --wait 540` once, in the foreground, with a shell-call timeout longer than the wait. It waits for your filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict; run it again while it prints `pending`. A verdict that upholds no finding lets loom rerun the completion of the tree your latest `loom stage complete` ran on and complete the stage if it passes.
```

## W: one worker per independent piece, short form (decision E2)

Used in: the template (Rule 6 bullet), the orchestration skill (Rule 7 point 3, with the BLOCK_B constant). The full form lives only in the plan-writer skill.

Template Rule 6 bullet:

```text
- ONE WORKER PER INDEPENDENT PIECE: pieces that can run at the same time each get a worker; two pieces share a worker only when they run in order, edit one file, or one is the mechanical companion of the other. Two subagents never write one file.
```

Orchestration Rule 7 point 3, opening sentence. At the stage base it reads "EVERYTHING BEYOND POINT 1 IS DELEGATED, to as FEW subagents as the work allows, at the CHEAPEST tier that can do the piece. Size each assignment so the subagent typically finishes under about 400,000 tokens, and never split below what that needs: every extra spawn pays the boot cost again. Pick PER SUBAGENT by what that piece needs". It becomes:

```text
EVERYTHING BEYOND POINT 1 IS DELEGATED, one worker per independent piece, at the CHEAPEST tier that can do the piece. Pieces that can run at the same time each get a worker; two pieces share a worker only when they must run in order, edit one file, or one is the mechanical companion of the other. A spawn costs about 28,000 tokens of boot and a brief: small beside a stage, and never the reason to make one worker do two independent pieces in turn. Split a worker expected to run past about 30 minutes; keep each under about 400,000 tokens. Pick PER SUBAGENT by what that piece needs
```

The template's closing paragraph of Rule 7: "as few subagents as possible at the cheapest capable tier" becomes "one worker per independent piece at the cheapest capable tier".

## L: lane sentences (decision E3, the lanes and ladders)

Floor lanes: `haiku`, `codex luna`, `codex terra`, `agy helium`. gpt-6-luna takes mechanical work only: scaffolding, very small and easy unit tests, boilerplate, minor UI layout fixes. gpt-6.3-astra is reached when the lower GPT tiers have failed the piece, or when the user or the plan asks for it; it is never a starting tier otherwise. Ladders, one rung up on the unit's own provider: Claude haiku, sonnet, opus; Codex luna, terra, sol, astra; agy helium, neon, carbon.

- Orchestration Rule 7 point 3 and BLOCK_B: "gpt-6.3-astra or gpt-6-luna only when the user or the plan asks" becomes "gpt-6-luna for mechanical work only (scaffolding, very small and easy unit tests, boilerplate, minor UI layout fixes); gpt-6.3-astra when the lower GPT tiers fail the piece, or when the user or the plan asks". In the sentence that routes work to sonnet when a lane is unavailable, luna joins terra and sol. At the stage base it reads "terra- and sol-tier work goes to sonnet" and becomes "terra-, luna- and sol-tier work goes to sonnet"; once the sibling stage agy-lane-guidance has merged it reads "terra-, sol-, helium- and neon-tier work goes to sonnet" and becomes "terra-, luna-, sol-, helium- and neon-tier work goes to sonnet". Find it with `rg -nF "tier work goes to sonnet"`; the same sentence stands in references/codex-implementers.md (plan-writer worker, row P27). Where a fallback ladder reads "terra then sol" it reads "luna, terra, sol, then astra".
- Template Rule 7 table row for the native worker: "gpt-6.1-terra; gpt-6.2-sol for substantial units; gpt-6.3-astra or gpt-6-luna only on explicit request" becomes "gpt-6-luna for mechanical work only; gpt-6.1-terra; gpt-6.2-sol for substantial units; gpt-6.3-astra when the lower tiers fail or on explicit request".
- A row above the floor states why in its Tier cell as `(why: <reason>)`.

## N: native units and the ladder (decision E3)

Replaces every sentence that says native workers write first implementations only. Two forms.

Long form (orchestration Rule 7 point 4 and BLOCK_B). At the stage base the span runs from "Native workers write" through "applies only to a job that returned no usable work." It becomes:

```text
A native unit whose own attempt fails its checks, or that returned no usable work, is started again one rung up on its own provider (Codex luna, terra, sol, astra; agy helium, neon, carbon) with its partial work, its report and the failing output; a unit leaves its provider only when the provider has no room (ceiling, throttle, quota), and one that fails at the top rung of its ladder is an exception for the main agent and enters no other provider. A failing test, failed criterion or review finding in code a native worker wrote, found after its unit returned, starts at sonnet and never returns to that lane.
```

Short form, where the text is a parenthesis or a list item ("first implementations only" in the README, the plan-writer skill's agy sentence, the agy section's shared-rules list): "first implementations only" becomes "a failed unit moves up its own provider's ladder; fixes of returned work go to a Claude worker".

Section form (the Codex and agy sections of the stage signal, where the sentence runs after the scope sentence): "Codex writes first implementations only: a failing test, failed criterion or review finding in code codex wrote goes to a Claude fix worker (`loom-software-engineer`, then the ladder), never back to codex." becomes:

```text
A unit whose own attempt fails its checks goes one rung up on its own provider (luna, terra, sol, astra) with its partial work, its report and the failing output. A failing test, failed criterion or review finding in code codex wrote, found after its unit returned, goes to a Claude fix worker (`loom-software-engineer`, then the ladder), never back to codex.
```

The agy section reads the same with "agy", "helium, neon, carbon" and "code agy wrote".

## SH: plan shape sentences (decision E1)

In the shape rule, "A stage depends on another implementation stage only when its own tests must call that stage's finished behaviour. Name the behaviour in the plan prose beside the edge." is replaced by:

```text
A stage depends on another implementation stage only when it needs that stage's finished work: behaviour its own tests call, or output its own text quotes. A dependency that makes the plan deeper than two states (a stage that waits for a stage that itself waits for another) carries a reason in the stage key `dependency_why`: a map from the dependency's id to one sentence naming what the dependent stage needs from the dependency's finished work (behaviour its tests call, or output its text quotes). `loom plan verify` warns on a missing or blank reason and on a key that is no dependency of the stage, prints the reason beside the edge, and `--strict` fails the warning; the remedies are to state what the stage needs or to move the shared file or type into the skeleton stage.
```

and this paragraph follows the paragraph about a change too large for one stage:

```text
A stage owns one checkout and everything a project keeps in it (installed dependencies, build output, caches, test data), and its workers share that. Add a worker when pieces can share a checkout. Add a stage beside it when they would fight over it (a port, a test database, a generated file).
```

The worker confirms the key's spelling and the warning against `cargo run --quiet --manifest-path loom/Cargo.toml -- plan verify --help` and a small fixture plan before writing it, and reports a difference.

## A: acceptance scoping (decision E6)

Used in: the plan-writer skill (Section 6) and references/verification-rules.md (the per-stage gate coverage paragraph). It reverses the rule that told an author to copy every repo-wide gate into each stage. The examples come in four ecosystems.

```text
A standard stage's acceptance lists checks scoped to what the stage touches: its own tests, selected by file, name, target or package as the project's runner allows, and the project's lint, typecheck and build in a scoped form where the tool can scope (to the changed files or to the stage's package). Examples: Rust `cargo test --lib <module>::` and `cargo clippy -p <crate>`; TypeScript `bunx vitest run <path>`, `bunx eslint <files>` and `bunx tsc --noEmit -p <package tsconfig>`; Python `uv run pytest <file>` and `uv run ruff check <files>`; Go `go test ./<pkg>/...` and `go vet ./<pkg>/...`. The unscoped gates (the full suite, and the repository's lint, typecheck and build over the whole repository) are listed in integration-verify only, and so is a tool that cannot scope. A scoped command covers every file the stage owns: a subset that leaves one of them out under-covers it.
```

## P: the logic probe beside the first review round (decision E7)

Used in: review-loop step 0 of the orchestration skill, LOGIC_PROBE_BULLET, references/logic-probe.md. The first review round starts in the same message as the probe, when the last writing worker returns; it does not wait for the probe's report. The report goes to the fix worker with the round's findings and to the follow-up reviewer, never to the first-round reviewers. Trap, stated in logic-probe.md: the prober's scope is snapshotted and restored, so a stray prober write can change the tree under a review or a gate job that is running; restore the moment the prober returns, dismiss a finding that cites a line the restore removed, and read `loom check <stage-id>` again when the gate job ended with a tree-moved error.

## CP: what completion does (decision E4)

Replaces "verifies every criterion itself and runs again only what a change can affect" (orchestration Rule 4) and the kept-pass sentences of the usage skill and the README:

```text
`loom stage complete` verifies every criterion itself from the recorded results: a check that passed is held, a check that failed or has no result runs again, and the completion checks run on the committed tree.
```

## DS, H1 and H2: the dispute wait and the held completion in prose surfaces (decisions E5 and A3)

Used in: the plan-writer skill (Section 9) and references/v2-contracts.md (Disputes bullet), which are written by two workers from these texts.

### H1 (Disputes bullet and Section 9: the held completion keeps the waiting session)

Replaces "lets the daemon complete the stage without a session when the committed tree" in both files:

```text
lets the daemon complete the stage while the session that waited keeps waiting, when the committed tree
```

### H2 (the same two places: what a pass and a failure do)

Replaces "; every other verdict reaches the waiting session through `loom stage verdict` (a fresh session starts only when none waits), and a failing rerun starts a fresh session with the verdict." in both files:

```text
; a passed rerun ends the waiting session, and a failing or unstartable one resumes it with the failures; every other verdict reaches the waiting session in place, and a fresh session starts only when none waits.
```

### DS (Disputes bullet and Section 9)

```text
files every dispute it has, each kind with its own command, one after another, then runs `loom stage verdict <stage-id> --wait 540` once, in the foreground, with a shell-call timeout longer than the wait. It waits for the filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict; run it again while it prints `pending`. The session continues with what it prints
```

# Brief: d1-doctrine-budgets

> README hand-over: `README.md` is not in this stage's `files:`. Do not edit it. Where this brief names a README sentence, put the old and new text in your report instead; the plan's `knowledge-distill` stage applies every README sentence once all stages have merged.

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`, Design item 12. Wave A, codex terra (text sync; every sentence is pinned below). No dependency inside the stage.

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Plain declarative prose. Every fenced block in markdown names a language. No attribution to any AI system. Do not touch any other sentence of these files; other stages edit other sentences of the same files at other times.
- Finish inside 1500 seconds.
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## Files you own

- skills/loom-orchestration/SKILL.md, skills/loom-plan-writer/references/v2-contracts.md,
  skills/loom-plan-writer/SKILL.md, loom/src/orchestrator/signals/tests_size.rs,
  loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs

## What changed in the product (so the sentences are true)

- An agent may file at most 3 disputes of each kind and at most six agent-filed disputes across all kinds (`dispute-criteria` with any `--field`, `dispute-findings`, `dispute-contract`, `dispute-integrity`, and `dispute-criteria --field impact-tests`). `freeze-refusal` is filed by loom, is not counted in the six and keeps its own budget of three. A filing past either limit sends the stage to `NeedsHumanReview`. Every filed dispute prints a `Dispute budget:` line with what is left.
- Every failed `loom stage complete` run counts against a stage-wide limit of eight; a failed `loom check` run counts only when its failure repeats the previous failed run's (same failing criteria, same text apart from durations). The seventh and the eighth counted run print a `Run limit:` notice; the eighth parks the stage for an operator.
- Full-change review rounds (a round that covers the whole change, not a scoped one) are counted as they are recorded; the fourth counted round that still leaves a finding open parks the stage. `loom stage review status <stage-id>` prints `Review budget:`.
- `loom stage human-review <stage-id> --approve` and `loom stage reset` release the run limit, the review limit and every dispute budget; `loom stage retry` releases the run limit and the review limit.

## Steps

1. README.md, the dispute section paragraph that ends "Each kind has its own budget of three disputes per stage.": replace that last sentence with: `Each kind has its own budget of three disputes per stage, and a stage files at most six agent-filed disputes across all kinds (`freeze-refusal`, which loom files, is outside the six and keeps its budget of three). A filing past either limit sends the stage to `NeedsHumanReview`, and every dispute command prints what is left.`
2. README.md: directly after that paragraph add one paragraph that starts `**Run limits.**` and says, in the order of the bullets above, the failed-run limit (eight; the check-repeat rule; the `Run limit:` notice at seven and eight), the review limit (four counted full-change review rounds with a finding open; scoped rounds are not counted; `loom stage review status` prints the budget) and what releases them (approve and `loom stage reset` release everything; `loom stage retry` releases the run and review limits). Keep it under 120 words.
3. README.md: the command list line `loom stage review status|integrity <stage-id> ... # Plan version 2: review rounds and open findings; test-integrity events` gains `; the review budget` after `open findings`. Keep the column alignment of that code block.
4. skills/loom-orchestration/SKILL.md: replace the sentence `A fourth dispute of a kind means `NeedsHumanReview`.` with `A fourth dispute of one kind, or a seventh agent-filed dispute across all kinds, means `NeedsHumanReview`; every dispute command prints what is left.` In the same file, in the paragraph that says `In a plan version 2 stage `loom stage complete` enforces condition (3)`, add one sentence at its end: `Loom bounds the loops: the eighth counted failed completion run (a failed `loom check` run counts only when its failure repeats the previous failed run's) and the fourth full-change review round that leaves a finding open park the stage for an operator; scoped review rounds are not counted, `loom stage review status <stage-id>` prints the review budget, and a `Run limit:` notice names the count on the seventh and eighth.`
5. skills/loom-plan-writer/references/v2-contracts.md: replace `A stage may file 3 disputes of each kind; an exhausted budget sends it to human review.` with `A stage may file 3 disputes of each kind and at most six agent-filed disputes across all kinds; an exhausted budget sends it to human review, and each filing prints what is left.`
6. Sweep: run `rg -n -i 'budget|disputes? of each|failed run|review round' README.md skills agents codex commands CLAUDE.md.template AGENTS.md.template`. Any other sentence that states a dispute budget, a failed-run count or a review-round count and is now false: fix it in a file you own, or list it in your report when the file is not yours.

7. From stage `approve-and-reachable-dispute` (merged before this stage; it added `--field reachable` and the `[reachable n]` gap label to the product): `skills/loom-plan-writer/SKILL.md`, the paragraph that starts "A criterion that FAILS for a reason the stage's diff cannot touch is a PLANNING defect": in `[--field acceptance|wiring|wiring-tests|artifacts]` insert `|reachable` after `artifacts`; "`--field` picks the wiring, wiring-tests or artifacts list, and `loom stage complete` labels a failure `[criterion n]`, `[wiring n]`, `[wiring_tests n]` or `[artifact n]`" becomes "`--field` picks the wiring, wiring-tests, artifacts or reachable list, and `loom stage complete` labels a failure `[criterion n]`, `[wiring n]`, `[wiring_tests n]`, `[artifact n]` or `[reachable n]`". Change nothing else in that paragraph.
8. From the same stage: `skills/loom-plan-writer/references/v2-contracts.md`, the zero-test guard table row: "(with `--field` for a wiring or wiring-tests entry)" becomes "(with `--field` for a wiring, wiring-tests, artifacts or reachable entry)".
9. Size ceiling. `skills/loom-orchestration/SKILL.md` is capped by two tests: `ORCHESTRATION_SKILL_MAX_BYTES` in `loom/src/orchestrator/signals/tests_size.rs` and `ORCHESTRATION_SKILL_CAP` in `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs` (both `25_600` at the base, where the file is 25,597 bytes). After steps 4 and 6, run `wc -c skills/loom-orchestration/SKILL.md` and set both constants to exactly that number, written with an underscore thousands separator (`25_998` style). Change nothing else in either test file. Expected value: about 26,000.

## Check commands

```bash
rg -qF "seventh agent-filed dispute across all kinds" skills/loom-orchestration/SKILL.md
rg -qF "six agent-filed disputes across all kinds" skills/loom-plan-writer/references/v2-contracts.md
rg -qF "[reachable n]" skills/loom-plan-writer/SKILL.md
rg -qF "artifacts or reachable entry" skills/loom-plan-writer/references/v2-contracts.md
cargo check --manifest-path loom/Cargo.toml --lib --tests
```

## Report

Each sentence changed with its file; sentences found by the sweep and what you did; anything unresolved.

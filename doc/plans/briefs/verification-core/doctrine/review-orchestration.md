# Worker: review-orchestration (topics A, B, C, D, F for the orchestration skill; topic B for the review texts)

Read `doc/plans/briefs/verification-core/common.md` (rules 1, 2, 5; decisions D2.1, D2.3, D2.4), then `doc/plans/briefs/verification-core/doctrine/blocks.md` (T3, T4), then this brief. You never spawn subagents and you touch only the files below. Compile and test your own files only. Run no git command.

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you.

## Files owned

`skills/loom-orchestration/SKILL.md`, `agents/loom-code-reviewer.md`, `skills/loom-plan-writer/references/v2-contracts.md`, `loom/src/orchestrator/signals/v2_section_review.rs`, `loom/src/orchestrator/signals/section_formatters.rs`, `loom/src/orchestrator/signals/generate_feedback_tests.rs`, `loom/src/orchestrator/signals/v2_section_tests.rs`, `loom/src/orchestrator/signals/tests_doctrine_v2.rs`.

## Edits

Find each sentinel with `rg -nF` in the file named; read the passage again; apply the replacement. Plan 1 may have reworded a sentence: apply the same replacement to the clause that states the same rule, and report it. `BLOCK_E` (the `**Review order (plan v2):**` paragraph, shared by `helpers.rs`, the orchestration skill and two test constants) and `BLOCK_B` stay untouched.

### skills/loom-orchestration/SKILL.md

| # | Sentinel (find) | Replacement |
| --- | --- | --- |
| O1 | `it fails until a recorded review round matches the worktree and no finding is open` | `it fails until every changed file is covered by a recorded review round at its current content, one unscoped round is recorded and no finding is open` |
| O2 | `` the fourth full-change review round that leaves a finding open park the stage for an operator; scoped review rounds are not counted, `loom stage review status <stage-id>` prints the review budget, `` | `` the fourth counted review round over one file that leaves a finding open park the stage for an operator (an unscoped round counts for every file, a scoped round for the files it lists); `loom stage review status <stage-id>` prints the review budget and the files due, `` |
| O3 | `A scoped round never satisfies the review gate` (plan 1 leaves `A scoped round never satisfies the review gate; the final round is unscoped.` or the same with the one-check window) | `A scoped round covers the files it lists. The gate needs every changed file covered at its current content and one unscoped round, so after a fix a round scoped to the files the fix changed is enough; its reviewer reads the callers of what changed.` Replace the whole sentence including its tail. |
| O4 | `tree match and changed files` | `the files due for review and the files covered`. The next clause `Review changed files and findings;` becomes `Review the files due and the open findings;` |
| O5 | `the latest` at the end of a line, followed on the next two lines by `well-formed round matches the current change fingerprint, and no finding, own or carried, is` and `open.` (item 8 of the list under What loom stage complete checks) | `every changed file is covered by a well-formed round at its current content, one well-formed unscoped round exists, and no finding, own or carried, is open.` |
| O6 | `Test workers' code and module when confident it is ready; never the full suite. The gate runs it.` (coordinator role block) | `` Workers test their code with `loom test -- <command>`, never the full suite: a standard stage's gate runs it and loom refuses a full run there. The same holds for the main agent's own test runs. `` The next sentence about integration-verify and `never a bare runner` stays. |
| O7 | `1. Acceptance criteria. A criterion whose test runner selected zero tests fails.` | Keep that sentence and append T4 of blocks.md condensed to this text: |

O7 text, appended after the sentence of its sentinel:

```text
In a standard stage the criteria run at the same time, each holding one check slot (at most `ceilings.check_commands` slots, default 4; `loom config -k ceilings.check_commands <n>`). They share the stage's checkout and whatever the project's tools keep there, and `setup` prefixes each criterion, so it runs several times at once. A criterion that needs a shared service (a database, a port, a device) carries `exclusive: true` in the extended form and runs alone, as `pytest tests/test_store.py`, `go test ./store/...` or `bun test store.test.ts` would. Integration-verify criteria run one at a time. A wait for a slot counts against no timeout; `loom config --list` shows how long gate jobs waited.
```

The skill stands exactly at its pinned ceiling (27,730 B at 1d0bfb57d) and grows by about 1.2 KB (to about 28,900 B). The bytes come from a raise the plan states and the ceilings worker writes after you return; trim no other passage and add no text beyond the table. Run `wc -c skills/loom-orchestration/SKILL.md` before and after and report both.

### agents/loom-code-reviewer.md (the file does not grow: `wc -c` before and after)

| # | Sentinel (find) | Replacement |
| --- | --- | --- |
| A1 | ``  a scoped round never satisfies the review gate, and its `resolved` `` | ``  a scoped round covers only those files, and its `resolved` `` |
| A2 | `On a re-review your brief names the files changed since the previous round and the open findings. Review those files and check every open finding.` | `On a re-review your brief names the files due for review and the open findings. Review those files and their callers, and check every open finding.` |

### skills/loom-plan-writer/references/v2-contracts.md

| # | Sentinel (find) | Replacement |
| --- | --- | --- |
| V1 | `no well-formed review round; the worktree changed since the latest round; any finding open` (a table cell) | `no well-formed unscoped round; a changed file due for review; any finding open` |
| V2 | `` it records findings but never satisfies the gate, and `loom stage review status` labels it. `` | `` it records findings and covers those files. The gate fails until every changed file is covered by a review round at its current content, one unscoped round is recorded and no finding is open; `loom stage review status` labels a scoped round and lists the files due for review. `` |
| V3 | `` A re-review covers the files changed since the previous round plus the open findings; its brief carries the output of `loom stage review status <stage-id>`. `` | `` A re-review covers the files `loom stage review status <stage-id>` lists as due plus the open findings, in a round scoped to them; its brief carries that output and the reviewer reads the callers of what changed. `` |
| V4 | `changes the change fingerprint and needs another round` | `makes the edited files due, and a round scoped to them covers them` |

Also search `rg -n -i 'full-change|park|four .*round|scoped' skills/loom-plan-writer/references/v2-contracts.md`: a sentence that states the park rule or says a scoped round counts for nothing gets the T3 wording.

### loom/src/orchestrator/signals/v2_section_review.rs (string literals with `\` line continuations; keep them)

| # | Sentinel (find) | Replacement |
| --- | --- | --- |
| G1 | `fails until the latest review round matches the current state of the worktree and no finding is open` (split over two source lines) | `fails until every changed file is covered by a review round at its current content, one unscoped round is recorded and no finding is open` |
| G2 | `whether the latest round matches the current worktree, and the files changed since that round` (split over two source lines) | `the files due for review and the files covered` |
| G3 | `A re-review covers the files changed since the previous round plus the open findings.` (split over two source lines) | `A re-review covers the files due for review plus the open findings, in a round scoped to them; the reviewer reads the callers of what changed.` |
| G4 | `A scoped round never satisfies the gate` through `covers the whole change.` | `A scoped round covers the files it lists; the gate needs every changed file covered at its current content and one unscoped round.` |

The sentence `Send all findings of a round to ONE fix worker before ONE re-review on the follow-up model.` stays byte for byte (two pin tests assert it).

### loom/src/orchestrator/signals/section_formatters.rs

`; it needs a review round that matches the tree` becomes `; it needs every changed file covered by a review round`.

## Pin tests you own

- `generate_feedback_tests.rs`, `the_review_sentence_is_only_for_stages_the_review_gate_covers`: the needle `needs a review round that matches the tree` becomes `needs every changed file covered by a review round`. The two other assertions stay.
- `v2_section_tests.rs` and `tests_doctrine_v2.rs`: change nothing unless a test fails; a failure names the needle. Their pinned needles that stay: `no finding is open`, `A `minor` finding is recorded as a `[minor]` suggestion`, `ONE fix worker before ONE re-review on the follow-up model`, `models.code_reviewer_followup_model`.
- Plan 1's frozen doctrine contract files are not yours: search each old phrase of the tables over `loom/src/orchestrator/signals/*contract_tests.rs` at the stage base and report each hit with its file; never edit one.

## Commands (scoped)

```bash
rustfmt --edition 2021 --check loom/src/orchestrator/signals/v2_section_review.rs loom/src/orchestrator/signals/section_formatters.rs loom/src/orchestrator/signals/generate_feedback_tests.rs loom/src/orchestrator/signals/v2_section_tests.rs loom/src/orchestrator/signals/tests_doctrine_v2.rs
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::generate_feedback_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::v2_section_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_v2
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::logic_review_contract_tests
wc -c skills/loom-orchestration/SKILL.md agents/loom-code-reviewer.md
```

A size assertion of `tests_size` or of a `*_contract_tests` ceiling may fail until the ceilings worker has run: report it, do not fix it.

## Report

Files changed; `wc -c` before and after for the skill and the agent file; each sentinel gone or reworded by plan 1 and what you did; each hit of a retired phrase in a file you do not own (path and line).

## One help text outside the doctrine surfaces

`loom/src/cli/types_stage.rs` is yours for one edit. At 3d7d3271f the help text of `loom stage review status` (search `rg -n -i 'review status' loom/src/cli/types_stage.rs`, then read the doc comment of that subcommand) says a round matches the worktree and that the command lists the files changed since the latest round. Reword that doc comment to what the command prints after stage `review-coverage`: the review rounds, the open findings, the files due for review and the round that covers each other file. Read the command's own output from the worktree's build first (`cargo run --quiet --manifest-path loom/Cargo.toml -- stage review status --help`). Change no flag and no other line; the file is near the 400-line limit, so the new comment has at most as many lines as the old one.

# Common context: logic-bug review (stage `logic-review`)

Read this file in full, then your own brief.

## Why this change exists

A study of LLM logic-bug hunting (21 historical logic bugs in SQLite, zstd, brotli and image-png) found:

1. Agentic review that can run candidate inputs against the built code beat fuzzing and symbolic-execution pipelines. Fixed oracles and pipelines that route the model's reasoning through a predefined path found almost nothing without hints.
2. Asking the agent for an informal correctness proof of the target's invariants (definitions, assumptions, lemmas, in prose) and turning every step the code cannot discharge into a concrete input found every bug when the invariant was supplied, and fewer when the agent had to infer it. Invariant generation is the bottleneck; a supplied invariant (the "informed" setting) changes the result most.
3. A hypothesis counts only once a concrete input shows it: the input is run, and its observed behavior is compared with what the invariant requires.
4. Candidate findings were deduplicated by root cause and triaged against the current code and history (existing guards, comments, known issues) before anything was reported.
5. The recurring bug shapes: a check made on one copy of data and a use of another copy (check-then-use), a rule written for one case applied to a sibling case (a 64-bit rule used for a 32-bit comparison), and a trust decision that does not confirm the caller's scope.

Loom maps these onto its review loop as follows. Shared names below are pinned: use them byte for byte.

## Pinned names and text

| Item | Value |
| --- | --- |
| New agent type | `loom-logic-prober` (file `agents/loom-logic-prober.md`) |
| Prober frontmatter | `name: loom-logic-prober`, `tools: Read, Glob, Grep, Bash` (exactly these four; a frozen contract requires the set), `model: opus`, `effort: high`, `maxTurns: 300` |
| Prober report heading | `## Probe Report`, with subsections `### Confirmed`, `### Unconfirmed`, `### Discharged`, `### Unexamined` in that order |
| Reviewer brief section | the orchestrator pastes the prober's whole `## Probe Report` section into the first reviewer brief under the same heading, without naming the prober's agent type in that brief |
| Stage-description line | `INVARIANTS:` followed by the properties the change must preserve, one per sentence |
| Probe workspace | `$LOOM_SCRATCH_DIR/probe/` (outside a stage: `${TMPDIR:-/tmp}/loom-probe/`). Never the scratch root itself, which holds relay tickets (`*.req`). The only worktree writes allowed are the gitignored outputs of the project's normal build and test commands |
| Probe procedure file | `skills/loom-orchestration/references/logic-probe.md` (new; the orchestrator's snapshot, brief, restore and failure procedure) |

The exact signal bullet, review-loop step 0, the step-2 sentence, the snapshot and restore commands and the reviewer's pinned sentence are in `doc/plans/PLAN-logic-bug-review.md`, section `#### Pinned text` (read it by line range; `rg -n '^#### Pinned text' doc/plans/PLAN-logic-bug-review.md`). Copy them byte for byte.

**Logic-risk areas** (the trigger for spawning a prober; write this list identically wherever it appears, wording may wrap):

- parsing, serialization and format handling;
- state machines and lifecycle transitions;
- trust, permission and authorization decisions;
- a check on one copy of a resource followed by a use of another copy (check-then-use);
- numeric width, boundary and unit rules;
- concurrency, retry and partial failure;
- a rule written for one case and applied to a sibling case.

## The flow every surface must agree on

1. The prober runs once per stage, when the stage description carries an `INVARIANTS:` line or the stage's change touches a logic-risk area, after the implementation workers return and before the first review round and the stage's one `loom check` (a standard stage's `loom check` is refused while a non-reviewer subagent is out). It never runs on a re-review round. Integration-verify runs one prober over the plan's changed files in those areas, before its `loom check` and its reviewers. The agent type exists only after the operator reinstalls loom (`./dev-install.sh` runs `loom install-assets`); no stage can install it.
2. The orchestrator spawns it BY AGENT TYPE, without `name`, briefed with: the changed files (standard stage: `git diff --name-only "$(git merge-base HEAD <target>)"` plus `git ls-files -o --exclude-standard`, `<target>` being the signal's `**Target Branch**`; integration-verify: the files its description names, else the standard stages' `files:` entries expanded with `git ls-files`, stated as the declared scope), the stage description's `INVARIANTS:` line, the acceptance criteria, and the build command, and waits for it with `loom subagents watch`. Before the spawn it snapshots the worktree (content hashes of every tracked and untracked non-ignored file, plus a tar of every file that differs from `HEAD` and every untracked one); after, it recomputes the hashes and restores each changed path from the tar, from `HEAD` (a file that matched `HEAD`), or by removal (a file that did not exist), then records `loom memory note "mistake: ..."`. It never runs `git checkout` on a file the stage had already changed. A prober that fails, stalls or returns no `## Probe Report` is recorded with `loom memory note` and not respawned; the first reviewer brief then carries `## Probe Report` with `none: <reason>`. The run is bracketed by `loom memory note "logic-probe: started"` and `loom memory note "logic-probe: done"`; a session resuming before the first review with `started` but no `done` does not respawn the prober and writes `none: prober interrupted at a session handoff`. The report goes into exactly one first-round reviewer brief (the reviewer covering the probed files), so one confirmed probe becomes one finding.
3. The prober (method in its agent file): lists invariants (supplied ones first, then derived from types, docs, callers, tests and knowledge), writes a short informal proof per invariant over the changed code citing `file:line` for every discharged step, turns each undischarged step into a hypothesis with a concrete input or state, runs at most 12 probes from the probe workspace through the code's real surface (the built CLI with crafted inputs, a script, an existing test binary filtered to one test, a scratch package depending on the worktree by path), triages each result against existing guards, tests, comments and `doc/loom/knowledge/mistakes*`, merges hypotheses with one root cause, and ends with the `## Probe Report`. It never edits worktree files, never runs git commands that write, never runs `loom check` or a full test suite, never uses the network, and never emits a `loom-review` block (only `loom-code-reviewer` rounds are recorded). A probe that runs a CLI built from the worktree does so from a scratch directory with these session variables unset, leaving `LOOM_MAIN_AGENT_PID` set because a hook blocks unsetting it (`env -u LOOM_SESSION_ID -u LOOM_SCRATCH_DIR -u LOOM_STAGE_ID -u LOOM_WORK_DIR -u LOOM_WORKTREE_PATH -u LOOM_SESSION_TYPE <cli> ...`): with them set, a loom binary runs in relay mode and writes the live plan's state. A scratch package reaches only public items and builds offline against a copy of the project's lockfile (`cargo --offline` for Rust); a build longer than the Bash timeout runs in the background.
4. The reviewer treats each `### Confirmed` entry as a finding (scenario: the input, the command, observed vs expected) unless its own reading of the code refutes it, in which case it files a suggestion that cites the refuting `file:line`. `### Unconfirmed` entries are hypotheses it judges by reading. One finding per root cause.
5. The fix worker, for a finding whose scenario names a concrete input in risky logic, writes the regression test first, confirms it fails on the current tree, then fixes and confirms it passes. A scenario the test cannot reproduce goes back to the orchestrator as a dispute candidate instead of a speculative fix.

## Rules for every worker

- Prose follows the repository's writing rules: laconic, no stock filler words, no contrastive "not X but Y" constructions, every fenced code block names a language.
- No placeholders. Keep existing doctrine that you are not asked to change; add to it.
- Never edit `REVIEW_ORDER` in `loom/src/orchestrator/signals/v2_section_review.rs` or its copy in `skills/loom-orchestration/SKILL.md`: a doctrine test pins them byte for byte.
- Never edit `CLAUDE.md.template` (its size ceiling `CLAUDE_MD_TEMPLATE_MAX_BYTES` in `loom/src/orchestrator/signals/tests_size.rs` equals its size) or points 1-5 of `## Rule 7 — Model allocation` in the orchestration skill (pinned as `BLOCK_B`, `tests_doctrine_blocks.rs`; the `#rule-7--model-allocation` anchor is linked from the plan-writer skill).
- Every markdown file you touch passes `web/node_modules/.bin/markdownlint-cli2 <file>` (repo `.markdownlint.json`); every fenced block names a language.
- The contract tests in `loom/src/orchestrator/signals/logic_review_contract_tests.rs` are frozen: read them, never edit them.
- Run only the tests of the modules you touch (`cargo test --manifest-path loom/Cargo.toml --lib <module>::`). Never the full suite, never `loom check`, never git writes.
- MEMORY: report mistakes and surprises in your final message; the orchestrator records them with `loom memory`. Never Claude Code auto-memory.

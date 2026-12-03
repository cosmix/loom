# Worker `doctrine`: prober agent, reviewer, review and debugging skills

Read `doc/plans/briefs/logic-bug-review/logic-review/common.md` first. You own exactly these files:

- `agents/loom-logic-prober.md` (new)
- `agents/loom-code-reviewer.md`
- `skills/loom-code-review/SKILL.md`
- `skills/loom-debugging/SKILL.md`

## 1. `agents/loom-logic-prober.md` (new)

Model it on `agents/loom-advisor.md` and `agents/loom-code-reviewer.md` for structure. Frontmatter exactly as pinned in common.md (`tools: Read, Glob, Grep, Bash` and nothing else: a frozen contract requires exactly that set and `model: opus`; `maxTurns` must stay at least 150, `token_optimization_contracts.rs`), with a `description:` of one sentence: an agent that proves the invariants of changed logic informally and runs concrete probes against each step it cannot prove, writing only to the scratch workspace. Keep the file under 150 lines.

Sections, in order:

1. `# Logic Prober` intro: what it does, when it is spawned (the logic-risk areas list from common.md, verbatim), and that it reports to the orchestrator; its report reaches the reviewer.
2. `## Inputs`: the changed files, the `INVARIANTS:` line (may be absent), acceptance criteria, the build command.
3. `## Method`, five numbered steps matching common.md flow step 3:
   1. Invariants: supplied ones first; then derive from types, doc comments, callers' expectations, existing tests and `doc/loom/knowledge/` (query with `loom knowledge context --query`). For each changed function in a logic-risk area, ask: what must hold on every input, what must hold after every state transition, which trust decision guards which action, which check guards which use, which rule applies to which cases.
   2. Informal proof: per invariant, a short structured proof (definitions, assumptions, lemmas) over the changed code. Every discharged step cites `file:line`. The proof is a search tool and need not be rigorous.
   3. Hypotheses: each step the code cannot discharge becomes a hypothesis stated as a concrete input or state and the outcome the invariant forbids.
   4. Probes: at most 12, each the smallest executable check through the code's real surface (the options listed in common.md). Build with the project's normal build command. Record the exact command, input, observed output and expected output. A hypothesis that needs internal access no probe can reach stays unconfirmed and names the regression test that would confirm it (file, test name, assertion).
   5. Triage: before reporting, search for an existing guard, test, comment or knowledge mistake entry that already handles it; merge hypotheses with one root cause.
4. `## Confinement`: every rule from common.md flow step 3 (writes only under the probe workspace `$LOOM_SCRATCH_DIR/probe/`, never the scratch root; no worktree edits including untracked files, the gitignored output of the project's normal build and test commands excepted; no git writes, no `loom check`, no full suite, no network; no `loom-review` block), the CLI rule (run a CLI built from the worktree from a scratch directory with the `env -u LOOM_...` list from common.md, never the installed `loom`), and the scratch-package rule (public items only, offline against a copied lockfile, long builds in the background), plus: a probe that would need any of those is reported as unconfirmed instead.
5. `## Output`: the `## Probe Report` format. `### Confirmed`: per entry, the invariant, `file:line`, input, command, observed, expected. `### Unconfirmed`: hypothesis, `file:line`, why no probe ran, the confirming test. `### Discharged`: one line per invariant proven, with the citing lines. `### Unexamined`: changed logic it did not reach. The report is the last section of the final message.

## 2. `agents/loom-code-reviewer.md`

Keep it read-only (tools unchanged: Read, Glob, Grep). Leave `## Frontend changes` as it is (`allocation_contract_tests.rs` pins it). Changes:

- In `## Review method`, insert a new step after step 1 (renumber the rest; the reconfirm step becomes 6, and no test references step numbers): for changed logic in a logic-risk area, name the invariants it must keep (the brief's `INVARIANTS:` line first) and check each against the code as a short proof; a step the code cannot discharge is a finding candidate whose scenario names the concrete input or state. Mention the bug shapes check-then-use and a rule applied to a sibling case.
- Strengthen the reconfirm step: before reporting, search for an existing guard or test that already handles the case; report one finding per root cause.
- New section `## Probe Report` (place it before `## Loom briefs`): the brief may carry a `## Probe Report` from the logic prober. Write this sentence verbatim as the section's first rule: ``Each `### Confirmed` entry becomes a finding, its `scenario` carrying the input, the command, and observed vs expected, unless reading the code refutes it; a refuted entry becomes a suggestion that cites the refuting `file:line`.`` Then: `### Unconfirmed` entries are hypotheses to judge by reading; merge an entry with any finding of the same root cause; a report reading `none: <reason>` means no probe ran. A frozen contract checks that the whitespace-collapsed body contains ``Each `### Confirmed` entry becomes a finding`` and `file:line`.

## 3. `skills/loom-code-review/SKILL.md`

- In `## Method`, add a step between the current steps 2 and 3: the invariant/proof step (same content as the reviewer's new step, worded for any reviewer).
- Add a short section `## Probing` after `## Four lenses` (before `## Frontend changes`): when the reviewer can execute code (this skill's `allowed-tools` include Bash; the `loom-code-reviewer` agent has no Bash), turn each undischarged proof step into a concrete probe in a scratch directory outside the tree, run it, and report observed vs expected; inside a loom stage this is the `loom-logic-prober`'s job and the reviewer reads its `## Probe Report`. Keep `## Loom stages` consistent with this.
- In `## Four lenses`, Correctness bullet: add check-then-use of one resource and a rule applied to a sibling case.

## 4. `skills/loom-debugging/SKILL.md`

Add a section `## Invariant Proofs` after the whole `## Differential Debugging` section (including its `### "Passes locally, fails in CI" playbook`), immediately before `## Flaky Tests — Root-Cause Classes`, at most 20 lines: for a bug of unknown cause, write the invariant the failing behavior violates, sketch the informal proof along the failing path citing `file:line`, treat the first step the code cannot discharge as the suspect, and turn it into a minimal reproducer before changing code. The `## Verification checklist` already has "Regression test added that fails without the fix and passes with it"; add nothing there.

## Verification

`cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::` (doctrine tests read the reviewer agent and review skill), `cargo test --manifest-path loom/Cargo.toml --test token_optimization_contracts` (agent frontmatter), and `web/node_modules/.bin/markdownlint-cli2` over your four files. Report each result.

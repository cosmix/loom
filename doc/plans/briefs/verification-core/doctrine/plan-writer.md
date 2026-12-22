# Worker: plan-writer (topics A, C, F, G for the plan-writer skill and its references)

Read `doc/plans/briefs/verification-core/common.md` (rules 1, 2, 5; decisions D2.2 (g), D2.3, D2.4, D2.5), then `doc/plans/briefs/verification-core/doctrine/blocks.md` (T4, T5), then this brief. You never spawn subagents and you touch only the files below. Run no git command.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you.

## Files owned

`skills/loom-plan-writer/SKILL.md`, `skills/loom-plan-writer/references/verification-rules.md`, `skills/loom-plan-writer/references/plan-template.md`, `skills/loom-plan-writer/references/sandbox.md`, `skills/loom-plan-writer/references/codex-implementers.md`, `skills/loom-plan-writer/references/parallelization.md`, `skills/loom-testing/SKILL.md`.

## Edits

Find each sentinel with `rg -nF`; read the passage again; apply the replacement. A backslash before a pipe in a sentinel is table escaping: the file holds a plain pipe. Plan 1 rewrote part of SKILL.md and verification-rules.md before this stage: its acceptance rule carries the sentence `A standard stage's acceptance lists checks scoped to what the stage touches` in both files. Where a sentinel below is gone, use the anchor given for it and report which you used.

| # | File | Sentinel (find) | Replacement |
| --- | --- | --- | --- |
| P1 | `skills/loom-plan-writer/SKILL.md` | the bullet or paragraph that holds `A standard stage's acceptance lists checks scoped to what the stage touches` (fallback anchor: the bullet that starts `**The full suite runs once, in integration-verify.**`) | Add one bullet right after it: text P1 below. |
| P2 | same file | `the extended form can set a timeout up to 3600 s.` (the Timeouts bullet of Section 6) | append the sentence P2 below. |
| P3 | `skills/loom-plan-writer/references/verification-rules.md` | the item that starts `6. **The full suite runs once, in integration-verify.**` or plan 1's scoping rule (`A standard stage's acceptance lists checks scoped to what the stage touches`) | Add as the last sentence of that item: text P3 below. |
| P4 | `skills/loom-plan-writer/references/plan-template.md` | the comment line `# - 'myapp --help \| rg -q "new-command"'` in the integration-verify acceptance example (the line contains `rg -q "new-command"`) | Add the two comment lines of P4 right after it, same indent. |
| P5 | `skills/loom-plan-writer/references/sandbox.md`, section `## Where criteria run` | the bullet that starts `- A string criterion gets 300 s.` | Append to that bullet: text P5a. Then add a new bullet after it: text P5b (T5 of blocks.md). |
| P6 | `skills/loom-plan-writer/references/codex-implementers.md` | the table row that starts `\| Checks it can run \|` | Replace the row with text P6. |
| P8 | `skills/loom-plan-writer/references/parallelization.md` | the two lines `Coordinator A verify (optional; ...): cargo test --test rest_api` and `Coordinator B verify (optional; ...): cargo test --test graphql` | Put `loom test --` and a space in front of the command of each line and in front of each of the three other ecosystems' commands in the first line's comment (`loom test -- bunx vitest run tests/rest`, `loom test -- uv run pytest tests/test_rest.py`, `loom test -- go test ./rest/...`): a coordinator's tests run where the gate runs them, like a worker's. |
| P7 | `skills/loom-testing/SKILL.md` | `the whole suite is the stage gate's.` (step 3 of the TDD list) | Append text P7 after the sentence. |

P1:

```text
- **A standard stage's checks run at the same time.** They share the stage's checkout and whatever the project's tools keep there (a build directory, a cache, a lock), and `setup` prefixes each criterion, so it runs several times at once. A check that needs a shared service (a database, a port, a device) is written in the extended form with `exclusive: true`: it waits for every check slot and runs alone, for example `{command: "pytest tests/test_store.py", exclusive: true}`, `{command: "go test ./store/...", exclusive: true}` or `{command: "bun test store.test.ts", exclusive: true}`. At most `ceilings.check_commands` commands run at once (default 4, set with `loom config`); an integration-verify stage's checks run one at a time, each holding every slot. A wait for a slot counts against no timeout.
```

P2:

```text
The extended form also takes `exclusive: true` (see the bullet on checks that run at the same time). Time a check spends waiting for a lock a neighbour holds (a build directory, a package cache) counts against its own timeout: size `timeout_secs` for the neighbours that share the lock, or mark the check `exclusive`.
```

P3:

```text
Two criteria of one standard stage run at the same time on one checkout (`SKILL.md` Section 6): a command that needs a database, a port or a device carries `exclusive: true`, and no criterion relies on the order of its neighbours.
```

P4:

```text
        # A check that needs a database, a port or a device: extended form with exclusive: true
        # (pytest tests/test_store.py, go test ./store/..., bun test store.test.ts)
```

P5a (appended to the bullet, one sentence):

```text
A criterion marked `exclusive: true` waits for every check slot and runs alone; a wait for a slot counts against no timeout.
```

P5b (new bullet; it holds the text of T5 and adds no other claim):

```text
- A stage worktree's `.claude/`, `.loom/` (except `.loom/cache/`) and `.loom-test/` are read-only to every command a host job runs: criteria, setup, contract runs, after_stage checks and `loom test`. A project's own gate commands and tests cannot write under those directories of the stage checkout; a command that does fails with `Read-only file system` (Linux) or `Operation not permitted` (macOS). A `.claude` or `.loom` tracked as a symlink refuses every confined command of the stage until it is a real directory.
```

P6:

```text
| Checks it can run | A compile check, and the tests of the code it wrote through `loom test -- <command>`, never the whole suite; the orchestrator re-checks after it returns | The tests of the code it wrote through `loom test -- <command>`, fixture-backed tests included, never the whole suite |
```

P7:

```text
In a loom stage run it with `loom test -- <command>`, which runs it where the gate runs it: `loom test -- pytest tests/test_x.py -k name`, `loom test -- go test ./x -run Name` or `loom test -- bun test x.test.ts`.
```

## Checks without an edit

- Topic G: `rg -n -i 'six adapters|six runners|6 adapters|names failed tests|failed tests by name|only (cargo|go|jest|pytest|vitest)' skills/` finds one line at 1d0bfb57d, in `skills/loom-orchestration/SKILL.md` (`failed tests by name where the runner names them`, plan 1's text); it lists no runners and is not yours. Run it again at the stage base. A hit that lists which runners rerun failed tests by name is rewritten to say every runner loom recognises names its failed tests, and the whole command reruns where a run names none. Read the `## Loom Test Runner Adapter` section of each language skill (`rg -n 'Loom Test Runner Adapter' skills/`): none states whether the adapter names failed tests, and none gets an edit.
- Topic C: `rg -n -i 'two (host )?jobs|jobs at once|DEFAULT_SLOTS|2 host jobs' skills/` finds nothing; a hit is rewritten to T4 of blocks.md.
- The line at `codex-implementers.md` that says a codex unit cannot run fixture-backed tests (`which a codex unit cannot run`) stays; report it as an open question for the operator.

## Pin tests

You own none. `loom/tests/routing_guidance_contracts.rs` and `loom/src/orchestrator/signals/exploration_doctrine_contract_tests.rs` read `SKILL.md` and `codex-implementers.md`; run them (below). A failing needle means a sentence outside the table was damaged: restore it. Plan 1's frozen contract files read these files too: search each old phrase of this table over `loom/src/orchestrator/signals/*contract_tests.rs` and report each hit; never edit one.

## Commands (scoped)

```bash
cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::exploration_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_gate
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_commands
web/node_modules/.bin/markdownlint-cli2 skills/loom-plan-writer/SKILL.md skills/loom-plan-writer/references/verification-rules.md skills/loom-plan-writer/references/plan-template.md skills/loom-plan-writer/references/sandbox.md skills/loom-plan-writer/references/codex-implementers.md skills/loom-plan-writer/references/parallelization.md skills/loom-testing/SKILL.md
```

Run the markdown lint without `--fix`.

## Report

Files changed; the anchor you used for P1 and P3; each sentinel gone or reworded by plan 1 and what you did; each retired phrase found in a file you do not own (path and line); the open question on fixture-backed tests.

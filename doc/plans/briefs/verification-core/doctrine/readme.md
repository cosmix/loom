# Worker: readme (topics A, B, C, D, E, F for README.md)

Read `doc/plans/briefs/verification-core/common.md` (rules 1, 2, 5; decisions D2.1 to D2.6), then `doc/plans/briefs/verification-core/doctrine/blocks.md` (T3 to T6), then this brief. You never spawn subagents and you touch only `README.md` and `CONTRIBUTING.md` (one paragraph, item C1 at the end of the edits). Run no git command.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you.

Read each passage again after finding it with `rg -nF` (plan 1 rewrote several README sentences before this stage). Confirm every command spelling and every report line you write against the worktree's own build (`cargo run --quiet --manifest-path loom/Cargo.toml -- test --help`, `-- stats export --help`, `-- config --help`) and the code stage's constants (`rg -nF 'Test job:' loom/src`). A spelling that differs is corrected in the README and reported.

## Edits

Each item names the text to find (a fenced block; find it with `rg -nF` on a distinctive part) and what replaces it. Texts M2, M3, M5, M7 to M10, M12, M14, M16 to M18 follow the items.

### M1

Find:

```text
- `subagent-verify-guard` blocks subagents from running project-wide build/test/lint suites
```

Delete the whole bullet. Fix a sentence or a count in the same list or just above it that depended on it.

### M2

Find:

```text
an implementing subagent compiles the files it wrote freely (`cargo check`, ... through ... never the whole suite.
```

The clause from "an implementing subagent" to "never the whole suite." becomes text M2 below; the sentences around it stay.

### M3

Find:

```text
This is enforced, not just advised: `subagent-verify-guard`
```

Replace the whole paragraph with text M3.

### M4

Find:

```text
Two things worth knowing:
```

One thing worth knowing:

### M5

Find:

```text
- **One carve-out: `integration-verify` stages.**
```

Replace the whole bullet with text M5 (it drops the sentences about the hook).

### M6

Find:

```text
- **There is deliberately no opt-out environment variable.**
```

Delete the bullet.

### M7

Find:

```text
loom check <stage-id> --criterion <n> --at-base
```

Add after that line the line M7, in the column style of its neighbours.

### M8

Find:

```text
**Finished plan.**
```

Add after that paragraph (it ends "with the timeline described in text for screen readers.") the new paragraph M8.

### M9

Find:

```text
loom usage --quota
```

Add after the `loom usage` lines the line M9.

### M10

Find:

```text
The gate needs a `loom-code-reviewer` round on the final change fingerprint
```

The two sentences from "The gate needs" to "it never satisfies the gate." become text M10.

### M11

Find:

```text
computes this fingerprint, once, for both the round a review records and the completion that checks it
```

Becomes "computes the change's file hashes once, for both the round a review records and the completion that checks it". First read loom/src/verify/review/coverage.rs and loom/src/verify/review/store.rs in the worktree: if the daemon still computes one fingerprint that the rounds record, keep the old wording and report it.

### M12

Find:

```text
It also parks after four full-change review rounds with a finding still open; scoped rounds do not count,
```

The clause to the end of its sentence becomes text M12.

### M13

Find:

```text
review rounds and open findings; the review budget; test-integrity events
```

review rounds and open findings; the files due for review; the review budget; test-integrity events

### M14

Find:

```text
For `standard` and `integration-verify` stages, acceptance criteria or at least one goal-backward check must be defined.
```

Add after that line the new paragraph M14.

### M15

Find:

```text
with `stdout_contains`, `exit_code`, etc.; an extended criterion without `timeout_secs`
```

Insert "`exclusive`, " after "`exit_code`, ", so the phrase reads: with `stdout_contains`, `exit_code`, `exclusive`, etc.

### M16

Find:

```text
`loom config --list` prints every key with its value and which file it came from,
```

Becomes text M16. In the same paragraph, after the sentence that ends "`*` marks a pending change.", add: The inspector of a key with a waiting figure shows it under the help text.

### M17

Find:

```text
| `docs.root` | `doc` | one directory name, see [Docs root](#docs-root) | per key |   (in the configuration key table; the spacing differs)
```

Add after that row the row M17, with the same four columns.

### M18

Find:

```text
The dashboard edits forty-four base configuration keys across
```

Becomes text M18; then the tail change described under M18.

### M19

Find:

```text
> **What confinement adds.**
```

Append T5 of blocks.md, unchanged, as the last sentence of that paragraph.

M2 (replacement of the first paragraph's clause; the sentences before and after it stay):

```text
an implementing subagent compiles the files it wrote freely (`cargo check`, `go build ./...`, `tsc --noEmit`, `<pm> run build`) and tests the code it wrote with `loom test -- <command>` (`loom test -- pytest tests/test_orders.py`, `loom test -- go test ./orders/... -run TestPrice`, `loom test -- bun test orders.test.ts`), never the whole suite.
```

M3:

```text
`loom test` runs the command as a host job in the stage's worktree, with the confinement, network, cache and `setup` prefix a criterion of that stage gets, so a test that passes there passes at the gate. The words after `--` reach the command as written; shell syntax needs `sh -c '<script>'`. One call waits about 100 s and prints `Test job: exited <code>` (or `timed out after <secs> s`, `refused: <reason>`, `cancelled: <reason>`, `pending (<id>)`), the seconds it waited for a check slot, the failure output as the gate would record it and the path of the full log; it exits with the command's code (124 on a timeout, 125 when refused or cancelled, 75 while pending: run the same command again). It is refused when the stage's commands run unconfined (`command_confinement: inherit`), when 12 test jobs of the stage are queued or running and, in a `standard` stage, for a command an adapter recognises as the whole suite; the full suite runs in `integration-verify`. The request travels as a file in `.loom-test/` at the top of the worktree, so typed subagents, Codex units and agy units make the same call, and a test job never joins or counts against the stage's gate: a check you ask for starts beside it, while the check the daemon starts by itself waits until the stage's test jobs have ended. A handoff or any other takedown of the stage's agents cancels its test jobs. Nothing polices a worker's own shell: the gate runs every check again.
```

M5:

```text
- **One carve-out: `integration-verify` stages.** That stage type is exempt from the test rule: its orchestrator and reviewers may run the full suite, always through `loom check integration-verify [--criterion <n>]`, never a bare runner.
```

M7:

```text
loom test [--timeout-secs <n>] -- <command>...   # Run one test command as a host job in the stage worktree, under the gate's confinement; prints what the gate would read
```

M8:

```text
**Statistics export.** `loom stats export --out <file>` writes one JSON file from the archive of finished plans: the loom version, the operating system family, the ceilings in force, and per plan its stage counts by type, durations, gate counters, review rounds, workers by lane and tier and detected languages. Every label comes from a fixed list; the file holds no plan, stage or project name, path, command or time of day. It never replaces an existing file, and loom sends nothing: you send the file if you choose.
```

M9:

```text
loom stats export --out <file>   # Write one JSON file of anonymous statistics from the archive of finished plans; never replaces an existing file; loom sends nothing
```

M10:

```text
The gate fails until every changed file is covered by a `loom-code-reviewer` round at the file's current content, one unscoped round is recorded and every finding is fixed or ruled on; editing a file after the round that covered it, formatting included, makes it due for review again and a round scoped to the files it changed covers them, while committing changes nothing. A reviewer can cover part of the change by adding a `scope` list of changed files to its `loom-review` block: such a round covers the files it lists, its findings count like any other, and `loom stage review status` lists the files still due.
```

M12:

```text
It also parks after four counted review rounds over one file with a finding still open (an unscoped round counts for every file, a scoped round for the files it lists), and `loom stage review status` prints the budget and the files due.
```

M14, a new paragraph:

```text
A `standard` stage's acceptance commands run at the same time. They share the stage's checkout and whatever the project's tools keep there (a build directory, a cache, a lock), and `setup` prefixes each criterion, so it runs several times at once. A check that needs a shared service (a database, a port, a device) is written in the extended form with `exclusive: true`, as `pytest tests/test_store.py`, `go test ./store/...` or `bun test store.test.ts` would be: it waits for every check slot and runs alone. At most `ceilings.check_commands` commands run at once (default 4, set with `loom config`); an `integration-verify` stage's checks run one at a time, each holding every slot. A wait for a slot counts against no timeout.
```

M16, replacement of the quoted phrase (the rest of the sentence and paragraph stay):

```text
`loom config --list` prints every key with its value, which file it came from and, for a key with a waiting figure (`ceilings.check_commands`), how long gate jobs waited for a slot over the last 20 plans of the project,
```

In the same paragraph, after the sentence of the settings screen that ends with the words "marks a pending change.", add this sentence:

```text
The inspector of a key with a waiting figure shows it under the help text.
```

M17:

```text
| `ceilings.check_commands` | `4` | an integer, at least 1: how many check commands of the project run at once; `loom config --list` shows how long gate jobs waited for a slot, see [Verification Model](#verification-model) | per key |
```

M18, replacement of the quoted phrase (the key list after the colon stays, and gains one item at its end):

```text
The dashboard edits forty-eight base configuration keys across `update`, `context`, `pressure`, `models`, `plan`, `docs`, and `ceilings`:
```

In the same sentence ``the six `pressure.*` model and effort picks`` becomes ``the eight `pressure.*` model and effort picks``, and ``plus `plan.sandbox`,`` becomes ``plus `plan.sandbox` and `plan.findings_sort`,``. The tail below changes too:

```text
and `docs.root` (see [Docs root](#docs-root); its row shows a note when the project's tree and the setting disagree).
```

to:

```text
`docs.root` (see [Docs root](#docs-root); its row shows a note when the project's tree and the setting disagree), and `ceilings.check_commands` (how many check commands of the project run at once, see [Verification Model](#verification-model); its row shows how long gate jobs waited for a slot, as the same line under its help text).
```

Verify the count in `web/src/api/fixtures/config.json`: its `entries` array holds one entry named `ceilings.check_commands` and one entry more than at 62beb743c (47 then, 48 now). Every entry is a key the dialog edits, so the count word is the length of that array: forty-eight = `update` 2, `context` 1, `pressure` 10, `models` 20, `plan` 13, `docs` 1, `ceilings` 1. The old word was stale: it missed two `pressure` keys and `plan.findings_sort`. If the array has another length, write that number and report it.

### M20

Find:

```text
Forty-one of the forty-three keys have a project tier
```

Becomes: `Forty-six of the forty-eight keys have a project tier`. In the same sentence, ``every `pressure.*`, `models.*`, and `plan.*` key`` becomes ``every `pressure.*`, `models.*`, `plan.*`, and `ceilings.*` key``. Count the entries of `web/src/api/fixtures/config.json` whose `scopes` hold `project` (45 of 47 at 1d0bfb57d; the new key has a user value and a project override): the two numbers of the sentence are that count and the length of the array, and the two keys left are the `update.*` keys the next sentence names.

### M21

Find:

```text
"Per key" means a project `[pressure]`, `[planning]`, `[models]`, or `[docs]` section
```

Becomes: "Per key" means a project `[pressure]`, `[planning]`, `[models]`, `[docs]`, or `[ceilings]` section

### C1 (`CONTRIBUTING.md`)

Find, in the paragraph that starts `When Loom drives the work, a subagent compiles its own files freely`:

```text
and runs the tests for the code it wrote and its module, never the whole suite.
```

Becomes: and runs the tests of the code it wrote with `loom test -- <command>`, which runs the command where the stage's gate runs it, never the whole suite.

Delete the sentence that starts `` `loom-hooks/subagent-verify-guard.sh` enforces this rule `` and put in its place: In a `standard` stage `loom test` refuses a command it recognises as the whole suite. Read the link at the end of the paragraph (`README.md#implementers-do-not-verify`) against the README heading as you leave it and correct the anchor if the heading changed.

## Checks without an edit

- Topic G: `rg -n -i 'six adapters|six runners|names failed tests|failed tests by name|rerun.*by name' README.md` finds plan 1's sentence `runs only its failed tests by name where the runner names them` at 1d0bfb57d, which lists no runners and needs no rewrite. Run it at the stage base. A hit that lists which runners rerun failed tests by name is rewritten to say every runner loom recognises names its failed tests, and the whole command reruns where a run names none.
- Topic C: `rg -n -i 'two (host )?jobs|jobs at once|DEFAULT_SLOTS|2 host jobs' README.md` finds nothing; a hit is rewritten to T4 of blocks.md.
- After the edits, search for each retired phrase of the stage in `README.md` and find none: `subagent-verify`, `never satisfies the gate`, `full-change review round`, `scoped rounds do not count`, `forty-four base`, `Forty-one of the forty-three`, `The hook does not enforce that`, `no opt-out environment variable`.

## Pin tests

You own none. `delegation_doctrine_contract_tests.rs` and `agy_doctrine_contract_tests.rs` read `README.md`: run them. Plan 1's frozen contract files read it too: search each old phrase of the table over `loom/src/orchestrator/signals/*contract_tests.rs` and report each hit; never edit one.

## Commands (scoped)

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::delegation_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::agy_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_commands
web/node_modules/.bin/markdownlint-cli2 README.md CONTRIBUTING.md
```

Run the markdown lint without `--fix`.

## Report

Lines added and deleted; each sentinel gone or reworded by plan 1 and what you did; the counts you verified for M18 and M20; each hit of a retired phrase in a file you do not own (path and line).

## Two sentences added after review

- In the section on `loom test`, after the exit codes: 124, 125 and 75 are also codes a project's command may return, so a caller reads the first line of the output (`Test job: exited <code>`, or the line for a timeout, a refusal or a pending job) and never the exit code alone. Copy the lines from the worktree's build, as for every report line.
- In the paragraph on the read-only control directories: say what proves it. Every gate checks the policy loom generates; a launched command that is refused is checked by a test that runs in CI and in a developer's shell and skips inside a gate. Do not write that a stage's gate proves the launch.
- Where the README describes a rerun of failed tests by name (plan 1's gate paragraph; find it with `rg -n -i 'by name' README.md`), add one sentence: for eight runners loom reads the failed tests from a parser written from the runner's documented output and not yet proven against it; the report's line for a check rerun by name on one ends `(rerun by name, unproven parser)`, and `loom check <stage-id> --rerun` runs the whole command. Take the eight names from `testrun::UNPROVEN_FAILED_PARSERS` in the worktree, never from this brief.

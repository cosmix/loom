# Shared texts of the doctrine stage

Read at 62beb743c, a descendant of 3d7d3271f whose doctrine surfaces are unchanged since. Plan 1's doctrine stage (`tail-and-shape`) rewrites many of the same files before this stage runs. Every edit anchors on a sentinel phrase found with `rg -nF`, never on a line number. Read the passage again after finding it. A sentinel that is gone means plan 1 reworded it: find the clause that states the same rule and apply the same replacement, and say so in your report.

Command spellings come from the worktree's own build, never from the installed `loom`:

```bash
cargo run --quiet --manifest-path loom/Cargo.toml -- test --help
cargo run --quiet --manifest-path loom/Cargo.toml -- stats export --help
cargo run --quiet --manifest-path loom/Cargo.toml -- stage review status --help
cargo run --quiet --manifest-path loom/Cargo.toml -- config --help
```

A spelling that differs from this file is corrected in the text and reported, never changed in the code. The report lines of `loom test` are quoted from the code stage's constants: `rg -nF 'Test job:' loom/src`.

## T1 Preamble block (lines 21-32 of loom-hooks/_subagent-preamble.txt at 3d7d3271f)

Starts at the bullet that begins `- Run the tests for the code YOU wrote` and ends with the last line of the bullet that starts `- A subagent never runs the stage's full gate`. Old block: 765 bytes with its final newline. New block: 765 bytes. The worker measures both with `wc -c` and the new one may not exceed the old.

New block, whole:

```text
- Run the tests of the code YOU wrote with `loom test -- <command>`: it
  runs where the gate runs and prints what the gate reads. Never the
  whole suite (refused). On `pending`, run it again.
- Report instead: files changed, assumptions made, anything unresolved.
  The stage's gate compiles, tests, and lints; the MAIN AGENT fixes.
- EXCEPTION - integration-verify stages are exempt from the test rule
  above. Their orchestrator and reviewers may run the full suite, only
  through `loom check integration-verify [--criterion <n>]`, never as a
  bare runner in the shell.
- A subagent never runs the stage's full gate; in integration-verify stages
  (above) it selects `--criterion <n>`. The main agent re-checks with
  `loom check <stage-id> --criterion <n>`.
```

The header line `VERIFICATION IS THE MAIN AGENT'S JOB - NOT YOURS:` and the compile bullet above the block do not change: the header names the gate's verification, and four pin tests assert it. The EXCEPTION bullet and its first line stay byte for byte, because `tests_doctrine_prefixes.rs` pins them.

BLOCK-A is the header, the compile bullet, the first bullet of T1 and the report bullet of T1. It appears byte for byte in three places: the preamble, `append_no_verify_block` in `loom/src/orchestrator/signals/cache/blocks.rs` (one `push_str` per line) and `BLOCK_A` in `loom/src/orchestrator/signals/tests_doctrine_blocks.rs`. All three change together.

## T2 Test rule for a native unit and for the AGENTS template

Native unit prompt (`loom/src/native_worker/prompt.rs`, `WORKER_PREAMBLE`). Old, over three lines:

```text
type-checker. Run the tests for the code you wrote and its module when you are confident it is
ready; skip a test the sandbox cannot run and say so. The orchestrator compiles, tests, lints, fixes.
```

New:

```text
type-checker. Run the tests of the code you wrote with `loom test -- <command>`, which runs the command where
the stage's gate runs it; on `pending`, run it again. The orchestrator compiles, tests, lints, fixes.
```

`AGENTS.md.template` (Codex and agy rules file). Old:

```text
Run the tests for the code you wrote and its module when
you are confident it is ready, and skip a test the sandbox cannot run, saying so in your report. The
orchestrator performs integration verification.
```

New (201 bytes against 205, the file does not grow):

```text
Run the tests of the code you wrote with `loom test -- <command>`, which runs
the command where the stage's gate runs it; on `pending`, run it again. The
orchestrator performs integration verification.
```

## T3 Review coverage, one wording for every surface

- Gate: every changed file is covered by a well-formed review round at the file's current content, one well-formed unscoped round exists, and no finding is open. The sentence form every surface uses: "fails until every changed file is covered by a review round at its current content, one unscoped round is recorded and no finding is open". It keeps the words "no finding is open", which a pin test of the review gate asserts.
- A scoped round covers the files it lists; its `resolved` closes only findings in them.
- After a fix, a round scoped to the files the fix changed covers them; the reviewer of that round reads the callers of what changed.
- The park rule counts rounds over one file: the fourth counted round over one file that leaves a finding open parks the stage. An unscoped round counts for every file; a scoped round for the files it lists.
- `loom stage review status <stage-id>` lists the rounds, the open findings, the files due for review and the files covered.

Words to use: "due for review", "covered", "unscoped round", "counted review round over one file". Words retired: "never satisfies the (review) gate", "full-change review round", "matches the worktree", "matches the tree", "matches the current state", "matches the current change fingerprint", "files changed since the previous round".

## T4 Checks at the same time

```text
A standard stage's acceptance commands run at the same time. They share the stage's checkout and whatever the project's tools keep there (a build directory, a cache, a lock), and `setup` prefixes each criterion, so it runs several times at once. A check that needs a shared service (a database, a port, a device) is written in the extended form with `exclusive: true`: it waits for every check slot and runs alone. At most `ceilings.check_commands` commands run at once (default 4, set with `loom config`). An integration-verify stage's checks run one at a time, each holding every slot. A wait for a slot counts against no timeout.
```

Three-ecosystem example, used wherever a command is shown with the mark: `{command: "pytest tests/test_store.py", exclusive: true}`, `{command: "go test ./store/...", exclusive: true}`, `{command: "bun test store.test.ts", exclusive: true}`.

## T5 Read-only control directories under the gate's confinement

```text
A stage worktree's `.claude/`, `.loom/` (except `.loom/cache/`) and `.loom-test/` are read-only to every command a host job runs: criteria, setup, contract runs, after_stage checks and `loom test`. A project's own gate commands and tests cannot write under those directories of the stage checkout; a command that does fails with `Read-only file system` (Linux) or `Operation not permitted` (macOS). A `.claude` or `.loom` tracked as a symlink refuses every confined command of the stage until it is a real directory.
```

## T6 `loom test` report, for the one place that quotes it (README)

First line `Test job: exited <code>`, `Test job: timed out after <secs> s`, `Test job: refused: <reason>`, `Test job: cancelled: <reason>` or `Test job: pending (<id>)`; then, for a job an earlier call requested, `Requested at <HH:MM:SS> UTC by an earlier call; a file changed since then is not in this result.`; then `Waited <n> s for a check slot.` when above zero; then the output as a failed criterion prints it; then `Full log: <path>`. Exit codes: the command's own once it ended, 124 timed out, 125 refused or cancelled, 75 pending. One call waits about 100 s; after a pending answer the same command run again keeps waiting for that job. Refusals: a stage whose commands run unconfined (`command_confinement: inherit`); in a standard stage a command an adapter recognises as the whole suite; more than 12 test jobs of the stage queued or running.

## Writing rules

Laconic. No preamble, no closing summary. Forbidden words: robust, seamless, crucial, leverage, delve, load-bearing, landed. No "not X but Y". Every fenced block names its language. A generic surface names no tool, path or setting only some projects have; every command example is given for at least three ecosystems (pytest, go test, bun test, cargo test, mvn test and gradle test are all fine). Repository-relative paths only.

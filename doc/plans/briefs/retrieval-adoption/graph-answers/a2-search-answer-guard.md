# a2: `graph-answer` guard

Tier: `loom-senior-software-engineer` (opus). You are a leaf worker: no subagents, no git, no
`loom stage` commands.

## Problem

Agents search for definitions with `rg`, `grep` and the Grep tool. The hooks that fire at that
moment only say "use rg" (`loom/src/hooks/guard/tools/modern_tools/warnings.rs:46-75`), and no
hook fires on `rg` or Grep at all. A hint that names a command is followed about 1% of the time.
This guard hands over the answer: when a search pattern is one identifier the source graph
defines, the hook output carries where it is defined. The search still runs.

## What to build

A Rust guard `graph-answer`, registered on the `Bash` and `Grep` PreToolUse matchers.

1. **Entry.** `loom/src/hooks/guard/entry.rs:71` returns early for every tool except Bash, and
   `Context` parses only `tool_input.command` (`context.rs:50`). Let a guard declare the tools it
   handles (default Bash) and add a `Context` accessor for the Grep tool's `tool_input.pattern`.
   Every existing guard keeps its Bash-only behaviour.
2. **Pattern extraction.**
   - Grep tool: `tool_input.pattern`.
   - Bash: for each parsed command (`ctx.parse()?.commands`) where `Command::invokes("rg")` or
     `invokes("grep")` holds (`loom/src/parser/shell_lex/command.rs:149`), the value of
     `-e`/`--regexp` if present, else the first operand that is not a flag or a flag's value.
     Flags that take a value: `-e -f -g -t -T -A -B -C -m -M -d -j`, `--regexp --file --glob
     --type --type-not --after-context --before-context --context --max-count --max-columns
     --max-depth --threads --replace`.
3. **Identifier test (language-agnostic).** Strip surrounding `\b`, one optional leading
   definition keyword followed by whitespace or `\s+` (`fn struct enum trait impl type mod def
   class function interface func const let var`), and one optional trailing `\(` or `(`. What
   remains must match `^[A-Za-z_][A-Za-z0-9_]{3,}$`. Anything else (regex metacharacters, spaces,
   quotes, a path) is not an identifier: emit nothing.
4. **Lookup.** `crate::map::quick::definitions(project_root, name, 9)` (a1 writes it; signature
   pinned below). Run it on a worker thread and wait at most 1 s; on timeout, `None`, zero
   matches or more than 8 matches, emit nothing. More than 8 means a common word, which the graph
   cannot disambiguate.

   ```rust
   pub(crate) struct Definition { pub path: String, pub line: u32, pub kind: String, pub signature: Option<String> }
   pub(crate) fn definitions(project_root: &Path, name: &str, limit: usize) -> Option<Vec<Definition>>;
   ```

5. **Once per symbol per agent.** Use `session_ledger::ledger_file(ctx, "symbols")`
   (`loom/src/hooks/guard/session_ledger.rs`), keyed by the identifier, the way
   `modern_tools/mod.rs:35-41` keys by family.
6. **Output.** `Verdict::Warn` (advisory JSON, exit 0, never a block or a permission decision;
   `entry.rs:151-155`). Text, one line:

   ```text
   Source graph: <name> is defined at <path>:<line> (<kind>)[; <path>:<line> (<kind>)]... Callers and importers: loom map --impact <name>. This search still runs; rg stays right for literal text.
   ```

7. **Register.** Add `Loom("hook run graph-answer")` rows for `Bash` (after `prefer-modern-tools`)
   and `Grep` in `PRE_TOOL_HOOKS` (`loom/src/fs/permissions/hooks/config.rs:79-121`). Update the
   pins: the built-in guard count at `config.rs:149-158` (9 to 10) and the registration list and
   total in `loom/src/fs/permissions/tests/hooks_tests.rs:14-34` (40 to 42).
8. **prefer-modern-tools text.** Append to the grep and find STOP texts in `warnings.rs`:
   ` For where a symbol is defined or used, ask the graph first: loom map --find-all <symbol>, loom map --impact <symbol>.`
   The tests match those texts by leading needle, so they keep passing.

## Files you own

- `loom/src/hooks/guard/tools/graph_answer/mod.rs`, `pattern.rs`, `tests.rs`
- `loom/src/hooks/guard/tools/mod.rs`, `loom/src/hooks/guard/registry.rs`,
  `loom/src/hooks/guard/entry.rs`, `loom/src/hooks/guard/context.rs`
- `loom/src/hooks/guard/tools/modern_tools/warnings.rs`
- `loom/src/fs/permissions/hooks/config.rs`, `loom/src/fs/permissions/tests/hooks_tests.rs`

Read-only for you: `loom/src/map/quick.rs` (a1), `loom/src/hooks/guard/discipline/**` (the other
stage), `loom-hooks/**`, the frozen contract file `loom/tests/graph_answer_contracts.rs`.

## Traps

- `on_bad_payload` is `Allow`; an unparseable command emits nothing.
- The guard's whole-process watchdog is 20 s and blocks on overrun (`deadline.rs:14`,
  `entry.rs:105-129`). Your 1 s bound must return before it, with the thread abandoned.
- `rg -n 'loom map' src/` has a pattern with a space: not an identifier. A pattern such as
  `error` is an identifier but matches zero or many definitions: nothing is emitted either way.
- A pipeline consumer (`cmd | rg name`) filters output, it does not search the tree: skip a
  command that is not the first of its pipeline.
- Start on a1's interface as pinned. If `quick.rs` is not on disk yet, write against the
  signature and compile when the orchestrator says a1 finished.

## Acceptance

- The frozen contracts in `loom/tests/graph_answer_contracts.rs` pass.
- Unit tests in `graph_answer/tests.rs` cover the flag-value table, each definition keyword, the
  8-match cutoff, the timeout path (inject a slow lookup), and a pipeline consumer.
- `cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::` and `--lib fs::permissions::`
  pass.

## Report

Files changed, the added latency you measured on an identifier search and on a non-identifier
search, the assertion lines you edited in `hooks_tests.rs` (the orchestrator declares them as
expected integrity events), anything unresolved. Record surprises with `loom memory note`.

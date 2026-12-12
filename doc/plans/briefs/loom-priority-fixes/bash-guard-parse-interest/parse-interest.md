# Brief: parse-interest

Plan: PLAN-loom-priority-fixes, stage `bash-guard-parse-interest` (item 11). Codex unit `parse-interest`, tier `gpt-6.2-sol`, effort high. Siblings working at the same time: `lexer-limits` (edits only `loom/src/parser/shell_lex*`). `pinned-tests` starts after you and edits the tests that your entry rule changes.

## Why this exists

Today every guard exits 2 with `[<guard>/unparsed]` when its `check` returns `Err(Unparsed)` (a command the shell lexer cannot parse), including advisory guards and `worktree-isolation`. After this change the entry point asks a per-guard table whether the command can reach one of that guard's blocks, and allows otherwise. No guard's `check` function changes; only the entry's reading of `Err(Unparsed)`.

## Rules you must follow (quoted; you open no skill file and no CLAUDE.md)

- Touch only the files listed under "Files you own". No git commands, no `.loom/` paths.
- Production files stay under 400 lines, functions under 50 lines. Write complete code: no stubs, no empty bodies, no unfinished-work markers.
- Rustdoc runs with `-D warnings`: no broken intra-doc links, no bare `<` or `>` in doc comments (put code in backticks).
- Add no dependency. Comments explain a non-obvious constraint in plain declarative prose. No personal data, no machine paths.
- Run only the commands under "Check commands".

## Files you own (write)

- `loom/src/hooks/guard/registry/interest.rs` (new; the directory `registry/` does not exist yet, create it)
- `loom/src/hooks/guard/registry.rs` (add `pub(crate) mod interest;` after the `use` lines; nothing else)
- `loom/src/hooks/guard/entry.rs`
- `loom/src/hooks/guard/tests/registry.rs`
- `loom/src/hooks/guard/verify/matchers/mod.rs` (add `VERIFY_PROGRAMS` only)
- `loom/src/hooks/guard/verify/matchers/tests.rs`

## Read-only

Everything else. In particular `loom/src/hooks/guard/tests/entry.rs` and `loom/src/hooks/guard/discipline/poll_guard/tests.rs` (worker `pinned-tests` edits them after you; they will fail to match until then, which is expected) and the frozen contract `loom/tests/bash_guard_parse_interest_contracts.rs` (never edit).

## Interfaces pinned

```rust
// registry/interest.rs
#[derive(Clone, Copy)]
pub(crate) enum ParseInterest {
    /// A parse failure never blocks the call for this guard.
    Never,
    /// A parse failure blocks when a shared needle holds, when every word of `also_all` is present
    /// (an empty `also_all` adds nothing), or when any word of `also_any` is present.
    Blocking { also_all: &'static [&'static str], also_any: &'static [&'static str] },
}
pub(crate) const UNPARSED_NEEDLES: &[&str] = &["loom", "relay_v1", "git"];
pub(crate) fn parse_interest(name: &str) -> ParseInterest; // a name absent from the table: Never
pub(crate) fn blocks_on_unparsed(name: &str, text: &str) -> bool;
pub(crate) fn normalized(text: &str) -> String;
pub(crate) fn mentions_all(text: &str, needles: &[&str]) -> bool;
pub(crate) fn mentions_any(text: &str, needles: &[&str]) -> bool;
#[cfg(test)]
pub(crate) fn interest_names() -> impl Iterator<Item = &'static str>;

// verify/matchers/mod.rs
pub(crate) const VERIFY_PROGRAMS: &[&str];
```

## Steps (dependency order, each with its acceptance)

1. `normalized(text)`: remove every `\` immediately followed by `\n` together with that newline; then remove every `'`, `"` and `\`; then `to_ascii_lowercase()`. Unit tests: `g\it` gives `git`, `a"d"d` gives `add`, `gi\` newline `t` gives `git`, `GIT` gives `git`.
2. `mentions_all` / `mentions_any`: return `true` when `text.contains("$'")` (ANSI-C quoting can spell any byte); otherwise test `normalized(text).contains(needle)` for all / any needle. Needles are lowercase. An empty needle list: `mentions_all` is true only for `$'` text, `mentions_any` is false unless `$'` text.
3. `VERIFY_PROGRAMS` in `verify/matchers/mod.rs`, exactly: `python`, `bundle`, `php`, `uv`, `npm`, `bun`, `pnpm`, `yarn`, `cargo`, `go`, `pytest`, `tsc`, `eslint`, `make`, `sbt`, `rake`, `rails`, `dotnet`, `swift`, `mvn`, `mvnw`, `gradle`, `gradlew`, `dart`, `flutter`, `mix`, `node`, `vitest`, `jest`, `mocha`, `rspec`, `phpunit`, `pest`, `ctest`, `unittest`. A doc comment says it lists every program `check_program` and its helpers recognise, and that versioned names such as `python3.11` contain `python`. In `matchers/tests.rs` add a test that runs `check_command(Role::Subagent, ...)` over one parsed sample per program (for example `cargo test`, `go test ./...`, `pytest`, `npm test`, `uv run pytest`, `python -m unittest`, `mvn test`, `dotnet test`, `rake test`, `sbt test`, `ctest`, `tsc`, `eslint .`, `make test`) and asserts that, whenever a sample is recognised, the lowercase program of the sample (and the nested program for `uv`, `python -m`, `bundle exec`, `php`) is in `VERIFY_PROGRAMS`; and a second assertion that every entry of `VERIFY_PROGRAMS` is lowercase. Use the parse helper the existing tests in that file use.
4. `INTERESTS: &[(&str, ParseInterest)]`, exactly these ten rows, with a `///` comment on the table that states in one line each why a command outside the needle test cannot reach that guard's block:
   - `Blocking { also_all: &[], also_any: &[] }`: `git-add-guard`, `loom-relay-guard`, `loom-control-subagents`
   - `Blocking { also_all: &[], also_any: &["commit"] }`: `commit-filter`
   - `Blocking { also_all: &["stage", "complete"], also_any: &[] }`: `loom-control-complete`
   - `Blocking { also_all: &[], also_any: crate::hooks::guard::verify::matchers::VERIFY_PROGRAMS }`: `subagent-verify-guard`
   - `Never`: `worktree-isolation`, `poll-guard`, `prefer-modern-tools`, `graph-answer`

   The proofs for the comment: `git-add-guard` blocks only a `git` command with an `add` subcommand; `commit-filter` blocks `git` commits and adds, `loom stage commit|complete`, `unset LOOM_MAIN_AGENT_PID`, an `eval` of text naming `git`, and an assignment `x=git` or `x=commit` used through `$`; `loom-relay-guard` returns before parsing unless the text holds `loom`, `LOOM_R` or `RELAY_V1`; `loom-control-complete` matches any binary followed by `stage` and a verb containing `complete`; `loom-control-subagents` returns `Err` only when the text holds `loom`, `subagents` and a worker verb; `subagent-verify-guard` blocks only a program in `VERIFY_PROGRAMS`; `worktree-isolation` judges paths and is backed by the session sandbox; `poll-guard` blocks only retriable nudges; `prefer-modern-tools` and `graph-answer` only advise.
5. `parse_interest(name)`: lookup in `INTERESTS`, default `Never`. `blocks_on_unparsed(name, text)`: `Never` is false; `Blocking { also_all, also_any }` is `mentions_any(text, UNPARSED_NEEDLES) || (!also_all.is_empty() && mentions_all(text, also_all)) || (!also_any.is_empty() && mentions_any(text, also_any))`. `interest_names()` yields the table's names.
6. `entry.rs`: in `run_guard`, replace the `Some(Err(Unparsed))` arm body with a call to a new private `refuse_unparsed(guard: &Guard, ctx: &Context, err: &mut dyn Write) -> i32` holding the existing message and `refuse(guard.name, ctx, Block::new("unparsed", message), err)`, preceded by `if !blocks_on_unparsed(guard.name, ctx.command().unwrap_or("")) { return 0; }`. Import `super::registry::interest::blocks_on_unparsed`. Keep `run_guard` under 50 lines. Nothing is written to stdout or stderr on the allow path.
7. `tests/registry.rs`: keep both existing tests; add one table test asserting `interest::interest_names()` holds exactly one row for every `registry::names()` entry and no row for an unregistered name, and unit tests in `interest.rs` (a `#[cfg(test)] mod tests` block in the same file only if the file stays under 400 lines, else a sibling `registry/interest_tests.rs` declared with `#[cfg(test)] mod interest_tests;` in `registry.rs`) for: `git add -A "oops` and `g\it a"d"d` block for `git-add-guard`; `echo "oops` allows for every row; text holding `$'` blocks for every `Blocking` row and allows for every `Never` row; `x stage complete s1` blocks only for `loom-control-complete`; `c=commit; $G $c -m x "oops` blocks for `commit-filter` and not for `git-add-guard`; `cargo test "oops` blocks for `subagent-verify-guard` and `echo "oops` does not; `LOOM_R=1 true "oops` blocks for `loom-relay-guard`; `cd .. && ls "oops` allows for `worktree-isolation`; `grep -rn "oops` allows for `prefer-modern-tools`; `pwd '` allows for `poll-guard`.

## Patterns

- `loom/src/hooks/guard/registry.rs::find` and `names` for lookups; the guard tables are in `git/mod.rs`, `isolation/mod.rs`, `verify/mod.rs`, `relay/mod.rs`, `finish/mod.rs`, `discipline/mod.rs`, `tools/mod.rs`.
- Do not copy `relay/control_subagents/detect.rs::worker_command`'s `loom` requirement into the table; the table holds each guard's own words.

## Traps

- Do not change the `Guard` struct or the `GUARDS` tables: other files build `Guard { .. }` literals.
- Do not change any guard's `check` function or any test other than the ones you own.
- `registry.rs` is a file module with a sibling directory `registry/`; `interest.rs` goes in the directory.
- `entry.rs` tests in `tests/entry.rs` build a guard named `test-guard`; after your change that name has interest `Never` and they need an edit that `pinned-tests` makes. Do not edit that file.

## Check commands

```bash
cargo build --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib --no-run
cargo test --manifest-path loom/Cargo.toml --lib -- hooks::guard::registry:: hooks::guard::tests::registry hooks::guard::verify::matchers::
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/hooks/guard/registry/interest.rs loom/src/hooks/guard/registry.rs loom/src/hooks/guard/entry.rs loom/src/hooks/guard/tests/registry.rs loom/src/hooks/guard/verify/matchers/mod.rs loom/src/hooks/guard/verify/matchers/tests.rs
```

The `hooks::guard::tests::entry` and poll-guard entry tests are expected to fail until `pinned-tests` runs; do not run or fix them.

## Report

Files changed; check results; any program the matchers recognise that is missing from the list above; anything unresolved.

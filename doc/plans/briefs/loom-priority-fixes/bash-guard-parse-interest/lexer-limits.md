# Brief: lexer-limits

Plan: PLAN-loom-priority-fixes, stage `bash-guard-parse-interest` (item 11). Codex unit `lexer-limits`, tier `gpt-6.2-sol`, effort high. Sibling working at the same time: `parse-interest` (edits only `loom/src/hooks/guard/**`). `lexer-conditional` (astra) starts after you return and builds on the names pinned below.

## Why this exists

The shell lexer (`loom/src/parser/shell_lex/`) refuses valid Bash: an `sh -c` script over 16 KiB and splices nested past 2 levels fail with `SpliceTooLong` and `SpliceTooDeep`. A guard cannot judge a refused command. You raise the limits, make room in `parse.rs` (it is at 400 lines), add the new error variant the next unit needs, and add the bash differential harness.

## Rules you must follow (quoted; you open no skill file and no CLAUDE.md)

- Touch only the files listed under "Files you own". No git commands, no `.loom/` paths.
- Production files stay under 400 lines, functions under 50 lines (test files may be longer). `cargo fmt` can grow a file: aim for at most 380 lines in `parse.rs`.
- Write complete code: no stubs, no empty bodies, no unfinished-work markers. Add no dependency.
- Rustdoc runs with `-D warnings`: no broken intra-doc links, no bare `<` or `>` in doc comments.
- Never run an uncapped probe of the lexer: compile first with `cargo test --manifest-path loom/Cargo.toml --lib --no-run` (uncapped), then run tests; the differential harness itself caps bash.
- Seeing extra commands is the safe direction for the lexer; seeing fewer is the bug. Do not add a mode that reads less text as commands.

## Files you own (write)

- `loom/src/parser/shell_lex.rs` (add `mod splice;` and `#[cfg(test)] mod bash_differential_tests;` in alphabetical position; nothing else)
- `loom/src/parser/shell_lex/parse.rs`
- `loom/src/parser/shell_lex/splice.rs` (new)
- `loom/src/parser/shell_lex/tests.rs`
- `loom/src/parser/shell_lex/bash_differential_tests.rs` (new)

## Read-only

Everything else, including `syntax.rs`, `scan.rs`, `grammar_tests.rs`, `nesting_tests.rs` (`lexer-conditional` owns them) and the frozen contract `loom/tests/bash_guard_parse_interest_contracts.rs`.

## Interfaces pinned

- `ParseError::ExtglobCommand` added to the enum in `parse.rs` (derives unchanged). `Display`: `an extended glob where a command name stands reads differently with extglob on and off; write "! (cmd)" with a space, or quote the pattern`. Nothing else sets it yet; `lexer-conditional` routes it from the scanner. Until then rustc may warn that the variant is never constructed; that warning is expected, it ends when `lexer-conditional` lands, and you add no `#[allow]` for it.
- `MAX_SPLICE_BYTES` becomes `131072`, `MAX_SPLICE_LEVELS` becomes `4`. `ParseError::SpliceTooLong` stays; its `Display` becomes `sh -c script longer than 131072 bytes`. `SpliceTooDeep` and its text stay. `MAX_DEPTH`, `MAX_SCANNED_BYTES`, `MAX_COMMANDS`, the `splices` budget field and the arithmetic budget stay unchanged: the limits are raised, never removed.
- In `splice.rs`: the three functions `splice_payloads`, `shell_payload`, `is_c_flag` moved verbatim from `parse.rs`, plus the `SHELLS` constant they use; `pub(super) fn splice_payloads(command: &Command) -> Vec<(usize, String)>`. `parse.rs` calls it through `use super::splice::splice_payloads;`. The two limit constants stay in `parse.rs` next to `Builder::nested`.
- In `bash_differential_tests.rs`: `pub(super) fn run_bash(script: &str) -> Option<Vec<String>>` and `pub(super) fn agrees(script: &str, markers: &[&str])`, used by `lexer-conditional`'s tests in `grammar_tests.rs`.

## Steps (dependency order, each with its acceptance)

1. Move the splice extraction to `splice.rs`. Acceptance: `cargo test --manifest-path loom/Cargo.toml --lib -- parser::shell_lex::` passes with no test change (the only tests that mention limits are edited in step 3).
2. Raise the limits and add `ExtglobCommand` as pinned.
3. Update the pinned tests in `tests.rs`: `splices_are_bounded` (around line 355): three `bash -c` levels now parse and expose `git commit`; a fifth level is `SpliceTooDeep` (build the string with a loop of nested `bash -c "..."` quoting, or with `env -S` levels); `format!("bash -c '{}'", "x".repeat(131073))` is `SpliceTooLong` and a 100,000-byte payload (`"echo hi;"` repeated, ending in `git commit`) parses and exposes `git commit`. In the `env -S` test around line 276 the `depth3` input now parses and exposes the innermost `git commit`; add a fifth-level case expecting `SpliceTooDeep`. `deep_substitution_nesting_is_refused_not_overflowed` (200 nested `$(`) stays unchanged. Add a test that a 1 MiB payload nested eight levels returns an error (any of `SpliceTooLong`, `SpliceTooDeep`, `TooLarge`) and finishes in under 5 seconds. Update the file's comments that state 16 KiB or two levels.
4. `bash_differential_tests.rs`: `run_bash(script)` runs `sh -c 'ulimit -v 2000000 2>/dev/null; exec bash --noprofile --norc -c "$1"' sh <script>` through `crate::process::run_bounded_output(&mut command, Duration::from_secs(20), "bash")` (read how `loom/tests/hook_main_checkout_contracts.rs` calls it for the error handling; inside the crate the path is `crate::process::run_bounded_output`), returns the stdout lines, and returns `None` after printing a note to stderr when `bash` is not found. `agrees(script, markers)`: runs bash, asserts every line printed is in `markers` (the test names the expected markers), and asserts that for each marker the lexer's `parse(script)` holds a command whose words are `echo` and that marker. Cases in this file: a script of 100,000 bytes (`sh -c '<"echo hi;" repeated> echo M1'` where the inner script prints `M1`), four nested `sh -c` levels printing `M2` (build each level by single-quote escaping the previous script), and a three-level `env -S` case is not needed. Each case calls `agrees`.

## Patterns

- `parse.rs::Builder::nested` shows how a splice payload becomes nested commands one level deeper; do not change its logic beyond the two constants.
- Existing differential style: none; this file starts it. Keep each test function under 50 lines.

## Traps

- `doc/loom/knowledge/mistakes/shell-command-matchers.md` entry "An Uncapped Probe of the Shell Lexer Took 67 GB": no uncapped probe of deep or large nested input outside the unit tests, which run inside the existing work bounds.
- The lexer is shared with the criterion hazard lints and the base-tree evaluator (`plan::schema::validation::`, `testrun::`): run their tests too.
- On macOS `ulimit -v` may be refused; the harness ignores that failure (`2>/dev/null`) and still runs bash.

## Check commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib --no-run
cargo test --manifest-path loom/Cargo.toml --lib -- parser::shell_lex:: plan::schema::validation:: testrun::
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/parser/shell_lex.rs loom/src/parser/shell_lex/parse.rs loom/src/parser/shell_lex/splice.rs loom/src/parser/shell_lex/tests.rs loom/src/parser/shell_lex/bash_differential_tests.rs
```

## Report

Files changed; check results; line counts of `parse.rs` and `splice.rs`; anything unresolved.

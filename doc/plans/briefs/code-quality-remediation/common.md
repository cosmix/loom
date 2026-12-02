# Common rules: code quality remediation

Every worker of this plan follows these rules. Your own brief names your files, steps and proof; where it is silent, this file decides.

## Ownership

- Write only the files your brief lists under **Files owned**. Read anything.
- A change you need in a file you do not own goes in your report with the file, the line and the exact edit. Do not make it.
- Files named in the stage's `contracts` list and its `harness` globs are frozen. Never edit them. If one looks wrong, say so in your report.
- Never run `git add`, `git commit`, `git stash`, `git checkout` or `git reset`. Never read or write a path under `.loom/`.
- Never edit `doc/loom/knowledge/`, `doc/plans/` or `loom/maintainability-baseline.txt`. The main agent lowers the ledger rows of code you shrank after the waves (`LOOM_LEDGER_TIGHTEN=1 cargo test --test maintainability`), and the commit hook repeats it.
- Before you start, the contract session declared each contract file (`#[cfg(test)] mod <name>;`) and created any missing parent module file, holding only declarations. When your brief says to create a module file or add a `mod` line that already exists, edit the existing file or line and keep every contract declaration; add the line only if it is absent. Never add a second declaration and never write both `x.rs` and `x/mod.rs`.

## What a change may do

- Keep behaviour, messages, exit codes, file formats and wire shapes exactly as they are, unless your brief names the change.
- A moved or renamed item has one path. Delete the old one in the same change and repoint every importer. Leave no `pub use` alias, no forwarding function and no "moved to" comment.
- This project carries no backwards compatibility and no migration routines. Do not add one.
- Loom drives projects in many languages. Do not narrow a fix to Rust or TypeScript projects when the code serves all of them.
- Never weaken a safety property to make a move easier: path validation, `O_NOFOLLOW` opens, size bounds, deny rules, lock scopes, fail-closed branches.
- No placeholders, stubs, empty bodies or commented-out code.
- No new dependency unless your brief names it and the command that adds it.

## Code rules

- Production files stay at or under 400 lines and functions at or under 50. A test file has no file-length cap; test functions keep the 50-line cap.
- Split by responsibility. Never cut a file or function at an arbitrary line to pass the size check, and never create a file whose only caller is its parent and whose only reason is the cap.
- The size ledger is keyed by path and never gains a row. Before you move or rename a file, run `rg -n '<its path>' loom/maintainability-baseline.txt`. A function with a row must be under 50 lines at its new path: extract named helpers from a production function; in a test function move only the set-up into a helper and leave every assertion as written. If neither works, leave the file where it is and report it.
- Tests live beside their code in `tests.rs`, `<name>_tests.rs` or a `tests/` directory, declared with `#[cfg(test)] mod`. Move a test verbatim, with its name and attributes, when its code moves. Do not change an assertion unless your brief names it.
- Errors: `anyhow::Result` with `.context(..)` at boundaries. A typed error is a hand-written enum with `Display` and `std::error::Error`; the crate has no `thiserror`.
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` must pass on your files. An unused import is an error. Never add `#[allow(clippy::too_many_arguments)]`: a function with more than seven parameters takes a parameter struct.
- A doc comment links only public items with `[name]`; write a private item as a code span.
- Comments state a constraint or a reason a reader cannot see in the code. No history, no author notes, no mention of tools that wrote the code.
- Code under `#[cfg(target_os = "macos")]` cannot run on a Linux host, and a plain Linux build does not compile it. The main agent type-checks it after the waves with the macOS cross-clippy recipe of the plan's Decision 12, which reports an import or helper that only Linux-gated code still uses. Change such code only by moving it or by rewriting a `use` path, gate every import and helper that only a newly Linux-gated item uses, and list each such file in your report.
- A test that needs a git repository builds it with the shared `test_git` builder: `crate::test_git` in a unit test under `src/`, `test_support::git_repo::{git, TestRepo}` in a test under `tests/` (source: `tests/test_support/git_repo.rs`). `cargo test --test test_git_guard_contracts` fails on `user.email`, a local `fn git` or `fn run_git`, or `GIT_CONFIG_NOSYSTEM` in any test code. The only other way is a line `// bespoke-git-fixture: <reason>` in the file.
- No personal data in code, tests or fixtures: no user names, home directories, host names or machine-specific absolute paths.

## Proof

- Compile freely (`cargo check`, `cargo build --all-targets`).
- Frozen contract files under `src/` are compiled into the library's test target from the start. Until every unit that creates the items they name has returned, `cargo build --all-targets`, `cargo check --all-targets` and `cargo test --lib` fail on those files. When your brief puts you in that position, prove your unit with `cargo check --lib` (production code only) and report your test commands as not run, naming the contract file and the item it waits on; the main agent runs your brief's test filters after the wave. Never create, stub or alias an item outside your files to make a contract compile, and never edit a contract file.
- Run the tests of your own modules with the filter your brief gives. Never run the whole suite.
- A codex unit does not run tests that need a git repository fixture, a tmux server, a network connection or a confined child process; it compiles them and says in its report that they were not run.
- Exit status 0 is not proof. Read the output for `blocked`, `denied`, `failed to` and `error:` before you report success.

## Report

End with a short report, in this order:

1. Files changed, created and deleted.
2. The proof command you ran and its result.
3. Every item of your brief you did not finish, with the reason.
4. Edits needed in files you do not own.
5. macOS-gated files you touched.
6. Anything in `doc/loom/knowledge/` that your change made wrong, as `file#heading: what it claims, what holds now`.
7. Anything that surprised you.

No diffs and no file dumps.

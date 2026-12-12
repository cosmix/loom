# Brief: preflight-tests

Stage `tmux-and-hook-preflight` of `doc/plans/PLAN-loom-priority-fixes.md`; design in `stage.md` beside this file. You are the Claude worker (`loom-software-engineer`). You start after `preflight-core`, `tmux-spawn` and `dry-run-bind` have returned. Codex wrote their code and ran no fixture-backed test; you own the preflight test edits and converge the three suites.

## Files you own (write)

- `loom/src/sandbox/config/preflight/tests_hook_commands.rs`
- `loom/src/sandbox/config/preflight/tests_hook_arguments.rs`
- `loom/src/sandbox/config/preflight/tests_hook_registrations.rs`
- `loom/src/sandbox/config/preflight/tests_hook_cwd.rs` (new, registered with `#[path = "tests_hook_cwd.rs"] mod cwd;` in `tests_hook_commands.rs`)

When a test of the other rows fails, you may repair the failing test body in `loom/src/orchestrator/terminal/tmux/tests.rs`, `tests_confirm.rs` or `loom/src/commands/plan/verify/dry_run_tests.rs` once those rows have returned. A defect in their production code is reported, not patched, unless it is a one-line compile fix.

## Read-only

- Frozen contracts, never edit: `loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs`, `loom/src/commands/run/tests/hook_cwd_contracts.rs`, `loom/tests/tmux_new_session_contracts.rs`, `loom/tests/dry_run_bind_contracts.rs`.
- Production files of the other rows. A frozen contract that fails points at a production defect: report it with the failing assertion.

## Steps

1. `tests_hook_commands.rs`: `document()` builds `HookDocument { label, settings, trust: HookTrust::Repository }` so every existing refusal pin keeps asserting Repository behaviour. `scan()` passes `session_cwd_root: None`. Add `operator_document(event, command)` and `scan_in_stage_worktree(scene, documents)` (passes `Some(&scene.repo)`; the scene's `repo` and `writable` are the writable roots).
2. `tests_hook_arguments.rs`: leave `a_build_runner_is_refused_as_choosing_what_it_runs` as is; add the same `cargo`, `go`, `gradle` list in an Operator document (warning, no refusal, program named) and in `scan_in_stage_worktree` (refusal naming the cwd file for `cargo` and `go`).
3. `tests_hook_registrations.rs`: the existing loom-hooks test registers one script in `settings.json` and one in `settings.local.json`. Move the second registration to the home document `~/.claude/settings.json` (the scene's temp home), keep two documents, expect the refusal to name the home file, add a stray `settings.local.json` that must stay unread, and assert `hook_documents` trust (`Repository` for the project file, `Operator` for the home file).
4. `tests_hook_cwd.rs`: the unit tests of the working-directory rule beyond the frozen contract: one test per `CWD_DIRECTED` entry that its reason names its file (Node, Python, Rust, Make, Go, JVM fixtures: at least two ecosystems per test); `next_cwd` cases (`cd` absolute, relative, `-`, no operand, `$VAR`, two operands, `~` and `$HOME` when home is known, a symlink into a writable root); separator cases (`;`, newline, `&&` carry; `||`, `|`, `&` reset); an Operator `cd /somewhere && <writable>/hook.sh` still refuses and keeps the writable-root hit beside the cwd refusal; `python3 -c pass` and `cd /x && true` still only warn with no cwd rule.
5. Converge: run the scoped suites and fix the tests (and, per the rule above, only the tests):

```text
cargo test --manifest-path loom/Cargo.toml --lib -- sandbox::config::preflight:: commands::run:: orchestrator::terminal::tmux:: commands::attach:: commands::plan::verify::
cargo test --manifest-path loom/Cargo.toml --test tmux_new_session_contracts --test dry_run_bind_contracts --test dry_run_contracts
```

6. Format: `rustfmt --edition 2021 --check` over the four files you own.

## Patterns

- `tests_hook_commands.rs` helpers `scene()`, `executable()`, `refusal_text()`: copy their fixtures. Canonical temp paths are required (macOS temp dirs sit under `/var` -> `/private/var`).
- Never read the real home directory or `PATH`; fixtures build temp homes and repositories. A tmux test needs no tmux server.

## Traps

- The `cannot be verified`, `session-writable root`, `names no command`, `shell builtin \`cd\``, `not found on PATH` wording is pinned by existing tests; they must still pass unchanged.
- `HookFindings::default()` equality: an inert builtin yields neither refusal nor warning.
- Test functions stay under 50 lines; test files have no length cap but split by concern.
- Every new test uses at least two ecosystems' commands (`npx` and `uvx`, `cargo` and `go`); `mistakes/plan-authoring.md` "Treating this repository's conventions as loom's product behaviour".

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
rustfmt --edition 2021 --check loom/src/sandbox/config/preflight/tests_hook_commands.rs loom/src/sandbox/config/preflight/tests_hook_arguments.rs loom/src/sandbox/config/preflight/tests_hook_registrations.rs loom/src/sandbox/config/preflight/tests_hook_cwd.rs
```

## Report

Files changed; suite results with counts; every frozen contract that failed and the production line it points at; anything unresolved. Record a mistake or surprise with `loom memory note`.

# hook-engine / C1b: subagent-verify-guard and its matchers

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal

The shell guard `subagent-verify-guard.sh` and its matcher library `_verify_matchers.sh` run inside the binary as `loom hook run subagent-verify-guard`, with the same rules, messages, exit codes and block-ledger rows. The shell files stay until a later worker deletes them; read them as the specification. Do not run the shell corpus or the Rust integration tests; port their cases as unit tests. The doctrine text becomes a constant that another worker's test reads, so its path and name are fixed.

## Files owned

All under `loom/src/hooks/guard/verify/`. A module with children is a directory with `mod.rs`.

- `mod.rs` (the registry file the foundation worker left): add only your `pub(crate) mod` lines and your `Guard` row.
- Create `subagent_verify/**` (`mod.rs` holds `check` and the constant; `gate.rs` the stage-file lookup) and `matchers/**` (the port of `_verify_matchers.sh`, split by runner family).
- Never edit a file directly under `loom/src/hooks/guard/` or another group.

## Read only

Finished by the foundation worker (S1), pinned. Ignore compile errors in files you do not own: other units write them at the same time.

```text
crate::hooks::guard::registry::{Guard, OnBadPayload}   Guard { name, check, on_bad_payload, requires_env }
crate::hooks::guard::verdict::{Block, Verdict, Unparsed, GuardFn}
  Block::new(rule, msg), .with_subject(s); Verdict::{Allow, Block(Block)}
crate::hooks::guard::context::Context
  var(name) -> Option<String>, tool_name(), command() -> Option<&str>, parse() -> Result<&Parsed, Unparsed>,
  is_subagent(), in_live_session()
  tests: Context::for_test(env: &[(&str, &str)], payload: Value), with_subagent(bool), with_live_session(bool)
crate::hooks::guard::stage_file
  enum StageFile { Found(PathBuf), Missing, Unsafe }; fn find(work_dir: &Path, stage_id: &str) -> StageFile
  fn frontmatter_field(file: &Path, field: &str) -> Option<String>
crate::parser::shell_lex::{Parsed, Command, Redirect, Terminator, Word}
  Command::{effective, program, invokes, has_arg, args}, Parsed { commands, .. }
  Redirect { op, fd: Option<u32>, target: Option<Word>, glued }
```

`Command::effective` already unwraps `sudo env time nohup command exec nice xargs npx bunx` and the other wrappers with their flags, so `bunx vitest run` and `npx jest` reach the matchers as `vitest run` and `jest`.

The entry prints `[<name>/<rule>]` then `message` verbatim (a message that continues line 1 starts with a space), writes the block-ledger row for every `Block` and exits 2. The row's subject defaults to the command. Your registry row uses `OnBadPayload::Allow`: this guard fails open on a bad payload.

## Start from

- `loom-hooks/subagent-verify-guard.sh` (282 lines; role, stage lookup, `block`), `loom-hooks/_verify_matchers.sh` (361; `check_command`, `check_cargo`, `check_node_pm`, `check_go`, `check_uv`, `check_make`, `check_sbt`, `check_tsc`, `check_eslint`, `check_test_runner`).
- Cases to port: `loom/tests/integration/hooks_subagent_verify_guard.rs`, `hooks_subagent_verify_guard_cases.rs`, `hooks_subagent_verify_guard_carveout.rs`, `hooks_subagent_verify_guard_main.rs`, `loom/tests/hook_false_positive_contracts.rs` (the verify cases), `loom-hooks/tests/subagent-gate-payload.sh`. These test files are read only; another worker retargets them. `hooks_subagent_verify_guard_helper.rs` has one test (a missing `_verify_matchers.sh` lets the call through with a warning); the matchers are compiled into the binary, so it has no case to port and a later worker deletes the file.

## Steps

1. **`matchers/`**: port `_verify_matchers.sh` over `Command` instead of the shell's pad-and-split token array. A command is one `Command`; the program is `Command::program`, the arguments `Command::args`. Redirect operators (`2>&1`) are `Command::redirects`, so `1` never reads as a test filter. Quoted text never matches a command word. Keep every family's rule: a project-wide runner is blocked unless scoped (a filter, a path, a package selector), as the shell decides per family. The matchers are role-aware, as the shell's `ROLE` checks are: `pub(crate) fn check_command(role: Role, command: &Command) -> Option<Hit>` with `pub(crate) enum Role { Main, Subagent }`. For `Role::Main` only test runners can hit (`cargo test` and `cargo nextest`, the node package managers' test runners, `pytest`, `go test`, `uv run pytest`, `sbt test`, `rake`/`bundle` test); `cargo clippy`, `cargo fmt`, `tsc`, `eslint`, `go build|vet`, node `lint|typecheck` and `make` never hit for the main agent. For `Role::Subagent` every family can hit. Add no wrapper list of your own: wrappers come from `Command::effective`.
2. **`subagent_verify/`** (`pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed>`):
   - Only a Bash call with a non-empty command is judged.
   - Role: `ctx.is_subagent()` is `subagent`. Otherwise the caller is main only when `ctx.in_live_session()`; outside a live session allow.
   - Stage type (`gate.rs`): with `LOOM_STAGE_ID` and `LOOM_WORK_DIR` set, `stage_file::find(work_dir, stage_id)`; only `StageFile::Found` is consulted (`Missing` and `Unsafe`, which covers two matching files and a symlink, give no stage type), and the type is `stage_file::frontmatter_field(file, "stage_type")`, compared for equality. Decision: this shared lookup replaces the shell guard's own glob and `^stage_type:` grep; it is stricter (frontmatter only, one field, numeric prefix only), and every stage file loom writes carries `stage_type` once in its frontmatter.
   - Main agent: block a command the matchers hit for `Role::Main`, and only when the stage type is `standard`; rule `gate-once`, message ` ⛔ BLOCKED: the full suite runs only through loom check <STAGE_ID>; re-check one criterion with loom check <STAGE_ID> --criterion <n>; run your own work with a filtered test`.
   - Subagent: allow when the stage type is `integration-verify`; otherwise run the matchers for `Role::Subagent` and block project-wide runners with rule `subagent-verify` and `SUBAGENT_VERIFY_MESSAGE`.
   - `pub(crate) const SUBAGENT_VERIFY_MESSAGE: &str` in `subagent_verify/mod.rs` is the text after the tag, byte for byte from the heredoc of `block()` in the shell script (it starts with ` ⛔ BLOCKED: Subagent attempting project-wide verification.` and contains the shared BLOCK-A doctrine; `loom/src/orchestrator/signals/cache/blocks.rs` and `loom-hooks/_subagent-preamble.txt` carry the same lines). Its full path, which another worker's doctrine test imports, is `crate::hooks::guard::verify::subagent_verify::SUBAGENT_VERIFY_MESSAGE`.
   - A command with nothing left after heredoc bodies and `-m` messages are removed is allowed: the lexer already drops heredoc bodies and quoted text, so no separate stripping step exists. `git commit -m "add cargo test for X"` must allow.
   - Call `ctx.parse()?` after the role and stage gates, so an inactive guard never reports `unparsed`.
3. **Register** in `verify/mod.rs`: `pub(crate) mod matchers; pub(crate) mod subagent_verify;` and `Guard { name: "subagent-verify-guard", check: subagent_verify::check, on_bad_payload: OnBadPayload::Allow, requires_env: &[] }`, importing `OnBadPayload` next to `Guard`.
4. **Tests** in `tests.rs` per directory: one test per family and verb the shell matchers block or allow (the cases of the integration files above, `bunx vitest run` and `npx jest` included), the main-agent cases of `hooks_subagent_verify_guard_main.rs` (clippy, fmt, tsc, eslint, `go vet`, `make` allow for main on a `standard` stage; `cargo test` blocks), `bash -c "cargo test"` blocking for a subagent, the stage-file ambiguity rule (two matching files give no stage type; a planted `00-<id>.md` claiming `integration-verify` beside the real file does not exempt), both roles, and a test that `SUBAGENT_VERIFY_MESSAGE` contains the lines `VERIFICATION IS THE MAIN AGENT'S JOB - NOT YOURS:` and `The stage's gate compiles, tests, and lints; the MAIN AGENT fixes.`. Each file at most 360 lines, each function at most 45. Tests that need a stage directory use a `tempfile` directory passed through `LOOM_WORK_DIR` in `Context::for_test`.

## Traps

- `LOOM_STAGE_ID` is never an activation gate (it leaks into plain sessions): the role check proves a live session first, as the shell does.
- Duplicate stage files must never grant the carve-out; the first match is not taken.
- The integration-verify carve-out relaxes the subagent rule only; the main agent is guarded only for `standard` stages.
- `block()` in the shell frames the doctrine with a first line, a blank line and the BLOCK-A lines: reproduce every line and every blank line.
- `git commit -m "... cargo test ..."`, `rg "cargo test"` and `echo cargo test` allow; `echo hi; cargo test`, `cargo test;`, `(cargo test)` and `cd x && cargo test` block.
- `bash -c 'cargo test'` blocks: the lexer splices `sh -c` scripts, which the shell guard did not see. That change is intended.
- Dropped on purpose: the debug environment variables of the shell guard and its jq-missing path (the binary needs no `jq`).

## Done when

The guard is reachable through `loom hook run subagent-verify-guard`; every family and both roles have a unit test that fails when the rule is removed; `SUBAGENT_VERIFY_MESSAGE` is importable from the path above.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::verify
```

# Contributing to Loom

Thanks for your interest in contributing to Loom.

Loom is under active development: do not add backwards-compatibility shims or migration routines; change the code and its callers directly.

## Code of Conduct

- Be respectful and constructive in all interactions
- No harassment, discrimination, or hateful behavior
- Assume good intent; ask clarifying questions before criticizing
- Keep discussions focused on the work, not the person

Violations will result in removal from the project.

## The AI Rule

You may use AI/Agentic development tools to help write code. However:

**You are responsible for every line you submit.**

"AI slop" — code that's clearly been generated without understanding, review, or testing — will get your PR summarily rejected and repeated offenses will get you banned from this repository.

What this means in practice:

- Work on a small, focused surface area
- Understand what your code does
- Test it thoroughly
- Review it as if someone else wrote it
- Don't submit boilerplate-heavy, over-engineered, or obviously templated code

## Before Contributing

1. **Check existing issues** — Your idea may already be discussed
2. **Open an issue first** for significant changes — Get buy-in before investing time
3. **Small PRs are better** — Easier to review, faster to merge

## Repository Layout

| Path | Contents |
| --- | --- |
| `loom/` | The Rust crate (CLI, daemon, orchestrator). Run every `cargo` command from here. |
| `loom/tests/` | Integration tests (`tests/integration/`, shared helpers in `tests/integration/helpers.rs`), e2e tests, and the maintainability gate. |
| `loom/.githooks/` | The repo's `pre-commit` and `pre-push` hooks. |
| `loom-hooks/` | The Claude Code hook scripts loom installs; embedded into the binary at build time. |
| `web/` | The `loom status --web` dashboard (React + Vite, built with bun). The built `web/dist` is committed and embedded into the binary at build time. |
| `agents/`, `skills/`, `commands/`, `codex/`, `agy/`, `command-skills/` | Agent assets that `install.sh` installs into `~/.claude/`, `~/.codex/` and `~/.gemini/`. `command-skills/` holds the slash commands of `commands/` as skills for Codex and agy; change both together. |
| `CLAUDE.md.template`, `AGENTS.md.template` | The orchestration rules installed as `~/.claude/CLAUDE.md` (and as `~/.codex/AGENTS.md` and `~/.gemini/GEMINI.md`). Edit the template, never an installed copy. |
| `doc/loom/knowledge/` | Curated project knowledge; start at `INDEX.md`. |
| `doc/plans/` | Loom execution plans. |
| `scripts/` | CI and developer scripts (`flake-check.sh`, `guarded-cargo.sh`, `check-hook-syntax.sh`, smoke tests). |

## Development Setup

Prerequisites:

- Rust stable via `rustup`. CI installs the latest stable, so a new clippy lint can fail CI while passing locally; run `rustup update stable` regularly (the pre-push hook warns when a newer stable exists).
- `git`, `jq` (every hook parses its payload with it — required), `rg` and `fd` (recommended).
- `bun` — both git hooks lint markdown with `bunx markdownlint-cli2`, and the web dashboard builds with it.
- `cargo-audit` (`cargo install cargo-audit`) — optional; CI runs `cargo audit`, and you can run it before a push that changes dependencies.
- `tmux` — required to run loom sessions (loom refuses to start them without it) and the tests that spawn sessions. CI's Linux test job installs it and sets `LOOM_E2E_REQUIRE_TMUX=1`.

Enable the git hooks once, from the repo root:

```bash
git config core.hooksPath loom/.githooks
```

Build: `cd loom && cargo build`. To install your build as the `loom` on your `PATH` together with its hooks, agents and skills, run `bash ./dev-install.sh` from the repo root (it builds the release binary and runs `install.sh`). Use it instead of copying the binary by hand, so the installed hooks and assets match the binary.

Web dashboard: `cd web && bun install && bun run build`. Without `web/dist`, the build warns and `loom status --web` answers 503.

## The Gate: What Must Pass Before You Push

The pre-push hook (`loom/.githooks/pre-push`) runs the fast subset; CI runs the Rust checks below (and the web job) on every push to `main` and every pull request that touches `loom/`, `web/` or `scripts/`. Read the hook rather than assembling a subset from memory. Before relying on CI for a change that can break the suite, run the full gate from `loom/`:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
cargo audit
cargo test --all-targets --no-fail-fast
../scripts/flake-check.sh
```

Plus markdown lint from the repo root (the hook lints tracked `.md` files except `doc/plans/` and `loom/tests/fixtures/`):

```bash
git ls-files '*.md' | grep -v '^doc/plans/' | grep -v '^loom/tests/fixtures/' | xargs bunx markdownlint-cli2
```

and `cd web && bun run check` (typecheck, oxlint, oxfmt check, vitest) when you touch `web/`.

When changing source extraction or a Tree-sitter grammar, also run `cargo build --no-default-features`. The default-on `source-graph` feature must degrade to file-level lexical nodes without a C toolchain. If you change a grammar pin, an embedded query, or the tree-sitter walk, bump `ExtractorIdentity` so cached extractions are not reused.

When Loom drives the work, a subagent compiles its own files freely (`cargo check`, `cargo build`, `cargo test --no-run`, `tsc --noEmit`, `<pm> run build`) and runs the tests of the code it wrote with `loom test -- <command>`, which runs the command where the stage's gate runs it, never the whole suite. The full suite runs only through `loom check`: the orchestrator's gate in a `standard` stage, and `loom check integration-verify` in an `integration-verify` stage, whose build/test verifier may run it too. In a `standard` stage `loom test` refuses a command it recognises as the whole suite. Outside an orchestrated stage, run the native checks appropriate to the work. See [Implementers Do Not Verify](README.md#implementers-do-not-verify).

Why the flags matter:

- `cargo clippy` without `--all-targets` checks only the library and binary, skipping `#[cfg(test)]` modules and `loom/tests/`; CI lints them.
- Plain `cargo test` stops at the first failing target and hides the rest; a green final `test result: ok` line does not mean the suite passed. A line `error: test failed, to rerun pass --test <name>` means the run was incomplete — rerun with `--no-fail-fast`.
- rustdoc lints are invisible to build, clippy and test. In a doc comment, `` [`name`] `` must resolve to a public item; for a private `fn`, `const` or field write a plain code span `` `name` ``.
- `scripts/flake-check.sh` reruns the timing-sensitive test modules repeatedly under CPU load (pinned to 4 CPUs where `taskset` exists) to flush races that a single run passes.

What the hooks do:

- `pre-commit`: refuses a commit when a staged file also has unstaged changes (stage whole files); runs `cargo fmt` and `markdownlint-cli2 --fix`, then re-stages the files you staged; runs the maintainability gate in tighten mode; runs the rustdoc gate when the staged diff adds or edits a `///` or `//!` line.
- `pre-push`: runs `cargo fmt --check`, markdown lint, `cargo clippy --all-targets -- -D warnings`, rustdoc, `cargo test --all-targets --no-run` (every test target compiles), `cargo test --test maintainability`, and a smoke run of the built binary (`loom --version`, `loom --help`). If markdown lint auto-fixes anything, the push stops so you can commit the fixes. It skips when nothing is pushed. It stays short on purpose: `git push` opens the connection to GitHub before the hook runs, and GitHub closes it while the hook is idle, so a long hook makes git exit 141 silently with nothing pushed. CI runs the full test suite on Linux, flake-check on Linux and macOS, and `cargo audit` on Linux; the macOS test suites run in the nightly workflow.

CI (`.github/workflows/ci.yml`) runs when a push to `main` or a pull request touches the paths its `changes` filter lists: the Linux lib and integration test suites as parallel jobs, clippy and rustdoc (Linux and macOS), maintainability, flake-check (Linux and macOS), fmt, hook syntax and the macOS hook suite (`scripts/check-hook-syntax.sh`, `scripts/test-pre-commit-partial-staging.sh`), `cargo audit`, `cargo deny check`, the web job (`bun install --frozen-lockfile`, `bun run check`, and a check that the committed `web/dist` matches a fresh build), and smoke tests of the web dashboard and terminal. A newer push cancels the run in progress, and **Run workflow** (`gh workflow run ci.yml`) runs every job regardless of changed paths.

The nightly workflow (`.github/workflows/nightly.yml`) runs the slow gates: the macOS lib, integration and host-job-lane suites, and the strict confined toolchain probes on Linux and macOS with seeded caches. It runs daily when `main` has moved since its last scheduled run, on pull requests, and on demand (`gh workflow run nightly.yml -f jobs=all|macos|linux-probes|macos-probes|probes|live-load`). The macOS suites stay off the push path because the lib test crate's rustc needs about 10 GB while the macOS runner has 7 GB, so that build swaps.

The nightly `live-load` job ("Hosted live quality runs") measures hosted live editing against a built planner: edit and pointer latency under load, history timings on a seeded long history, and what a restart loses. It runs on the schedule and on demand, not on pull requests: dispatch it alone with `gh workflow run nightly.yml -f jobs=live-load`. The same runs start locally from the repository root with `node web/scripts/live-load/run.mjs loom/target/debug/loom <out-dir>`, `web/scripts/live-load/history.mjs` and `web/scripts/live-restart.mjs`; they need `bun`, `tmux`, `git` and a writable `/tmp`, and each writes a `report.json` under its output directory.

The same job measures chat-room message delivery with 20 people and fails above 400 ms at the 95th percentile or on a message that never arrives: `bun web/scripts/live-load/room-run.mjs loom/target/debug/loom <out-dir> --people 20 --seconds 120`, which writes `results.json`. The room restart check, a SIGTERM and a SIGKILL with a turn in progress, is in no workflow; run it by hand after changing chat rooms: `bun web/scripts/rooms-restart.mjs loom/target/debug/loom <out-dir>`.

`loom/deny.toml` ignores one advisory that live editing brought in: RUSTSEC-2026-0215 (`smallstr` is unmaintained with no safe upgrade; it is a dependency of `yrs`). Remove the entry once `yrs` drops it. An ignore always carries its reason.

### Hosted Planner Journeys

`scripts/hosted-journeys.sh` drives a real hosted planner in Chrome. Run it after changing hosted mode (`loom/src/plan_server/hosted/`, `records/`, `operation/`, `web/src/plan/hosted/` or `members/`):

```bash
cd web && bun run build && cd ../loom && cargo build && cd ..
scripts/hosted-journeys.sh loom/target/debug/loom "$(mktemp -d)"
scripts/hosted-journeys.sh --only sign-in loom/target/debug/loom "$(mktemp -d)"
```

The arguments are the loom binary and an output directory; `--only <name>` (repeatable) selects `web/scripts/hosted/journey-<name>.mjs`. The binary embeds `web/dist`, so build the web app first, and restore `web/dist` if your change should not commit it. It needs `bun`, `git`, `tmux`, Google Chrome (or `CHROME_PATH`) and a writable `/tmp`, so it cannot run inside an agent sandbox. The CI job "Hosted journeys" runs it on pushes to `main` and pull requests that touch Rust or web code. Run web tests from `web/` (`bun run test`); `bun --cwd <dir> run ...` prints usage and runs nothing.

## Code Guidelines

- Size limits: production file 400 lines, function 50 lines (test functions too), impl block 300 lines (a convention nothing measures). A test file has no file-length cap: some path component, with a file extension removed, is `tests`, or starts with `tests_` or `test_`, or ends with `_tests`; the three production modules `impact_tests`, `wiring_tests` and `zero_tests` are listed in the scanner and stay production code, and a name ending in `_test` does not count. The scanner skips test files for the file row only, and inline `#[cfg(test)]` modules still count toward their production file. `cargo test --test maintainability` enforces file and function limits, measured after rustfmt. Legacy exceptions live in `loom/maintainability-baseline.txt`. The pre-commit hook removes stale rows and lowers shrunk rows. It stages its ledger update when the other tracked files under `loom/` match the index, even if the gate then fails. The hook refuses the commit when it needs to update a ledger that already has unstaged edits. If other tracked files under `loom/` have unstaged edits, the hook leaves the updated ledger unstaged and tells you to commit it with the change that shrank the code. To update the ledger manually, run `LOOM_LEDGER_TIGHTEN=1 cargo test --test maintainability` from `loom/` and commit the ledger. Refactor any growth or new violation. Never add or raise a ledger row. Before growing a file or function, run `rg '<path-or-symbol>' loom/maintainability-baseline.txt`. The scanner parses every `.rs` file under the crate, including `tests/fixtures/`. A deliberately unparseable fixture must use an extension such as `.rs.broken`.
- Splitting a file: use `<name>.rs` plus a `<name>/` directory; do not convert an existing `<name>.rs` into `<name>/mod.rs`.
- Errors: application code returns `anyhow::Result` with context at layer boundaries; use a typed error only when callers branch on the variant; git errors include the command, directory, exit code, stdout and stderr.
- Do not use `unwrap()` in production code; return or handle errors with context.
- Comments: sparing, only for non-obvious reasons. Doc comments describe the current wiring, not the intended one.
- Dependencies: add with `cargo add` / `bun add`; never hand-edit a manifest.
- Version: the product version is the git tag. `loom/Cargo.toml` carries the placeholder `0.0.0-dev`, so `env!("CARGO_PKG_VERSION")` is `0.0.0-dev` in every build; use `crate::version::VERSION`. Never bump the Cargo.toml version.
- Adding a field to `Stage` or `StageDefinition`: exhaustive struct literals also live under `loom/tests/` (search the whole `loom/` crate and gate with `--all-targets`, not `--lib`). A field both types carry under one name goes in `copy_shared_stage_fields!` (`models/stage/shared_fields.rs`), and a new goal check in `declares_goal_checks` beside it.
- Follow the patterns of the surrounding code; no drive-by refactors or reformatting in unrelated files.

## Writing Tests

- Name tests `test_<action>_<condition>`; isolate filesystem state with `tempfile::TempDir`; mark tests that mutate process-global state (env vars, working directory, `PATH`) `#[serial]` — and a test that reads a variable a `#[serial]` test mutates must be `#[serial]` too.
- Integration tests spawn the loom binary only through `loom/tests/integration/helpers.rs` (`loom_cmd`), enforced by `tests/integration/binary_spawn_guard.rs`. The helper clears inherited `LOOM_*` session variables and points `LOOM_HOME` at a scratch directory.
- Never touch real state: no writes to the real `~/.loom`, `~/.claude`, `~/.claude.json`, `~/.codex`, or the repo's own `.loom/work/`. Pass explicit temp paths (`LOOM_HOME`, `LOOM_WORK_DIR`) instead of relying on upward directory discovery. Hook installation (`install_loom_hooks`, `install_codex_hooks`) and worktree trust (`trust_worktree`) resolve the home directory from `HOME`, so a test that reaches them runs under a scratch `HOME` (`#[serial]` with an env guard, `startup_repairs_isolated`, or `helpers::create_worktree_isolated`). A leak into the real home overwrites a running daemon's hooks and blocks its next spawn. To check the suite, run `HOME=$(mktemp -d) CARGO_HOME=~/.cargo RUSTUP_HOME=~/.rustup cargo test --no-fail-fast` and confirm the scratch `HOME` is still empty.
- Never create a process that can outlive the test. `cargo test` reports nothing about a leaked detached child; one such leak once exhausted 125 GB of RAM. Guard the spawn at the lowest level, and wrap any `Child` a test holds in a guard that kills and waits on drop.
- Tests that shell out to `git` must assert every setup command's exit status and isolate ambient git config (`GIT_CONFIG_GLOBAL` / `GIT_CONFIG_SYSTEM` pointed at nonexistent paths, `GIT_CONFIG_NOSYSTEM=1`).
- Tests that spawn sessions need tmux and guard AF_UNIX denial with the existing `sandbox_probe` helpers.
- Tests that need a kernel feature a sandbox forbids (a nested `sandbox-exec`, the macOS boot-id sysctl, a tmux socket) skip inside an agent session or a confined host job and still report `ok`. Run them from a plain shell with `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`, which turns a skip into a failure, for example `cargo test --manifest-path loom/Cargo.toml --lib -- --include-ignored open_issues_macos_completion_kernel native_macos_` on macOS with Codex installed. A change to `cfg(target_os)` code needs a reachability check for every `cfg` (macOS, macOS test, Linux, Linux test); where Linux cannot be compiled locally, the hosted Linux jobs are the first compile.
- Build identity: every untagged commit builds a `-dev` prerelease; a commit a release tag points at builds the bare release version, so the suite also runs against a release build (the release workflow). A test whose expectation depends on this reads `loom::version::VERSION` instead of assuming `-dev`.
- A validator that newly rejects a command shape must be checked against the repository's own fixtures first: a lone `true` is a placeholder criterion in dozens of tests, so `rg -n '"true"' loom/src loom/tests` before tightening a `loom plan verify` lint.
- A test must be able to fail: drive the real entry point, assert on data production code produced, and when you cap something assert both the ceiling and a floor. Prove a fix by mutation — remove the fix, watch the test go red, restore it, watch it go green.
- A test-runner adapter (`loom/src/testrun/adapters/`) is pinned by output captured from a real run under `loom/src/testrun/fixtures/<adapter>/`; a fixture written from the runner's documentation instead says so in a `PROVENANCE.md` next to it. Quote every `{test}` and `{file}` you put into an adapter command through `loom/src/testrun/command.rs`. `loom project detect` prints the runner loom would pick for a checkout.
- A plan-version-2 change (fields, lints, gates) is exercised by `loom/tests/fixtures/plans/v2-valid.md` under `loom plan verify --strict`; a lint that fires there fails every v2 plan test, so run it before pushing. Verify it from a scratch git repository holding only that file, because the repository-level lints (the pre-commit hook, JS packages without `provision`) judge the checkout the plan sits in.
- Don't make a success-path deadline tighter than production's; timing-sensitive tests are what `scripts/flake-check.sh` exists for.
- Optional: `scripts/guarded-cargo.sh` runs a command in its own process group under a RAM watchdog and reports any `loom` process still alive afterwards, e.g. from `loom/`: `MIN_AVAIL_GB=8 ../scripts/guarded-cargo.sh cargo test --all-targets --no-fail-fast`. Its default floor is 32 GB of available memory, so lower `MIN_AVAIL_GB` on smaller machines.

### Working in a Loom Worktree

- Do not run `cargo fmt` while sibling agents are working: it ignores path arguments and formats the whole crate. Use `rustfmt --edition 2021 <file>` on files you own.
- `cargo test` accepts one test-name filter and rejects extra positional filters. Use the fully qualified test name and confirm the filter matched tests.
- `.loom/cache/` and paths reached through `.loom/work` resolve to the main project root and are shared across worktrees. Treat them as shared state.

## Hook Scripts and Agent Assets

- The guards that decide whether a Bash command runs are Rust, in `loom/src/hooks/guard/`, run as `loom hook run <name>` and share the lexer in `loom/src/parser/shell_lex.rs`. A guard exits 0 to allow and 2 to block, with `[<guard>/<rule>]` starting the first stderr line; a command it cannot parse, a panic or an overrun blocks. A test that spawns the built binary is listed in `SANCTIONED_SPAWNERS` (`loom/tests/integration/binary_spawn_guard.rs`).
- Hook scripts in `loom-hooks/` are bash, must work on Linux and macOS (POSIX `awk`, no GNU-only extensions), and parse their payload with `jq`. Blocking guards call `loom_require_jq` from `loom-hooks/_common.sh` (fails closed); advisory hooks call `loom_warn_no_jq`. Run `scripts/check-hook-syntax.sh` after editing one.
- Hooks, agents, skills and the templates are embedded into the binary at build time: to try an edit in a real session, rebuild and run `dev-install.sh`.
- Some guidance blocks must appear byte-identically on several surfaces (`skills/loom-orchestration/SKILL.md`, `skills/loom-plan-writer/SKILL.md`, generated signal files, `loom-hooks/_subagent-preamble.txt`, hook messages). Equality tests in `loom/src/orchestrator/signals/tests_doctrine*.rs` pin them; change every surface together. `CLAUDE.md.template` keeps only the hard stops and pointers and is capped by `tests_size.rs`; orchestrator-only rules belong in the `loom-orchestration` skill. `loom-hooks/subagent-start.sh` sends `_subagent-preamble.txt` to every typed agent, so the preamble is edited in that one file.
- A new `loom-hooks/tests/*.sh` needs its own `run_test` line in `loom-hooks/tests/run-all.sh` (a static list, not a glob), and a new relay request kind needs one `relay_kind_at` case in `loom-hooks/_relay_kinds.sh`, plus a `relay_kind_is_control` entry there when the kind is a control request. A new sourced hook library also needs a `LOOM_HOOKS` row in `fs/permissions/constants.rs`, or the installed hooks lose its functions while the repo hook tests still pass.
- Hook shell tests (`loom-hooks/tests/run-all.sh`) run inside stage sessions that carry `LOOM_WORK_DIR`, `LOOM_SESSION_ID`, `LOOM_STAGE_ID` and `LOOM_HOOK_PATH`; a test that exercises a ledger or builds a PATH without `rg`/`fd` must unset them, or the hook writes to the live `.loom/work` or finds the real tools. When a hook function ends in `cond && action` under `set -e`, wrap it in `if`.

## Project Knowledge

- `doc/loom/knowledge/` holds curated knowledge: tier-1 summaries (`architecture.md`, `conventions.md`, `mistakes.md`, ...) and tier-2 topics under `<category>/<slug>.md`. Read `INDEX.md` first, then only the sections it points to. `loom knowledge context --query "<question>"` returns matching sections; `loom map --outline <file>`, `loom map --find-all <symbol>` and `loom map --impact <symbol|path>` query the source graph.
- `mistakes/` records defects that already happened in this codebase; read the entries for a subsystem before changing it.
- Record what you learn in the same change: a mistake gets a `## <Short description>` heading with **What happened**, **Why**, **Prevention**, **Fix**. `loom knowledge update <category>/<slug>` appends to (or creates) a topic and regenerates `INDEX.md`; `loom knowledge replace-section <file> "<Heading>" "<body>"` corrects a section in place (`update` only appends). Never hand-edit `INDEX.md`.
- `loom knowledge check --strict` must exit 0. It enforces 250 lines per tier-1 file and 40 per tier-1 section, 400 per tier-2 file and 80 per tier-2 section, and 16 KB for `INDEX.md`; split a topic that outgrows its limit into narrower topics rather than baselining it (`loom knowledge check --write-baseline <file>` plus `--baseline <file>` exists to adopt a limit on a tree that cannot clear it yet). Every new topic adds an `INDEX.md` row, so shorten blurbs with `loom knowledge annotate <target> --blurb "<text>"` (80 characters at most). `loom knowledge delete-section <file> "<Heading>"` removes a section, and a heading rename is `delete-section` then `update`.
- Knowledge is reference data. When it contradicts the code, the code wins — fix the knowledge in your change.

## Submitting Changes

### Commits

- Conventional Commits: `type(scope): description`, with type `feat`, `fix`, `refactor`, `test`, `docs` or `chore` — e.g. `fix(skills): discover project types for skill routing`.
- Group by logical purpose; keep each fix or feature with its tests; separate unrelated changes.
- Stage whole files (the pre-commit hook refuses partially staged files).
- No AI attribution in commit subjects, bodies or trailers (no generated-by lines, no AI co-author trailers).

### Pull Requests

1. Fork the repository and create a feature branch
2. Ensure the gate above passes
3. Write tests for new functionality
4. Update documentation if needed
5. Update or add knowledge entries when the change teaches something non-obvious
6. Open a PR with a clear description of what and why

### What Makes a Good PR

- Solves one problem well
- Includes tests
- Doesn't break existing functionality
- Code is readable and follows existing patterns
- No unnecessary changes (formatting wars, refactors unrelated to the PR)

### Releases

Maintainers cut a release by pushing a `v*.*.*` tag. `.github/workflows/release.yml` builds the Linux x86_64 and macOS ARM64 binaries, runs tests, verifies `loom -v` against the tag without its leading `v`, signs each binary, generates `SHA256SUMS.txt`, and publishes the release. Main CI runs flake checks. Do not sign or upload assets by hand.

```bash
git tag -a vX.Y.Z -m "loom X.Y.Z"
git push origin vX.Y.Z
```

A release that changes the session capsule (`loom/src/orchestrator/terminal/launch/session_settings/`, `loom/src/sandbox/`, `loom/src/fs/permissions/state_root.rs`, `loom/src/git/worktree/config_worktree.rs`, `loom/src/orchestrator/terminal/launch/prepare.rs`) first passes the [sandbox release checklist](doc/sandbox-release-checklist.md): CI has no credentialed Claude Code runtime, so those denies are checked by hand against a live session.

`loom/Cargo.toml`'s version is a placeholder. `loom/build.rs` derives the binary version from the tag, using `loom/src/version/derive.rs`; never bump the manifest version. To exercise build, signing, and signature verification without publishing, dispatch the Release workflow with `dry_run: true` (or `gh workflow run release.yml -f dry_run=true`). Release creation requires a tag ref.

Published assets are `loom-linux-x86_64` for `x86_64-unknown-linux-gnu` and `loom-darwin-arm64` for `aarch64-apple-darwin`; each has a `.minisig`, and `SHA256SUMS.txt` covers them both. Adding a platform requires matching changes to the release workflow's build matrix and `files:` list and the canonical release contract in `install.sh`. For an unpublished platform, `loom update` reports the unsupported target triple.

#### Signing and Key Rotation

Binaries use [minisign](https://jedisct1.github.io/minisign/) with the `MINISIGN_PRIVATE_KEY` repository secret. Store the complete, password-less secret-key file in that secret; generate one with:

```bash
minisign -G -W -p loom.pub -s loom.key
```

The matching public key is `MINISIGN_PUBLIC_KEY` in `install.sh`. The workflow reads that source and verifies every signature against it; release notes link to installation guidance. A secret from another keypair fails before publishing.

The public key is compiled into released binaries, so rotating it prevents existing installations from accepting updates until users reinstall. Rotate only when the private key is lost or compromised, and change the repository secret and `MINISIGN_PUBLIC_KEY` together.

Anyone can verify a release with minisign:

```bash
# macOS: brew install minisign
# Linux: apt install minisign

curl -LO https://github.com/cosmix/loom/releases/download/vX.Y.Z/loom-linux-x86_64
curl -LO https://github.com/cosmix/loom/releases/download/vX.Y.Z/loom-linux-x86_64.minisig
minisign -Vm loom-linux-x86_64 -P <public-key-from-install.sh>
```

`loom update` performs the same check against the public key embedded in the running binary.

## Security

- Report vulnerabilities privately through GitHub Security Advisories.
- Known security limitations are tracked in `doc/loom/knowledge/concerns.md`.
- The `sandbox:` block bounds an agent session. `command_confinement` scrubs commands Loom runs from a plan; it is not an isolation boundary. See [Sandbox Configuration](README.md#sandbox-configuration).

## Questions?

Open an issue. We're happy to help.

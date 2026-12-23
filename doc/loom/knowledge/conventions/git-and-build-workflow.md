---
---

# Git And Build Workflow

>

## Git Operations

```bash
git worktree add .worktrees/{stage-id} -b loom/{stage-id}
git worktree remove --force .worktrees/{stage-id}
git branch -D loom/{stage-id}   # Delete after merge
```

Loom never runs a three-way merge in the operator's main checkout; the only merge there is a `git merge --ff-only` when the target is checked out in it. `merge_stage` computes the merge with `merge-tree` and `commit-tree` and advances the target by `update-ref` or a guarded fast-forward ([merge-flow](../architecture/merge-flow.md)).

**Operator-operation guard rule:** `merge_stage` returns `Blocked(OperatorOperation { marker })` when the main checkout has a `MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REVERT_HEAD`, `rebase-merge/` or `rebase-apply/` (`git/merge/in_progress.rs` is the single source for `MERGE_HEAD` detection). Never silently `git merge --abort` an operator's merge.

**Attributed-merge logging:** the daemon's `reconcile_main_repo_active_merge` and the CLI `RevertAndSpawnResolver` arm log at `tracing::error!`, not `warn`, when they move a Completed, unmerged stage to MergeConflict: the move means an invariant broke, and the noise is the point. A final stage is never reverted, so no sync-time revert exists.

## Formatting and Test Invocation in a Shared Worktree

Only the main agent runs Cargo, formatters, and exhaustive verification in a shared checkout. A subagent formats only the leaf files it owns with `rustfmt --edition <edition in loom/Cargo.toml>` (currently 2021): `cargo fmt --all` is project-wide verification that belongs to the gate, and `rustfmt` on a file that declares child modules (`mod.rs`) recurses into every sibling module, including other workers' and frozen files. Run `rustfmt --check` first when unsure. See [formatting mistakes](../mistakes/review-remediation-stage-practice.md). Retire and reap a superseded command tree before starting its replacement; keep complete logs and exit codes.

The root `.cargo/config.toml` defaults to four Cargo build jobs and `RUST_TEST_THREADS=4`. These limit build-job and libtest concurrency separately; individual tests and compilers can create more threads. Job limits control concurrency and the watchdog controls command lifetime; both apply.

Use `/usr/bin/python3 scripts/run-rust-tests.py` for the complete all-target suite with isolated homes and an owned short OS temporary root. Use its separate `--doc` mode for workspace/all-feature doctests. The invocation-scoped wrappers preserve ordinary product execution outside tests. Direct Cargo calls inherit the concurrency default but do not provide aggregate fixture ownership or home isolation.

The supervisor uses native PID/start-time identities, wall and output-idle deadlines, and per-run cleanup journals. It retains actual command status and sampled process-tree thread/write metrics; samples are lower bounds and do not replace per-test child guards. A timeout, missing harness, surviving process, or zero-executed-test result cannot certify coverage. Do not use global name-based process killing or rely on a subprocess-based process monitor during native-startup stalls. See `doc/testing.md` for commands, limits, and opt-in output exclusions.

## `cargo test` Is Not This Repo's Test Gate — `--all-targets --no-fail-fast` Is

Run Rust gates from `loom/`, the crate directory. The exhaustive target gate is:

```bash
cargo test --all-targets --no-fail-fast -- --test-threads=4
```

`--no-fail-fast` continues after a failed target. `--all-targets` selects the
library, binary, integration, example and benchmark test targets that exist in
the manifest. Plain `cargo test` also includes the enabled integration targets.

Target selection excludes doctests. Documentation generation alone does not
execute examples. Run the separate documentation test and static gates:

```bash
cargo test --doc --workspace --all-features -- --test-threads=1
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps
```

Reconcile Cargo metadata with completed harness summaries, retaining counts for
passed, failed and existing ignored tests. Account separately for executed,
compile-only and ignored doctests. A timeout before harness entry leaves that
target unverified. Retain full output, exit codes and process cleanup evidence;
never combine earlier-source subsets into a final-source suite pass.

CI (`.github/workflows/ci.yml`) runs platform test/lint jobs, the default
`scripts/flake-check.sh` workload, dashboard/terminal smoke checks, hook tests,
security audit, cargo-deny and dashboard checks under their path filters.
`loom/.githooks/pre-push` runs only fast gates: `cargo fmt --check`, markdownlint (`--fix`, blocking on
unfixable errors), `cargo clippy --all-targets -- -D warnings`, `cargo doc` with warnings denied, test
compilation, the maintainability test, and a `loom --version`/`--help` smoke run. The full test suite,
flake-check and `cargo audit` run only in CI, because `git push` holds the remote connection idle while the
hook runs. The Linux and macOS test jobs require tmux through
`LOOM_E2E_REQUIRE_TMUX=1`; local platform coverage must be stated explicitly.
Doctests need the explicit command above because the CI all-target test jobs do
not select them.

Before interpreting failures from a stage environment, inspect ambient
`LOOM_STAGE_ID`, `LOOM_SESSION_ID` and `LOOM_WORKTREE_PATH`: control-session paths
can depend on these identities. Do not weaken identity or confinement assertions
to make a host run pass.

## Working Directory

The Bash tool keeps its working directory ACROSS calls in this harness, so one `cd` silently
redirects every later relative command. Prefix verification commands with an explicit absolute
`cd`, or pass absolute paths. **If EVERY independent check fails at once — fmt and clippy and
build and an unrelated gate — suspect the working directory before the code**; a real
regression almost never breaks all of them in the same instant.

## Git Push Requires Explicit User Request

Never `git push` unless the user explicitly asks — commit locally and stop. "Fix the CI failure" does NOT imply pushing to make CI green; the user decides when commits leave the machine. (Learned 2026-07-22: pushed after fixing a red CI run on the theory that CI-green was the deliverable — user rejected: "i didn't ask you to push.")

## "Clean Repo" Means Tracked Files Only

A request to commit and leave the repo clean means no uncommitted changes to tracked files. The untracked files in the main checkout (root-level scratch, `doc/` reports, uncommitted plans and briefs) belong to the operator: never delete, stage, or ask about them. (Learned 2026-09-18: after committing, the agent offered to delete them — user: "i didn't ask you to delete something. ignore untracked files.")

## Never Read the Daemon Credential Files

`.loom/work/admin.token` and `.loom/work/user.token` are operator secrets. Never read them, never run a command whose output could include them, and never widen a shell command into a directory sweep. On 2026-09-03 the operator rejected two batched commands as attempts to read the admin token: one combined `rg`/`fd` sweeps over `loom-hooks/tests` and `loom/tests` with a whole-file `rg -n "" loom-hooks/<script>`; the other combined `loom plan verify` with `rg` sweeps over `doc/plans/briefs/<plan>/`. Run `loom plan verify` on its own, or ask the operator to run it with the `!` prefix; search with `rg -n <pattern> <explicit file>` on named files, never on directories that may hold fixtures or state; read hook scripts through narrow `rg -n <pattern> -A <n> loom-hooks/<file>` queries, never a whole-file dump.

`rg` and `fd` skip the token files through the state root's `.ignore`; sessions the daemon spawns additionally get `RIPGREP_CONFIG_PATH`, which backstops `rg` alone, so `rg -uu` sweeps skip them too. The daemon publishes both `.ignore` and `ripgreprc` before either token exists (`daemon/server/tokens.rs::publish_fresh_tokens`), and the wrapper only exports `RIPGREP_CONFIG_PATH` when `ripgreprc` is already on disk, so a `loom run --foreground` session — which has no daemon, no tokens, and no exclusion files — never exports it either.

## A Function Called From `$(...)` Cannot `exit` to Block Its Caller

A shell function invoked inside a command substitution (`X=$(normalize_lexical ...)`) runs in a
subshell — calling `exit` inside it only terminates that subshell, not the calling script, and
relying on `set -e`'s command-substitution-assignment behavior to propagate the failure is fragile
and non-obvious. Convention in this repo's hook scripts: have the function return a plain nonzero
status and let the CALL SITE do `if ! X=$(normalize_lexical ...); then block_target; exit 2; fi` — an
`if`-tested command is explicitly exempt from `set -e`, so this is both correct and matches the rest
of the file's style.

## Install a New loom Binary Only After the Running Plan Completes

Installing a freshly built `loom` (`dev-install.sh`) once the plan being executed has completed is the default. A mid-plan install is the operator's choice and it works: never tell the operator it is unavailable, and a fix merged by an earlier stage does not have to wait for the next plan. After `install.sh` has written the binary and hooks, `dev-install.sh` runs `pkill -x loom`, stopping every loom process of the user in every repository: daemons, web UI servers and in-flight `loom` commands. The scope is deliberate: a daemon left running keeps its old binary and refuses spawns once its embedded hooks differ from the installed ones (see [mistakes/dev-install.md](../mistakes/dev-install.md#dev-install-sh-stopped-killing-the-daemon-on-a-review-finding)). The operator then runs `loom run` in each repository, which resumes the plan under the new binary, and starts the web UI again. The cost of a mid-plan install is whatever the kill interrupts (a host job, a relayed `loom` command, an adjudication), so it is cheapest between stages. Without an install, fixes committed mid-plan take effect for the next plan. Anything measured with the installed binary before the install, such as `loom knowledge eval` scores, measures the older code. Re-measure after the install.

## CI Jobs Run on Path Filters; the `rust` Filter Must Name Every Repo-Root Path the Crate Reads

`.github/workflows/ci.yml` triggers on every push to main and every pull request; its `changes` job (`dorny/paths-filter`) decides which jobs run. `rust` gates lint, test (a lib and an integration job), flake-check, their macOS counterparts lint-macos and flake-check-macos, audit and deny; `web` gates the dashboard job; `shell` gates hook-syntax and hooks-macos. The workflow has no `paths:` trigger, so the filter list is the only place CI names paths. A new gate whose result can depend on the target OS gets a `macos-latest` job beside its Linux one. `.github/workflows/nightly.yml` (schedule, `workflow_dispatch`, pull requests, no path filter) runs the slow gates: the macOS lib, integration and host-job-lane suites, and the strict Linux toolchain probes with their seeded caches; [CI macOS Test Build Time](../concerns/worktree-build-cold-start.md) says why.

The crate compiles in files outside `loom/`: the asset roots in `loom/build/assets.rs` (`agents/`, `commands/`, `skills/`, `codex/skills/`, `agy/skills/`, `command-skills/`, `plan-plugin/`, `web/dist/`, both `*.md.template` files), `loom-hooks/`, `install.sh` and `dev-install.sh` through `include_str!`, and `web/src/api/` fixtures through tests. A new asset root, or a new `include_str!` or `CARGO_MANIFEST_DIR`-relative read of a repo-root path, needs an entry in the `rust` filter. Without it, a change to that path alone skips every Rust job. `scripts/tests/test_workflows.py` pins the workflows: every `uses:` is a 40-hex commit with a tag comment, the CI and release workflows default to `contents: read`, release `run:` bodies carry no `${{ }}` expressions, and the minisign download is verified before extraction; `test_rust_filter_covers_embedded_assets` checks the `rust` filter against the `build/assets.rs` roots. To audit, list `rg -o 'include_(str|bytes)!\("(\.\./)+[A-Za-z0-9._-]+' loom/src loom/tests` against the filter.

## Signed Commits: What the Operator's Setup Must Provide

With `commit.gpgsign` true, the daemon signs every stage, knowledge and merge commit and the plan-completion
commit unattended, with no terminal ([Daemon-Owned Commits](../architecture/daemon-owned-commits.md)). The
signer must therefore work without a prompt, and `loom run` refuses to start when a probe signature fails in
either the operator's environment or the daemon's:

- **gpg-agent with a cached passphrase, or a GUI pinentry.** A terminal pinentry cannot prompt the daemon.
  The agent forgets a cached passphrase `default-cache-ttl` (600 s) after its last use and at most
  `max-cache-ttl` (7200 s) after the first, so raise both in `gpg-agent.conf` for a long run; `loom run`
  prints this caveat when `gpg.format` is openpgp. `loom run` sets `GPG_TTY` from `ttyname(stdin)` for its own
  probe when stdin is a terminal and `GPG_TTY` is unset, so a terminal pinentry can prompt once and the agent
  caches the passphrase.
- **SSH signing through the agent.** With `gpg.format` ssh, the key must be loaded in a running ssh-agent
  reachable through `SSH_AUTH_SOCK`; no cache expiry applies.
- **`GNUPGHOME` is honoured** (a non-default home works). `GNUPGHOME` and `SSH_AUTH_SOCK` are captured by
  the daemon at startup and passed only to the signing call, never to a session.
- **`commit.gpgsign` comes from a config file.** The daemon sees the operator's global configuration through
  `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` but not `GIT_CONFIG_COUNT`/`GIT_CONFIG_KEY_*` or `git -c`; `loom run`
  refuses when the two environments read different values (`git config --global commit.gpgsign true`).
- **Check before running:** `git commit-tree -S` on an empty tree in the repository, from the shell that
  will run `loom run`.

A stage whose commit fails to sign is blocked (fix signing, then `loom stage retry`); a merge commit that
fails to sign parks the stage in needs-human-review (fix signing, then `loom stage human-review <id> --approve`).

## Integration Tests Spawn the Loom Binary Only Through `tests/integration/helpers.rs`

Every integration test that spawns the loom binary goes through `loom_cmd`, `clear_relay_env` and
`loom_bin_path` in `tests/integration/helpers.rs`; `tests/integration/binary_spawn_guard.rs`
enforces it. Route a new integration test through the same helpers rather than shelling out to the
binary directly — a bespoke spawn skips the relay-env clearing the helpers do for every test, and
the guard fails the build.

**A target outside `tests/integration/` can have the same gap.** `loom/tests/worktree_remove_safety.rs`
is not covered by `binary_spawn_guard.rs` (it lives outside that directory) and fails 8/8 when the
test process inherits a live stage session's `LOOM_*` variables (it then takes the "daemon removes
the worktree" code path instead of the one under test) — it passes 8/8 with them unset. Run any such
target with `LOOM_*` unset, or scrub them the way the sanctioned spawners do, when it fails only
inside a live stage session and not in a clean shell.

## Shared-Checkout Git Hygiene

- **Never `git stash` in a tree that carries other work.** In the shared main checkout a
  stash, `checkout stash@{0} -- <files>`, `stash drop` sequence rewrote files other agents were
  editing and destroyed their stash entries; the user's correction was "stop dropping stashes. stop
  disrupting other agents' work." Another time the pop aborted on a busy `README.md` and the tree
  had to be restored by hand. Touch only the paths you own (`git add -- <paths>` then
  `git commit -- <paths>`), and compare against HEAD by piping `git show HEAD:<file>` to the tool.
- **zsh applies history modifiers to `$VAR:x`.** `git show "$M:agents/file"` expanded `$M:a` as
  the absolute-path modifier, git failed, and the redirect had already truncated the target. Brace
  variables before a colon (`${M}:path`), write `git show` output to a temp file and `test -s` it
  before copying it over a tracked file, and chain dependent steps with `&&`: `set -e` does not stop
  a Bash-tool script.
- **zsh does not word-split an unquoted `$VAR`.** `L="a b"; for f in $L` runs the body once with
  `f` set to the whole string, so a park-and-restore loop around a partial commit tried to `cp` one
  path made of four names (nothing was touched only because `cp` failed first). Write the list
  inline (`for f in a b`) or use an array (`L=(a b)`).
- **In zsh, a bare word starting with `=` triggers `=cmd` path expansion.** A chained verification
  command using `echo ====` as a section separator failed with `=== not found`, and every check
  after it in the same chain silently never ran (its output just never printed). Quote separators
  (`echo "===="`) or use a non-`=`-leading marker (`echo ----`), and read every chained command's
  full output for a missing section rather than assuming a later command ran because the command
  overall "succeeded."
- **`jq --arg` hits `MAX_ARG_STRLEN` well under `ARG_MAX`.** A hook test piping a large fixture
  through `jq --arg name "$(cat file)"` failed with "Argument list too long" once that one argument
  reached 128 KiB — Linux caps a single exec argument at `MAX_ARG_STRLEN` (32 pages), independent of
  the much larger `ARG_MAX`. Keep any single `--arg` value under ~100 KiB, or feed a large fixture to
  `jq` on stdin / via `--rawfile` instead.
- **A bash here-string larger than the pipe buffer falls back to a real `$TMPDIR` file — treat that
  fallback as load-bearing, not incidental.** Replacing a SIGPIPE-prone `printf | sed | head -n1`
  pipeline with a pure-bash `while read ... done <<<"$text"` removes the pipefail/SIGPIPE risk, but
  bash silently backs a here-string bigger than the pipe buffer with a temp file under `$TMPDIR`; if
  that directory is unwritable the redirect fails closed (empty result), which is safe ONLY if the
  caller is written to treat an empty result as "degrade to a fallback," never as "nothing to do."
  Prefer bash parameter expansion on the whole string over a here-string when a helper must never
  silently degrade.
- **A spawned `std::process::Child` held across test assertions leaks on any failing assertion.**
  `Child`'s `Drop` neither kills nor waits, so a test that spawns a child (e.g. to drive
  `loom subagents watch --timeout 300` as a fixture), then runs several assertions before
  `child.wait()`, leaks a live process for the full timeout if any assertion panics first. Wrap any
  test-held `Child` in a kill-and-wait `Drop` guard so it is reaped on every panic path too, and
  bound any blocking read from it with a short timeout.
- **No AI attribution trailers in this repo**, whatever a harness reminder asks. CLAUDE.md Rule 9
  forbids them and `commit-filter` blocks the whole Bash call; see [Commits](commits.md).

## Push Tooling Keeps No Cached Copy of the Repository

The operator pushes with plain `git push`, never a wrapper script, so the pre-push hook must finish before GitHub closes the idle push connection: it runs fast gates and a smoke test only, and the full suite and flake-check run in CI. Push tooling keeps no persistent copy of the repository (a cached worktree, clone or second build directory) to check a commit in; see [CI toolchain and cargo mistakes](../mistakes/ci-toolchain-and-cargo.md).

## Servers Announce Before They Load

A server command prints its URL and opens the browser as soon as it has bound its port. Loading, indexing and checks run in the background, and routes that depend on them report an in-progress state until they finish.

## The Maintainability Ledger: The Commit Hook Lowers Rows, Nothing Raises Them

`loom/maintainability-baseline.txt` is an exact-match ledger, one file at one path shared by every worktree of a plan. `cargo test --test maintainability` fails when code grows past a row and also when a row is stale (`stale entry ... no longer violates its limit; remove it`) or higher than the measured size.

1. **The pre-commit hook lowers the ledger.** `loom/.githooks/pre-commit` runs `LOOM_LEDGER_TIGHTEN=1 cargo test --quiet --test maintainability`. In that mode the test (`tests/maintainability.rs::tighten_baseline`, `tests/maintainability/tighten.rs::tighten`) removes stale rows and lowers shrunk ones to the measured size; it never adds a row or raises a value. Growth and new violations still fail the hook. The hook stages the lowered ledger only when no other tracked file under `loom/` has unstaged changes (rows measured from unstaged edits can be too low for the index); with unstaged ledger edits and lowered rows it refuses, and otherwise it leaves the ledger unstaged and says it must be committed with the change that shrank the code. The pre-push hook and CI stay strict and read-only.
2. **No stage owns the ledger.** A stage that shrinks ledgered code (deleted function, split file, extracted helper) gets its rows lowered by `loom stage commit`, whatever its plan names as owner, and does not edit the ledger by hand. To see a plain `cargo test --test maintainability` criterion pass before the commit, run the tighten mode from `loom/` first. A stage that grows ledgered code refactors instead: extract into a new module, never add or raise a row.
3. **Plan acceptance is the plain test.** The criterion is `cargo test --test maintainability` with its own exit status. A growth-only form that negates a search over the output (`! cargo test ... | rg -q "grew from|..."`) passes when the build fails, and `loom plan verify --strict` flags it as `NegatedSearch`.
4. **`ratchet_files` and the ledger.** Lowering or removing a row of a ledger whose lines end in an unsigned integer raises no test-integrity event; any change to a ratchet file in another format (a knowledge check baseline, `coverage 80%`) does. A loosening is reverted or resolved through an accepted integrity dispute.

Before adding lines to any function: `rg '<fn name>' loom/maintainability-baseline.txt`. If it is listed, refactor rather than extend. After any file split: `rg '<path>' loom/maintainability-baseline.txt`. The incident that produced this design: [a plan forbade the ledger edit its commit hook demanded](../mistakes/plan-authoring.md#a-plan-forbade-the-edit-its-commit-hook-demanded).

## Formatting, Test Filters and Scratch Space in Stage Work

- `rustfmt` on a `mod.rs` formats its child modules too and can reach a frozen contract file; format leaf files only (`rustfmt --edition 2024 <file>`).
- `commands/verify_timing.rs` is the module `commands::verify::timing`: the test filter `commands::verify_timing` selects none of its tests; use `commands::verify::`.
- Subagents of one stage share `$TMPDIR`: give each worker its own log directory.
- `$LOOM_SCRATCH_DIR` is RAM-backed; a scratch copy of the crate with its own `CARGO_TARGET_DIR` takes about 9 GB, so delete that target directory right after use.
- The completion guards read a Bash heredoc's body: source or prose that mentions `loom` together with completing a stage is refused as an unpinned command. Write such text with the file tools.

## Repository Hooks Run From the Main Checkout

This repository sets no `core.hooksPath`. Git runs hooks from `.git/hooks`, which every linked worktree shares:

- `pre-commit` is loom's section (forbidden `.loom/work`/`.worktrees` paths), which then execs `pre-commit.loom-original`.
- `pre-commit.loom-original` and `pre-push` are wrappers that run the main checkout's tracked `loom/.githooks/<hook>`. They find the main checkout as `$(git rev-parse --git-common-dir)/..`, never as `--show-toplevel`.
- `reference-transaction` is loom's target-guard hook, so attestation is `Active` here ([target guard](../architecture/target-guard.md)).

Why the main checkout's copy: a commit in a stage worktree runs the hook as it stands on `main`, not the branch's copy. A session that edits `loom/.githooks/*` on its branch cannot weaken the gate its own commits pass, a branch cut before a hook fix still runs the fix, and a broken hook edit does not block the stage that made it. A wrapper that resolves `--show-toplevel` loses all three.

Limits: the hooks live in `.git/hooks`, which is untracked, so a fresh clone needs the two wrappers written by hand before `loom repair --fix`. Pointing `core.hooksPath` at `loom/.githooks` again turns loom's two hooks off, because loom never writes into a tracked hooks directory. A change to `loom/.githooks/*` on `main` reaches every later commit, so review it like any gate change.

## A Release Tag Goes Only on a Commit That Is Green on Push CI and the macOS Nightly Jobs

The operator's release order: write the version's `CHANGELOG.md` entries (`commands/changelog.md`; `.github/workflows/release.yml` takes the release notes from that section), push `main` without a tag, dispatch `.github/workflows/nightly.yml` on `main` with the input `jobs=macos`, and wait until push CI, CodeQL and those jobs are all green on that commit. Push CI runs Linux lanes only and skips the Rust jobs for a docs-only commit, so the macOS dispatch is what covers macOS before a tag. Then create the annotated tag `vX.Y.Z` with the message `loom X.Y.Z` on that commit and push the tag alone; there is no version bump to commit, since `loom/build.rs` takes the version from the tag. The release workflow runs on the tag: watch it until the release is published. A failure at any step is diagnosed and fixed before going on, a flake included; a red run is never tagged over.

## Workflow Steps Install apt Packages Through `scripts/ci-apt-install.sh`

The GitHub runner image carries third-party package sources loom installs nothing from. When one is unreachable or unsigned, `apt-get update` exits 100 although every Ubuntu source was fetched, and a step that chains `apt-get update && apt-get install` fails before the install runs. `scripts/ci-apt-install.sh <package>...` turns a failed update into a `::warning::` annotation and leaves `apt-get install` as the gate. Every workflow step installs through it; `test_workflows_install_apt_packages_through_the_helper` in `scripts/tests/test_workflows.py` fails a `run:` body that calls `apt-get update` or `apt-get install` directly, and the `rust` path filter lists the script.

## Formatting and Linting Web Files in a Worktree

Inside `.worktrees/<stage>/web`, `bunx oxfmt <file>` and `bunx oxlint <file>` report no target files, because the path is ignored. Check one file's format with `bunx oxfmt --stdin-filepath=<file> < <file> | diff <file> -`, or run the package's whole-project scripts.

## Plan Commits Stay Local

Plans and briefs under `doc/plans/` are committed locally, because a stage worktree is created from committed history and reads them there. Those commits do not go to the remote: before a push the plan files are taken out of tracking again, and the files stay on disk. An untracked `doc/plans/` on the main branch between runs is the normal state. Commit a plan and its briefs again before `loom run`, and never report the untracked directory as lost work.

## The Gate Waits for Review

No `loom check` of any form (`--static`, `--contracts`, `--criterion` included) and no full suite while a
subagent or worker is editing, a review is running or a finding is open. Order: workers finish, review, fix,
re-review until clean, gate, commit; a gate failure needing edits goes back through fix and review. Workers
run their own narrow tests. Gate runs beside fix workers and reviews make workers queue for test slots.

The stage signal states the rule (`orchestrator/signals/helpers.rs::GATE_FAILURE_RULE`, in every stage
prefix). Templates, skills, agents and preambles only avoid contradicting it. The daemon's self-starting
gate (`orchestrator/core/gate_autorun.rs`) does not wait for review: `host_verify/submit_quiet_writers.rs`
counts writers only.

## Git Listings That Must Agree or See Everything

- `git grep HEAD` lists submodule files that `ls-tree` omits when the user sets `submodule.recurse=true`: pass `--no-recurse-submodules`.
- `git ls-files --others` shows a nested repository as `dir/` alone and nothing for a pathspec beneath it; it dies with "directory entry not superset of prefix" when the pathspecs' common prefix lies inside an ignored directory or nested repository (add a root pathspec such as `:(literal).gitignore`).
- `git merge-tree` reports some conflicts (directory rename split or collision) only as messages, with an empty conflicted-file list: check the messages before resolving from paths.

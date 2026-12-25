# Platform And Commit Gaps

>

## macOS CI Jobs and Remaining BSD Gaps

Every gate whose result depends on the target OS runs on `macos-latest` as well as Linux. `.github/workflows/ci.yml`
runs `lint-macos` (clippy, rustdoc), `flake-check-macos`, and `hooks-macos` (hook syntax, the hook suite
and the partial-staging regression under `/bin/bash` 3.2, which a step asserts) on every push;
`.github/workflows/nightly.yml` runs `test-macos` as lib, integration and host-job-lane jobs, plus both smoke scripts,
because its build swaps on the push path ([CI macOS Test Build Time](worktree-build-cold-start.md#the-lib-test-crates-rustc-needs-more-memory-than-the-macos-runner-has)).
fmt, audit, deny and the web job stay Linux-only.
Related portability lessons: [The First macOS Hook Run](../mistakes/hooks-macos-and-bash32.md#the-first-macos-hook-run-found-bash-32-and-bsd-faults-the-linux-shims-hid-2026-10-13),
[Rust Fixtures Assumed Linux](../mistakes/ci-toolchain-and-cargo.md#rust-fixtures-assumed-linux-paths-ptys-and-tool-output-2026-10-13)
and [macOS `proc_pidinfo` Hid Zombies](../mistakes/sessions-and-liveness.md#macos-proc_pidinfo-hid-zombies-so-an-unreaped-dead-session-read-as-alive-2026-10-13).
Open gaps:

- No hook step caps `ulimit -u`, so a runaway in a hook test kills the runner and its log, as a
  BSD-shim recursion once did to the Linux `Hook syntax` job.
- Inside Claude Code's macOS sandbox, `ps`, `sysctl` (the boot ID), `sandbox-exec`, PTY spawn, loopback
  bind and writes under `/var/folders` are denied, so the worker_evidence, relay e2e,
  PTY, credential-guard and ancestry tests fail or skip there for that reason alone. A local run is no
  evidence either way; run them outside the sandbox (the `!` prefix) or read the CI job log with
  `gh api repos/cosmix/loom/actions/jobs/<job-id>/logs`.
- Unverified: `reject_symlink_components` (`subagent_lifecycle/claude_files.rs`) refuses an evidence
  path with any symlinked component. If a real transcript path runs through a symlinked `~/.claude`
  (dotfile managers create one), production refuses that evidence as unsafe.
- The smoke scripts run under the runner's Homebrew bash 5, never under bash 3.2.
- `loom-hooks/tests/run-all.sh` also runs in the Linux `hook-syntax` job twice, plain and with
  `LOOM_HOOK_TEST_BSD=1`, which puts `loom-hooks/tests/bsd-shims/` (padded `wc`, BSD `stat`, BSD `date`)
  first on PATH. A shim finds the real tool among the PATH entries after its own position (then
  `/usr/bin:/bin`), skipping copies that carry the `# loom-bsd-shim` marker line. A wrapper earlier on
  PATH that hands calls back to the shim is therefore never chosen. `LOOM_BSD_SHIM_DEPTH` stops a
  re-entered shim with exit 125 at depth 3. When the real tool already rejects `--version` (BSD, as on
  macOS), the shim execs it unchanged. `scripts/check-hook-syntax.sh` parses the
  extensionless shims too.
- `knowledge-orient-emits.sh` asserts `3 entries` but not the byte count, so dropping the padded-`wc`
  strip in `knowledge-orient.sh` survives under the shim (cosmetic).
- Hook stdin reads use `loom_read_input` from `loom-hooks/_bounded.sh::loom_read_input`; its portable
  `loom_run_bounded` fallback provides a deadline when GNU timeout is absent. For the relay command, `loom-relay.sh:117-122` chooses
  `gtimeout` first and `timeout` second. If neither exists, it runs the relay command
  without a timeout wrapper.
- Bash 3.2 writes every here-string and here-document to a temp file. It tries `$TMPDIR`, `/tmp`,
  `/var/tmp`, `/usr/tmp`, then the current directory, and leaves an `sh-thd-*` file behind when
  killed mid-command. Only when none is writable does the redirect fail ("cannot create temp file for
  here document"). `set -e` does not stop the script then; the command just reads nothing.
  `codex-apply-patch.sh` (`done <<<"$PATCH"`) then sees no targets and blocks in `pre` mode, so it fails
  closed.

## The Production Daemon Re-Exec Has No Automated Test

Nothing automated runs `loom run` spawning `loom run --daemon-child`, the `0x02`/`0x01` readiness
handshake end to end, or `loom stop`. Stage sandboxes deny `AF_UNIX` and no daemon fixture exists, so
the operator's host smoke test (`loom run`, `loom status`, `loom stop` on the machine) is the only
cover. In-crate tests cover the pieces: `launch/tests.rs` drives `await_ready` against scripted
children, `lifecycle/tests.rs` runs `run_server` with a pre-set shutdown flag, and
`commands/run/daemon_child.rs` tests the refusals. Tests that bind a socket guard with
`process::sandbox_probe::skip_unless(unix_socket_bindable)`, which skips inside a stage sandbox and
runs on the host (a local `cargo test`) and in CI.

- Both full-suite steps of `.github/workflows/ci.yml` set `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`, so a skip there is a
  failure; a macOS `loom check` passes those tests by skipping them ([Tests in a Host Job](../conventions/host-job-test-guards.md)).
  Only the srt probes stay silent when `srt` or `socat` is missing, and CI's test job installs `socat` without `srt`.
- The two `run_server` tests in `daemon/server/lifecycle/tests.rs` flip the process-wide umask to
  `0o077` around the bind; a concurrent test asserting a created file's mode could see it for
  microseconds. Mark them `#[serial]`.
- `daemon/server/lifecycle/tests.rs` holds the 103/104/105-byte boundary tests of
  `daemon::socket::socket_path_fits`, which has no boundary test of its own; `rpc_tests.rs`,
  commands/stage/tests/control_complete.rs (removed) and the PR's original test hold three near-identical
  "worktree spelling past `sun_path`" cases.
- `launch.rs` prints the pre-redirect pipe text (`self.text`) as is while the log tail goes through
  `terminal_safe`. The text comes from the daemon child, so the risk is low, but the two are
  inconsistent.
- `loom run --daemon-child <root>` run directly skips the launcher's `env_clear` allowlist, so that
  daemon holds the ambient environment (stage processes are still filtered). Operator-only in practice.
- `signing::take_from_process` removes the signing variables with `remove_var`, which leaves the
  original strings in the initial environment block, readable through `/proc/<daemon pid>/environ` by
  a same-uid process outside a PID namespace. They are paths, not credentials; confirm the stage
  sandbox hides the daemon's `/proc`.
- Several tail helpers keep the last N bytes or lines of text (`launch.rs`,
  `commit.rs` `last_lines`, `signing.rs` `stderr_tail`, `provision.rs` `tail_lines`,
  `verify/criteria/cache_contract.rs` `diagnostic_tail`). The UTF-8 byte clamp is
  `utils/text.rs::clamp_from_front`; each caller keeps its own line, trim and `display_safe` rules.

## Sessions Do Not Receive Proxy, CA or CLAUDE_CONFIG_DIR Variables

`AGENT_SESSION_ENV_NAMES` carries no proxy variables, CA bundle locations or `CLAUDE_CONFIG_DIR`, and
no other list forwards `CLAUDE_CONFIG_DIR`, so a host behind a proxy or with a relocated claude
config directory behaves differently for a stage agent than for the operator. Forwarding them widens
what a session can reach, so it is a deliberate non-goal. See
[Three Stage Environment Allowlists](sandbox-and-confinement-gaps.md#three-stage-environment-allowlists).
`STAGE_ENVIRONMENT_POLICY` stays `stage-host-allowlist-v2`: it is an identity label hashed into
completion evidence, and both sides use the same constant.

## Daemon-Owned Commits: Open Suggestions

[Daemon-Owned Commits](../architecture/daemon-owned-commits.md) describes the design; these are open.

- **Tick cost.** `apply_commit` runs on the orchestrator tick thread: signing up to 30 s plus a
  knowledge merge-lock wait up to 10 s per request, and N x 30 s when several relayed commits drain in
  one pass with a hung signer (`session_pass.rs`). Accepted. A signer timeout could short-circuit the
  rest of the pass.
- **`index.lock` after a timeout.** The plan-completion commit (`fs/plan_lifecycle/commit.rs`) runs
  `git commit` under `SIGN_TIMEOUT`; a timeout SIGKILLs it while it holds `index.lock`, leaving a stale
  `.git/index.lock` in the main checkout. `commit-tree` plus `update-ref` would avoid it. The single
  `signing::installed()` argument to `commit_signed` is not mutation-proof, since covering it needs
  the process-wide `OnceLock` installed in a lib test.
- **Merge-scope `MERGE_HEAD`.** The core accepts the target's tip or any ancestor. A session can point
  `MERGE_HEAD` at an old target commit that holds a since-removed gitlink or state path, and that
  entry then passes as `MERGE_HEAD`'s own. Requiring the tip (with a retry when the target moves)
  closes it. A Merge scope without `merging_into` skips the check silently; only the daemon sets it,
  so the target could become part of the scope, or the core could refuse the scope without it.
- **Signing failure class.** Under `-S` every `commit-tree` failure is a signing failure, so a
  missing git identity gets a block reason telling the operator to fix gpg-agent or pinentry; the
  detail text still shows the real cause. The signer stderr tail (key paths, agent sockets) reaches the
  session through the refusal reason: useful to the operator, exposed to the session.
- **Merge hold wording.** `merge_signing_reason` names `human-review --approve`, which requeues a fresh
  Stage session on the reused worktree; in Merge scope the reason also carries `manual_merge_steps`
  (`--force-complete`), so it names two remedies. A requeued session inherits `MERGE_HEAD` and a staged
  resolution and is refused until it aborts the merge. Decision: `--approve` stays; naming only
  `--force-complete` and putting the remedy before the 1,000-byte signer tail (`loom status` cuts at
  200 characters) is the alternative.
- **Message validation edge.** `Co-authored-by : Claude` (a space before the colon, valid to git's
  trailer parser) without a noreply address passes `validate_commit_message`, while
  `Co-authored-by: Claude Monet <...>` is refused. Both are best-effort.
- **Completion guard cost.** `refuse_uncommitted_index` adds up to three git subprocesses inside
  `locked_dir_update(&sessions_dir)`, a blocking flock with no timeout that the tick thread's session
  writes also take. The check is read-only and could run before the lock, like `check_completion_gates`.
- **Test coverage.** `inbox_drain.rs`'s trait forward to `Orchestrator::hold_merge_for_signing` is
  covered by wiring grep only (the drain test uses `FakeHost`, the orchestrator test calls the method
  directly). `daemon_owned_commits_contracts.rs` is a frozen contract file: `planted_hooks_never_run`
  has no positive control (only `reference-transaction` has detection power, and a `noexec` `TMPDIR`
  lets a mutant pass; a control that fires the hooks through the test's `git()` helper would fix it),
  `staged_state_path_is_refused` asserts only `is_err()`, and three message tests in
  `commands/stage/commit/tests.rs` keep a redundant leading `is_err()` assertion.
  `tests/e2e/uncommitted_changes.rs` calls `run::execute` (foreground) three times, so it reaches
  `signing::take_from_process` and removes `GNUPGHOME`/`SSH_AUTH_SOCK` from the e2e test process
  (benign there).
- **Worktree id derivation.** `stage.worktree.unwrap_or(stage.id)` plus `validate_id` is repeated in
  `orchestrator/adjudication/session.rs` and `adjudication/prompt/execution_site.rs`; the helper
  `git::worktree::stage_worktree_path` serves the commit handler, the completion guard, `observer.rs`
  and `verify/contracts/site.rs`. The adjudication sites stay because they are infallible with their own
  fallbacks.

## Stall Parking and the Login Probe: Open Suggestions

- **Park-time probe blocks the tick.** `park_never_worked` runs `claude auth status` (bounded at
  `PROBE_TIMEOUT`, 30 s, in `claude/auth.rs`) on the orchestrator poll thread. Several stages parked in
  one tick during a hung or offline `claude` could freeze it for N x 30 s. Probe once per tick, cache a
  failed probe, or use a shorter bound at that call site.
- **Routing is untested.** No test proves `announce_needs_human_review` routes the reason through
  `review_headline`: replacing `review_reason.map(review_headline)` with the raw reason passes every
  test and puts pane text back in `orchestrator.log` and the notification. Extracting a pure function
  that returns the printed line and the notification reason would make it testable.
- **First-call stages.** Stall handling uses the stage's idle budget. Host-observed command progress and native ownership can defer recovery. See [Heartbeat and Activity](../architecture/status-data-model.md#heartbeat-and-activity).

## Test-Code Hygiene Left As Is

Small items judged low value, recorded so they are not rediscovered:

- The BSD shim setup is repeated in `worker_evidence/setup.rs` and `_bsd_path.sh`.
- `a_socket_path_past_the_limit_refuses_the_run` in `commands/run/daemon_child.rs` tests
  `run/mod.rs::require_socket_path_fits` and belongs in `commands/run/tests/`.
- `verify/review/gate_hint_tests.rs` plants a FIFO at `starts.jsonl` only and hangs instead of failing
  if `O_NONBLOCK` is ever removed; running `harvest_hint` on a thread with `recv_timeout` would turn it
  into an assertion, and `stop-skips.jsonl` goes through the same `read_ledger`.

## Recurring Mistakes Awaiting a Check

Each recurred after its lesson was recorded, so a check beats another paragraph:

- **Reviewer rounds go unrecorded.** Six more `loom-code-reviewer` runs (design-foundation, help, reading-experience, feature-model) ended with `loom stage review status` showing 0 rounds and N stop events not harvested. Causes seen: the reviewer delivers through `SubagentHandback` even when told not to and the harness indents the report, so the `loom-review` fence is not at column zero; the daemon socket is unreachable from the stage sandbox; and a version 1 plan never records rounds at all. Proposal: let the harvest accept an indented fence, and have `loom stage review status` say when the plan is version 1.
- **Completion started in the background.** The plan-writer gate conventions advise `run_in_background` for the
  completion command, which the broker cannot read. Proposal: drop the advice and add a `loom plan verify` note
  for gate text that names it ([Completion Started With `run_in_background`](../mistakes/completion-broker-credential.md#completion-started-with-run_in_background-reached-no-broker-2026-10-06)).

## Tooling and test-fixture constraints

The unwired-file detector is graph-based (`verify/wiring_detection.rs:37-115`), with incomplete or unresolved evidence reported as uncertain. Any remaining `#[path]` false-positive report needs a fixture showing the current extractor/resolver evidence; it is not a grep-only detector.

A stage's longest worker bounds its wall-clock progress. Brief balancing remains a planning consideration, with no automatic balancing policy. PTY shutdown tests using subsecond wall-clock assertions can be load-sensitive; prefer observable retirement plus a generous bounded deadline when revising those fixtures.

## Busy Status Follow-Ups

Open items left by the scheduler busy-status plan (`busy::while_busy`, the tick's busy line, `busy::loop_state`; see [Daemon Liveness and Loop Health](../architecture/status-data-model.md#daemon-liveness-and-loop-health)). None blocks the feature.

### Derivation Duplicated Across Surfaces

- The stall cause (stale tick versus global ceiling) is re-derived in `scheduling_report_loop.rs` (`age_secs < STALL_THRESHOLD_SECS`) and `ui/tui/ledger/header_daemon.rs`, so a change to a `loop_state` rule can leave surfaces disagreeing. Carry the cause in `LoopState::Stalled`, with a `stalled_by_global_ceiling()` helper that keeps the Stalled shape.
- `tick::read` runs twice per invocation: `alerts()` and `loop_state_for()` in `commands/status.rs`, and `alerts()` and the snapshot in `commands/status/web/model.rs`. A frame crossing a boundary can show a busy payload that disagrees with its alert. Read once and pass the `Tick` to both.
- `BusyOp` variants are listed in `parse`, `busy_tests.rs` and `schema_parity.rs`. A `BusyOp::ALL` const helps only when paired with a compile-time exhaustive match (as `schema_parity.rs` has); used alone it would hide a missing variant.
- `valid_stage_id` in `tick.rs` overlaps `agent_state::is_safe_id` (`agent_state/safe_id.rs`); the busy-line rule does not require an alphanumeric first byte, so the two stay separate. Keep the local one and say why in its comment if it is touched.

### `while_busy` Hardening Not Enforced

- No nesting, and the closure must not write the tick: documented in `busy.rs`, not checked. A `debug_assert` or thread-local depth guard in `while_busy_every` would catch a violation.
- `while_busy_every` with interval 0 makes `park_timeout(0)` spin and rewrite the tick continuously. Floor the interval in `restamp` (for example `interval.max(10ms)`); only tests call it.
- `record_busy` has a `debug_assert` on the stage-id rule, which panics the scheduler thread in a debug build for a hand-edited id. Ids that passed `validate_id` cannot trigger it.
- `tick::read` uses an unbounded `read_to_string` on every TUI refresh and web frame; cap it (`take(1024)`).
- The fixed temp name `orchestrator.tick.tmp` follows a planted symlink on write. The direct write had the same exposure; `.loom/work` is already trusted state.

### Test Gaps

- Only provisioning and `before_stage` checks have a regression test that proves the busy line while the wrapped call runs. The other call sites have none: `stage_spawn_signal.rs`, `stage_spawn.rs`, `stage_knowledge.rs`, `merge_resolved.rs`, `resolver_exit.rs`.
- `daemon_line.rs` `only_the_loop_state_makes_the_headline_stalled` takes no alerts, so its name overclaims; it is the only Running plus Ticking assertion, so rename it rather than delete.
- The 64-column fallback test in `header_daemon.rs` hard-codes `64 - 19 - 12`; render through `top_line` at `MIN_COLS` so it tracks `NAME_ROOM` and logo width.
- `provision_gate_pin_tests.rs` ordering check uses `sleep 1`. It is unnecessary while `started_at` keeps nanosecond precision (a single wrap yields an equal `started_at`, so `>` still rejects the regression); drop it, or keep at least 1 s if `started_at` ever truncates coarser.

### Web Clock

`web/src/lib/format.ts` computes busy elapsed time from the browser clock against the daemon's `started_at`, so a remote browser with clock skew misreports the ceiling tone; anchoring on the snapshot's `generated_at` would fix it. It truncates with `Math.floor`, matching Rust's `num_seconds`.

## Bedrock, Vertex and Foundry Sign-In Through Environment Variables Does Not Reach Sessions

Claude Code can sign in through a cloud provider chosen by environment variables: `CLAUDE_CODE_USE_BEDROCK`, `CLAUDE_CODE_USE_VERTEX` or `CLAUDE_CODE_USE_FOUNDRY`, with that provider's own region, project, resource and credential variables (`AWS_*`, `CLOUD_ML_REGION`, `ANTHROPIC_VERTEX_PROJECT_ID`, `ANTHROPIC_FOUNDRY_*`). `process/environment.rs::AGENT_SESSION_ENV_NAMES` lists none of them, and stage sessions, planner sessions and the login probe all run under that list. Someone whose only sign-in is through these variables gets a refusal from `loom run` (`commands/run/auth_preflight.rs`) and a read-only planner (`plan_server/prereq.rs`).

Measured on Claude Code 2.1.357 with invented values: `claude auth status --json` reports `loggedIn: true` and `authMethod: third_party` for each of the three when it sees the variables, and also for Bedrock selected in the `env` block of a settings file. Sessions load the user's settings, so the `env` block of `~/.claude/settings.json` is the likely workaround. No stage has been run that way.

A fix has to pass the variables to `claude` alone, keep the secret ones from the agent's commands with `sandbox.credentials.envVars`, and leave out names an ordinary build also reads (`AWS_PROFILE`, `GOOGLE_APPLICATION_CREDENTIALS`) unless a provider is selected. Credentials the provider's tools keep in files (`~/.aws`, `~/.config/gcloud`) are denied to the agent's commands and need a check that `claude` itself still reads them.

## Linux CI Jobs Still Resolve Java Through Adoptium

The `test` job of `.github/workflows/ci.yml` and the `toolchain-probes` job of `.github/workflows/nightly.yml` use `actions/setup-java` with `distribution: temurin`. When the runner image holds no matching JDK, the action asks `api.adoptium.net`, which was taken offline during a security incident on 2026-12-24 and answered HTTP 403. These jobs passed during the outage. If one fails at `Set up Java` with that 403, give it `distribution: corretto`, as the `test-macos` and `macos-probes` jobs have. The macOS jobs can return to Temurin once the API is back.

## A macOS Launch Without PATH Gives claude Only the Xcode Directories

`stage_cache/session.rs::wrapper_exports` passes the host `PATH` to `DeveloperTools::environment`, and `stage_cache/environment.rs::developer_tools` appends it only when it is set and not empty. The resulting `PATH` replaces the wrapper's own, including its `/usr/bin:/bin` default (`wrapper/script_text.rs`). When loom runs on macOS with `PATH` unset or empty, claude would find no shell. Read from the code, not observed: a normal launch always has `PATH`. The remedy is the same `/usr/bin:/bin` default in `wrapper_exports`.

## The Pre-Push Hook Still Outlasts the Push Connection on a Cold Build

`loom/.githooks/pre-push` compiles clippy, rustdoc and every test target while git holds an idle connection to the remote. With a cold build cache on 2026-12-24 it ran past ten minutes, GitHub closed the connection, and `git push` exited 141 with nothing pushed although every check had passed. A second push with the warm cache finished in under a minute. Until the checks run before git connects, warm the cache first or push again, and confirm the push from its exit status ([cause](../mistakes/ci-toolchain-and-cargo.md)).

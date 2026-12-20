# Detached Spawn In Tests

>

## Never Spawn a Surviving Process From a Test (2026-08-21)

**What happened:** the prompt hook's background self-heal
(`commands/hook/reconcile_graph.rs::spawn_if_needed`, Appendix A.12 of the
retrieval-precision proposal) launches a detached `loom hook reconcile-graph`
with `process_group(0)` so it survives the hook's exit. Seven tests in
`commands/hook/tests_user_prompt_e2e.rs` drive `retrieve_for_prompt`, which
calls it. One of those tests removes `LOOM_WORK_DIR` on purpose to exercise the
checkout fallback — so `WorkDir::new(".")` searched UPWARD from the crate
directory and resolved to the real loom checkout instead of a fixture. Its
semantic layer is genuinely stale, so the spawn fired against an 8,500-node
repository. Every `cargo test` run leaked more children, each walking the whole
tree through tree-sitter. The machine exhausted 125 GB and had to be rebooted.

**Why:** three ordinary decisions composed into a runaway.

- `WorkDir::new` searching upward is correct for reading and dangerous for
  writing: a test's working directory is inside the real repo, so an unset
  environment variable does not fail, it silently retargets the real checkout.
- `process_group(0)` is exactly right for the production hook and exactly wrong
  under a test harness, which exits without reaping what it started.
- `cargo test` reports nothing about a leaked child. The suite goes green while
  the children keep running, so the cost lands on the next run, not this one.

**Prevention:**

- Guard process creation at the lowest level — the function that calls
  `Command::spawn` — never at the caller. The staleness check, lock decision and
  lock claim above it stay under test; only the spawn is suppressed.
- `cfg!(test)` covers `#[cfg(test)]` modules in this crate but NOT the
  integration targets under `loom/tests/*.rs`, which link the lib built without
  it. Cover both, e.g. an `AtomicBool` defaulting to `!cfg!(test)`.
- Never start expensive background work against a project root reached only by
  an upward directory walk. Inference is fine for READING an index, not for
  spawning work against it: require an explicit `LOOM_WORK_DIR`, or an existing
  `.loom/cache/context-v1` proving loom already maintains this checkout.
- When reviewing any `Command::spawn`, ask what happens when a test reaches it.

**Fix:** spawn guarded by an `AtomicBool` defaulting to `!cfg!(test)`, plus an
inferred-root refusal in `spawn_if_needed`, plus a test asserting the guard is
in force so it cannot regress silently.

## Drop Order Deleted a tmux Socket Before kill-server Ran (2026-10-02)

**What happened**: every full test run left four `tmux` servers alive (`-s loom-web-term-stage`); 188 had accumulated.

**Why**: `loom/tests/e2e/web_terminal.rs` `Fixture` declared its `TmuxTmpDirGuard` before its `TmuxServerGuard`. Rust drops fields in declaration order, so the isolated socket directory was deleted first and `tmux -S <socket> kill-server` failed silently.

**Prevention**: declare a process guard before the guard that removes what it needs (fields drop top to bottom), make the kill wait for the process to exit, and count leftover processes before and after a test run.

**Fix**: field order swapped, a bounded wait added (`loom/tests/e2e/tmux_guards.rs`); the leaked servers were killed.

## Rebinding a Just-Dropped Listener Races Concurrent Child Spawns

**What happened:** `web_server::serve::tests::zero_slots_still_waits_for_the_worker_resource_owner` passed alone and failed once in the parallel lib run with `AddrInUse` when it rebound the address its dropped listener had held.

**Why:** std opens listeners with `SOCK_CLOEXEC`, but a child another test thread is spawning holds a copy of every descriptor between fork and exec, so the address stays bound after this process drops its last copy. Measured: 620 of 20000 rebinds busy with four threads spawning `/bin/true` (max wait 0.9 ms), none without spawners.

**Prevention:** prove release through ownership first (a completion flag or `Arc` count), then retry the rebind on `AddrInUse` with a short deadline (1 s), so a listener this process still owns fails the test.

**Fix:** `rebind_when_released` in `loom/src/web_server/serve_tests.rs`.

## Test Planning Servers Ran the Real Quota Poller

**What happened:** plan_server tests failed intermittently on macOS. Two wildcard-bind tests got 408 (request head timed out) and others reported `still stopping`. Later, a lib test binary launched directly (its path run in a loop, without `cargo test`) started the real poller in every planning-server test again: the tests printed `quota: claude: failed to open quota lock` and ran the real `codex app-server`, and the extra child spawns widened the fork windows behind other flakes.

**Why:** the tests dialed the listener's `local_addr()`, `0.0.0.0:<port>`, and a host network filter (Little Snitch) can hold a new binary's non-loopback flows past the server's 5 s head timeout. Separately, every test server started the real quota poller: it read the login keychain, called the usage endpoint, ran `codex` and wrote `~/.loom/quota`. A joined poll outlasted the 3 s stop timeout, in production too. The first guard was only the `TEST_LOOM_NO_QUOTA_POLL` variable from the workspace `.cargo/config.toml` `[env]`, which a directly launched test binary never receives.

**Prevention:** a test client dials loopback for a wildcard bind. No test starts a worker that reaches the keychain, the network or the real home directory. On macOS the keychain ignores HOME, so a temp HOME does not isolate it. A worker that writes only timestamped caches is never joined by server stop. A guard that keeps in-crate tests off real state is compiled in (`cfg!(test)`); an environment variable from the Cargo config covers only binaries Cargo launches and the processes they spawn.

**Fix:** `dial` in `plan_server/tests/support.rs`. `run_quota_poller` returns at once under `cfg!(test)` or when `TEST_LOOM_NO_QUOTA_POLL` is set; the variable stays for the `loom` processes tests spawn, and it is not `LOOM_`-prefixed because server test helpers strip `LOOM_*` from spawned processes. `summaries::start_quota_poller` detaches the poller from stop. Regression: `a_quota_poll_in_flight_does_not_hold_up_stop`.

## Planning-Server Tests Raced Forked Children and a Changed `LOOM_HOME`

**What happened:** five tests failed intermittently in the lib test binary, one of them in a host-job dry run of a pending plan: a connect expected to be refused right after a server stop succeeded (`tests::ws::the_server_keeps_serving_while_shutdown_drains`); a port probed free by bind-and-drop was busy at the next bind (`an_omitted_port_walks_past_a_busy_default`); a just-written fake `loom` failed to exec with `ExecutableFileBusy`; and two drafts tests listed nothing because they resolved the runtime directory themselves and the server resolved it again after a `#[serial]` test had changed `LOOM_HOME`. Every cause was already recorded in [test-concurrency-and-fixtures](test-concurrency-and-fixtures.md) (the forked descriptor copy, ETXTBSY, the non-serial env reader); the tests were written without applying those rules.

**Why:** a child forked on another test thread holds a copy of every descriptor until its exec. A closed listener therefore stays bound and accepts a connect for that long, and a dropped probe listener keeps its port. `#[serial]` keeps a test apart only from other `#[serial]` tests.

**Prevention:** prove a listener was released with `web_server::listener::rebind_when_released` (it polls the bind to a deadline and holds the address); never assert that a connect is refused or that a dropped probe left a port free. A probe-then-bind scenario repeats until an attempt agrees with its probe, and fails when none does. A spawn of an executable that a test or an updater may have just written goes through `process::spawn_retrying_text_busy`. A test that reads a `LOOM_HOME`-derived path twice (itself and through the code under test) is `#[serial_test::parallel]`, or passes the path in. Confirm a flake fix by repetition of the directly launched test binary at its default thread count, which shows these races far more often than `cargo test` with the pinned thread count.

**Fix:** `rebind_when_released` shared from `web_server/listener.rs`; the retry in `plan_server/run/child.rs`, `pressure::spawn_codex_logged` and `process::run_bounded`; `#[serial_test::parallel]` on the two drafts tests; the repeat in the two default-port tests.

## A Full-Binary Sweep Found Five More Tests That Assumed a Drop Closes at Once or Read the Ambient Home

**What happened:** five runs of the whole lib test binary at its default thread count failed in four tests intermittently and one always: two `daemon::wire` tests expected EOF right after `drop(sender)`; `fs::append_contract_tests::safe_open_append_holds_lock` expected a flock free right after the holder dropped; the resolver verification test of the merge handler ran a confined criterion, which creates the stage build cache under the process `HOME`, and passed only while a `#[serial]` test happened to have the cache pinned (in a plain shell it wrote to the real home); one provision-gate test lacked the confined-command guard of its siblings.

**Why:** the same fork window as above for the first three: a descriptor copy in a child that has not exec'd keeps a socket open and a flock held. The fourth read process state that only serial tests set.

**Prevention:** mark a socket closed with `shutdown(Shutdown::Both)` before the drop; observe a flock release with a bounded poll. A test that runs a confined criterion pins the cache with `test_cache_env::CacheEnv::pin()` and is `#[serial]`; a test that starts a confined command begins with `confined_commands_runnable()`. Sweep the whole binary by repetition after adding tests that spawn processes; a filter run hides the neighbours that open the window.

**Fix:** the four test files named above; three further full runs passed with no failure.

## Planning-Server Workers Slept Until Their Tick Before Reading the Stop Flag

**What happened:** `plan_server::collab::inbox::routes::tests::test_mark_removed_seen_then_mark_all_current` failed once on the nightly macOS runner with `ShutdownPending` ("still stopping") from `server.stop()`.
**Why:** `Background::stop_and_join` joins workers one after another inside the 3 s stop budget. The room worker and the comment follower waited up to their next 1 s tick before reading their stop flag, so every hosted stop spent up to 1 s doing nothing; on an oversubscribed runner the remaining budget ran out.
**Prevention:** a worker owned with a stop flag waits at most `background::STOP_POLL` (100 ms) before reading it and keeps its tick schedule separately. To find what holds a stop, time each worker join and stop phase per test before changing any budget.
**Fix:** `STOP_POLL` in `loom/src/plan_server/background.rs`, used by the room worker, the comment follower and the inbox subscriber; regression `test_stop_ends_an_idle_worker_within_a_poll`. Measured hosted stop p95 fell from 1011 ms to 311 ms under load.

## A Review Route Test Pinned Before the Server Merged Its Own Disk Write

**What happened:** `test_approve_refuses_a_version_that_is_no_longer_current` failed once on a loaded macOS runner with 409 "The document changed again." at its second approve. The fixture seeded files after the hosted server started, and the test rewrote the document with `fs::write` and pinned it at once; the `doc/` watcher (1 s polling walk) merged the rewrite after the pin, and the version worker published `BeforeMerge` and `RepositoryChange` versions, so `latest` was no longer the pinned id.
**Why:** `pin_current` reads the disk directly, ahead of the watcher, so a write made behind a running server is versioned twice: by the pin, then by the watcher's merge up to a walk later. The test passed only because it normally ends before the first walk.
**Prevention:** seed hosted-server fixtures before the server starts (`serve_hosted_seeded`); after an out-of-band disk write, wait for `LiveEvent::VersionPublished` until `latest` holds the written text before pinning or approving. Never assume the watcher has or has not run.
**Fix:** `serve_hosted_seeded` in `plan_server/tests/support.rs`; `fixture` and `rewrite_settled` in `collab/reviews/routes_tests.rs`.

## The Settled-Accept Test Raced the Comment Follower's Startup Recovery

**What happened:** `test_settled_accept_is_stamped_at_commit` failed on a Linux CI runner with "Suggestion already answered." The test claimed an accept stamped 2000-01-01, then settled it itself; the comment follower's startup recovery (`follow.rs` `recover`) settles every accepting claim stamped at or before the follower's start, so when it ran after the claim it settled the suggestion first. The 100 ms `STOP_POLL` startup wait, which replaced a 1 s one, made recovery land inside the test more often.
**Why:** the stale claim stamp made the test's claim indistinguishable from one interrupted by a restart, which the server is built to recover on its own.
**Prevention:** a test that drives a state a background worker recovers must stamp or shape it so the worker does not own it, or wait for the worker's recovery before creating it. When a change shortens a worker's startup wait, check the tests that race that worker's first pass.
**Fix:** the claim is stamped with the current time in `collab/comments/suggest_tests.rs`.

## Tests that bound wall-clock time or sit one second from a threshold flake on macOS runners

**What happened:** On a macOS nightly, `test_short_busy_run_raises_nothing` stamped a busy run 59 s old and asserted no alert below the 60 s notice, and `test_assigning_to_a_crowd_of_two_hundred_is_fast` asserted colour assignment for 200 people took under 50 ms. The first saw 60 s; the second took 78 ms.

**Why:** The tick stamp drops sub-seconds and `alerts` reads the clock later, so one loaded second pushes 59 to 60. A 50 ms bound on a 1 ms operation measures the runner's load, which on shared macOS runners reaches tens of milliseconds.

**Prevention:** Place a fixture well inside the side of a threshold it tests (30 s for a 60 s notice), and test the exact boundary with a fixed `now`. A performance bound catches a change in growth (seconds), so set it near a second, not tens of milliseconds.

**Fix:** The busy fixture is 30 s old; the crowd bound is 1 s.

## Time bounds sized to a quick expectation flaked under load and could not rule out what they targeted

**What happened:** A sweep found tests asserting 50-500 ms bounds (frame latency, hook start, thread joins, cleanup deadlines), fixed sleeps standing in for readiness (a shell's WINCH trap, a child's exit, a worker's CPU progress, a body read starting), and a wake test whose bound was the only proof the wake happened.

**Why:** A loaded macOS runner stalls a thread for tens to hundreds of milliseconds. A 100 ms deadline with a 500 ms bound also cannot detect a 1 s grace added on top. Loosening a bound that was the only evidence of a behaviour leaves the test unable to fail.

**Prevention:** Wait on a readiness signal (a printed `ready`, `waitid(WNOWAIT)`, a cfg(test) probe such as `BodyReadProbe` or the `woken_stops` counter) instead of sleeping. Size a bound from the extension it rules out (deadline above any grace, bound below the next tick), and prove a mechanism with a counter, never with a tight time limit. Check a replacement bound against the real period it derives from.

**Fix:** The tests in the plan-server, web-server, daemon, process-cleanup, PTY, bridge and heartbeat modules wait on signals or use bounds sized this way.

## Non-serial tests resolved their runtime through the LOOM_HOME a serial test overwrote and deleted

**What happened:** `first_sign_in_becomes_superowner`, `grant_applies_at_first_sign_in` and `chat_commands_checked` failed intermittently (a fresh database after restart, ENOENT or SQLite IOERR_FSTAT on `records.sqlite`). Run beside the guidance modules with 8 threads they failed 11 of 15 times.

**Why:** Under `cfg(test)`, `loom_user_dir()` (`planning/runtime.rs`) reads `LOOM_HOME`. `#[serial]` tests set it to a `TempDir` for their whole body; a non-serial hosted fixture calling `server_runtime_paths` in that window placed its records under that home, which was deleted when the serial test ended. `#[serial]` only orders serial tests against each other.

**Prevention:** A non-serial test fixture passes an explicit directory under its own `TempDir` (`fixture_runtime` in `plan_server/tests/support.rs`) and never resolves through `server_runtime_paths` or `loom_user_dir`. A test that must read ambient state is `#[serial]` or `#[serial_test::parallel]`.

**Fix:** Hosted fixtures (`serve_hosted`, `launch_hosted`, `serve_recording`, `serve_without_claude`, `start_held`) resolve through `fixture_runtime`. The solo-server tests that call `server_runtime_paths` directly still share the exposure.

## Serial tests rewrote PATH and HOME under concurrent non-serial tests

**What happened:** Several `#[serial]` tests replaced `PATH` (stub `tmux`, `claude`, `codex`, or `<bin>:/usr/bin:/bin`) or removed `HOME` for their whole body, while non-serial tests in the same process spawned `git`, `tmux` or `cargo`.

**Why:** The environment is process-wide; `#[serial]` does not stop non-serial tests from running beside it.

**Prevention:** A test reaches a stub binary through a seam the code under test consults (`claude::test_override`, `codex::TEST_CODEX_PATH`, `confine_test_path`, `PaneReads`), or sets the variable on the spawned `Command`. Never `set_var` `PATH` or `HOME`. `CacheEnv::pin` and a few stage-cache tests still set `HOME` process-wide.

**Fix:** The seven tests named in the sweep use those seams.

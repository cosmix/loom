# Macos Socket And Pty Tests

> macOS socket, PTY and /bin/true traps

## Socket Tests That Unwrap setsockopt After the Peer Closed

**What happened:** `subscriber_contract_tests::eof_with_a_live_daemon_reconnects` failed on the macOS nightly lane with EINVAL at `stream.set_read_timeout(..).unwrap()`.
**Why:** macOS `setsockopt` returns EINVAL once the peer has closed the stream; the fake daemon drops the connection right after the subscription, so the call raced the close. Linux accepts the call.
**Prevention:** a test whose fake peer closes right after a handshake treats `set_read_timeout`/`set_write_timeout` failure as harmless (`.ok()`), as production `TuiApp::connect_and_subscribe` does; the following read reports EOF.
**Fix:** `commands/status/ui/tui/subscriber_contract_tests.rs::first_subscription` ignores the error.

## Slow-Reader Tests Paced in Messages Instead of Bytes

**What happened:** `tests_bridge::liveness::bridge_survives_a_client_that_reads_slowly` hit its 60 s budget on macOS every run while passing on Linux.
**Why:** the test read one WebSocket message per 250 ms tick. A macOS PTY read returns 1 KiB against up to 16 KiB on Linux, so the 300 KiB transfer was about 300 messages (75 s) on macOS and 19 on Linux.
**Prevention:** pace a slow reader by bytes per tick, never by messages or frames; frame size follows the platform's PTY read size.
**Fix:** `commands/status/web/terminal/tests_bridge/liveness.rs::take_tick` reads up to 16 KiB per tick.

## Dead unix sockets and late flock release on macOS

**What happened:** tests that made a dead socket with `drop(UnixListener::bind(..))` saw it still accept on macOS (viewer ownership could not be verified), and `verdict_wait` saw its dropped lease still `Held`.
**Why:** macOS std sets close-on-exec only after `socket(2)`/`open(2)` return; a child forked concurrently by another test inherits the listener or the flock until it execs. Linux sets `SOCK_CLOEXEC`/`O_CLOEXEC` atomically.
**Prevention:** a socket nothing listens on comes from `tmux::tests_dead_socket::leave_dead_socket` (bind without listen); a probe right after dropping a lock polls (`assert_lease_free`).
**Fix:** both helpers, used at every call site that probes for a listener or the lease.

## Rejected connections reset on macOS

**What happened:** `socket_edges` tests read `Connection reset by peer` instead of the 503 from `reject_unavailable`.
**Why:** the server reads only bytes already arrived, writes the 503 and closes; unread request bytes make the close an RST, and macOS drops the queued 503 while Linux delivers it.
**Prevention:** a test of a reject-and-close path that rejects at accept sends nothing and reads the answer, so nothing is unread and the close is a FIN; a test that must send a request first counts `ConnectionReset`/`BrokenPipe` as answered-and-closed. Retrying does not help: a loaded runner loses the race on every attempt.
**Fix:** `socket_edges.rs::answer_at_the_cap` sends nothing; the trickler test counts a reset as answered.

## Linux-Only Exec Limits and Uncanonicalized Temp Paths in Lib Tests

**What happened:** two lib tests failed only in the macOS nightly. One made a criterion fail to start with a 200,000-byte argument; the other compared a resolved checkout root to the raw temp dir path.
**Why:** the per-argument limit (`MAX_ARG_STRLEN`, 128 KiB) is Linux-only, since macOS has only the total `ARG_MAX`. And macOS's temp dir sits under the `/var` -> `/private/var` link, so a canonicalized root differs from the raw path.
**Prevention:** make a spawn fail structurally, with a NUL byte in an argument (`Command::spawn` refuses it on every Unix); compare a resolved path with `canonicalize()` on both sides.
**Fix:** both tests; the second is `map/quick/tests.rs` (`a_subdirectory_reads_the_checkout_it_is_in`).

## Load-Sensitive macOS Test Assumptions: Deadline Headroom, HOME Races, One-Shot Census Reads

**What happened:** three lib tests failed in one macOS nightly and passed in the run before. `late_blocked_hook_shares_original_deadline` left about 125 ms of headroom for scheduler delay. `repair_converges_on_a_malformed_hooks_block` was not serial and read `HOME` twice while serial siblings repointed it. `native_macos_quiescence_finds_and_kills_a_fresh_session_and_its_children` called the host confined after one `Denied` census read of a child that was still in `execve`.
**Why:** a loaded runner stretches every wake-up and start-up window. `Denied` from `macos_procs.rs` also covers transient `KERN_PROCARGS2` failures.
**Prevention:** measure a deadline from the instant the test controls and leave headroom of the same order as the budget. Any test that reads `HOME`-derived paths is `#[serial]` and isolates `HOME`. Poll a census until a bound before calling a host refused, since a real confinement refuses for the whole bound.
**Fix:** `plan_server/shutdown_tests.rs`, `fs/permissions/drift/tests.rs`, `native_worker/boundary/quiescence_tests.rs` (`census_refused` polls up to `SETTLE`).

## A Test Stubbed a Binary as a Symlink to /bin/true, Which macOS Lacks

**What happened:** three `commands::pressure::dispatch_tests` cases failed on the macOS nightly lib and host-lane jobs with "claude binary not found in PATH": the fixture put a `bin/claude` symlink to `/bin/true` first on PATH. Linux CI passed.

**Why:** macOS ships `true` only at `/usr/bin/true`, so the link dangled and the claude lookup skipped it. The dry-run case passed because it never resolves claude.

**Prevention:** a test that needs a stub executable on PATH writes a `#!/bin/sh` script with mode 0755 into its scratch directory; never link to or exec `/bin/true` in a test that runs on macOS.

**Fix:** the fixture writes `bin/claude` as an `exit 0` script.

## A Fixture Host Map Without PATH Left claude No Shell on macOS (2026-12-24)

**What happened:** `a_command_gets_every_stage_cache_variable_under_bash_and_zsh` (`orchestrator/terminal/launch/wrapper/tests_command_env.rs`) passed on Linux and failed the nightly macOS lib job with `No such file or directory` when it started a shell.

**Why:** the fixture's host variable map held only `HOME`. On macOS `wrapper_exports` builds `PATH` from the Xcode directories plus the map's `PATH`, so claude's `PATH` held no shell. Linux has no developer tools to add, so the gap did not show. The sibling test checked `PATH` on Linux only.

**Prevention:** a fixture that stands in for the host environment carries every variable the code under test reads from it, `PATH` included. An assertion limited to one platform gets a counterpart for the other.

**Fix:** the map carries `PATH=/usr/bin:/bin`, the sibling test checks on every platform that claude's `PATH` ends with it, and a failed spawn names the shell and the `PATH`.

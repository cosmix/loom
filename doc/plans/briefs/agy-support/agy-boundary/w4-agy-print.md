# w4-agy-print: the confined one-shot runner, its owner thread and its parser

Tier: sonnet (`loom-software-engineer`, effort high). You are a leaf worker: spawn no
subagents, run no git, touch only the files you own. Read doc/plans/briefs/agy-support/common.md
first (section 2 "Print mode" is the protocol; section 4 S1 "crate::agy::print" pins every name
below, including the owner rule and the teardown), then the stage description's PUBLIC SURFACE
and INVARIANTS (the signal), then this brief. The frozen contract files
loom/src/agy/contract_tests.rs, loom/src/native_worker/boundary/agy_contract_tests.rs and
loom/tests/agy_cli_contracts.rs are read-only.

## Files you own

- loom/src/agy/print.rs (types, constants, AgyRunEnd, spawn_print, run_print, usage_json,
  PrintRun)
- loom/src/agy/print_stop.rs (PrintStop)
- loom/src/agy/print_parse.rs (prompt_line, parse_print_outcome, collect_result_lines; no I/O
  but the reader it is given)
- loom/src/agy/print_run.rs (the owner thread, the start sequence and the teardown)
- loom/src/agy/print_tests.rs, loom/src/agy/print_parse_tests.rs

print.rs declares #[path = "print_stop.rs"] mod stop;, #[path = "print_parse.rs"] mod parse;
and #[path = "print_run.rs"] mod run; and re-exports the pinned public items; test modules are
declared the same way. Read-only: agy/mod.rs (w5), agy/home.rs and agy/launch.rs (w3: RunHome
with mark_spawn_begun, record_boundary, finish and remove), the boundary and supervisor (w1:
retire_recorded and stop_unrecorded become pub(crate); w2), and the patterns named below.

## Types and pure functions

Exactly the pinned names, fields and derives (PrintRequest has no extra_writable).
parse_print_outcome: split on newlines, keep the lines that parse as a serde_json object with
"event" equal to "result", take the last; its "result" object must exist; status "SUCCESS"
gives Success, "ERROR" gives Error, any other value is an error naming it; response,
finished_reason and error are strings when present; usage maps input_tokens, output_tokens,
thinking_tokens, cache_read_tokens and total_tokens by name, a missing field 0;
duration_seconds into duration_secs, missing 0.0. No result line: Err with "agy printed no
result event". prompt_line: serde_json::json! of the pinned object, to_string, plus "\n".

collect_result_lines(reader) = collect_into(reader, &mut Vec::new(), AGY_RESULT_LINE_MAX),
where the private fn collect_into(reader: impl BufRead, line: &mut Vec<u8>, max: usize) ->
std::io::Result<Vec<u8>> loops on crate::process::lines::read_bounded_line(&mut reader, line,
max + 1) (pattern: native_worker/protocol/frame.rs:35-49). A line whose retained length is
above max is dropped (read_bounded_line has already drained the rest of it from the reader
without buffering it); a line that ends at EOF without a newline is judged like any other
line; the function keeps a copy of the last line that parses as a result event and returns
it, or an empty Vec. Never use read_until or read_line: they buffer the whole line before any
check, so one unterminated line allocates without bound.

## PrintStop (print_stop.rs)

#[derive(Debug, Clone, Default)] pub struct PrintStop(Arc<StopState>), where StopState holds
the flag (Arc<AtomicBool>, shared with from_flag), a Mutex<Phase> with Phase { Idle, Running,
Done } and a Condvar. stop() sets the flag (SeqCst). stop_and_wait(limit): stop(), then wait on
the condvar while the phase is Running, up to limit; true unless the limit passed with the
phase still Running. The owner moves Idle -> Running before it creates anything and Running ->
Done after teardown, through a guard whose Drop sets Done and notifies, so a panic in the owner
cannot leave a waiter blocked. A PrintStop that already left Idle is refused by spawn_print and
usage_json with an error holding "already served a run". The flag may be set inside a signal
handler closure (ctrlc runs it on its own thread; an atomic store is all it needs). The owner
never stores to the flag on its own: a deadline, a normal exit and teardown leave a flag made by
from_flag untouched, because the daemon shares its shutdown flag through from_flag and a store
would stop the whole quota poller. Only stop() and an external store set it.

## spawn_print, in this order

On the calling thread, nothing started yet (each refusal is spawn_print's Err):
1. prompt.len() > AGY_PROMPT_MAX_BYTES: bail "the agy prompt is <n> bytes; agy takes at most
   180000". Nothing else runs first.
2. The model id via crate::agy::agy_model_id (unknown: bail before anything starts).
3. crate::agy::find_agy_path, canonicalised.
4. crate::agy::home::login_home and signed_in; not signed in: bail with AGY_NOT_SIGNED_IN.
5. crate::native_worker::boundary::host_boundary_qualified(); Err(reason): bail
   "<AGY_SANDBOX_REFUSAL>; the boundary is unavailable here: <reason>".
6. The stop handle leaves Idle (refuse one that already served a run).
Then run::start_owned spawns the owner thread (std::thread::Builder with the name
"agy-print-owner") and waits on a channel for its start report:
7. Owner: stop already set: report "not started", return Stopped (no directory, no process).
8. Owner: run id from crate::native_worker::ids::mint_invocation_id; RunHome::create(login_home,
   id, None).
9. Owner: proxy::socket_dir() and proxy::start(&socket, &crate::agy::AGY_SANDBOX_DOMAINS)
   (pub(crate) after w1; pattern supervisor/mod.rs:270-278). This call is written in
   print_run.rs, with exactly crate::agy::AGY_SANDBOX_DOMAINS as its allowlist: the stage's
   wiring check looks for it there.
10. Owner: BoundarySpec { worktree: request.cwd, launch:
    crate::agy::launch::print_launch(program, &run, request)?, proxy_socket, loom_program:
    boundary::loom_program::current()?, stage_cache: None, invocation: run id }. Any error up
    to here: run.remove(), report the error.
11. Owner: stop set now: run.remove(), report "not started", return Stopped.
12. Owner: run.mark_spawn_begun(); boundary::spawn(&spec) on the owner thread. Err(e): when
    boundary::spawn_started(&e) keep the run home (drop the RunHome value without removing:
    its lease names a spawn without an identity, which the sweep keeps until a reboot) and
    report e; otherwise run.finish(&Quiescence::Released) and report e.
13. Owner: boundary::identity_for(&spawned). Err(e): q =
    crate::native_worker::supervisor::stop_unrecorded(spawned); run.finish(&q); report e.
    This is the shared unrecorded retirement path; never improvise a kill here.
14. Owner: run.record_boundary(&identity), then spawned.activate(). Either error: teardown
    (below) with the identity, then report the error.
15. Owner: store boundary_pid as the group id; move stdin, stdout and stderr out of spawned;
    start the stdout reader (the collector given to start_owned), the stderr tail (last 8 KiB,
    pattern commands/ask/run.rs:183-220 read_capped and start_reader, cut on a char boundary)
    and a writer thread that writes the input bytes and then drops stdin (a 180 KB prompt is
    larger than a pipe buffer, so the write must not sit on the owner thread); report
    "spawned".
spawn_print returns Ok(PrintRun) for "spawned" and "not started" (wait gives Stopped), and the
error for a start error. The owner holds the spawned boundary, the identity, the run home, the
proxy and its socket directory (dropped in that order at the end: proxy first, as
supervisor/mod.rs:304).

## The owner loop (print_run.rs)

Every 50 ms, in this order:
- the stdout reader has finished, or the boundary leader has exited
  (spawned.process.wait_unreaped(Duration::ZERO) is Some; never try_wait or wait on the Child,
  which reap the leader and free its pid and group id): normal teardown, then Exited(parse);
- the stop flag is set: stop teardown, Stopped;
- Instant::now() >= deadline (start + request.timeout): stop teardown, TimedOut { after:
  request.timeout }.
Normal teardown: retire_recorded(&mut spawned.process, &identity) (EOF grace, then the group
kill and the namespace or macOS census), on Linux boundary::keep_scratch_unless_released
(&mut spawned.scratch, &quiescence) (pattern supervisor/mod.rs:330-343), join the reader
threads within REAP_GRACE_SECS, run.finish(&quiescence) (log its Err, never replace the run
result with it), drop proxy then socket directory. Stop teardown: on Linux first
crate::process::signal_group_id(group, Signal::SIGKILL) while the leader is still unreaped,
then the normal teardown (its EOF grace returns at once because the leader is dead). On macOS
skip the bare group kill: retire_recorded runs retire_mac, which needs the unreaped leader and
does the session cleanup. Exited: parse_print_outcome over the collected stdout; on a parse
error append the stderr tail. A reader that did not finish within the join bound gives
Exited(Err) holding "agy output did not close". The stop phase becomes Done only after
teardown. The owner signals and reaps nothing outside this loop and its teardown.

## PrintRun

pub struct PrintRun { owner: JoinHandle<PrintEnd>, stop: PrintStop }. is_finished(&self) =
owner.is_finished(). stopper(&self) = stop.clone(). wait(self) = owner.join(), a panic giving
Exited(Err("agy run owner panicked")). Doc comments: the deadline and a stop act whether or not
anyone waits; a PrintRun may move between threads; there is no pid() and no cancel(); other
threads end the run through the PrintStop. AgyRunEnd::into_result maps TimedOut { after } to Err
"agy did not finish within <after secs> s" and Stopped to Err "agy run stopped".

run_print(request) = spawn_print(request, &PrintStop::new())?.wait().into_result().
usage_json(timeout, stop): steps 2-6 are replaced by find_agy_path, login and host checks and the
stop check; then the same start_owned with crate::agy::launch::usage_launch, a fresh empty
temporary directory as the read-only worktree (a tempfile::TempDir the owner holds until
teardown), no input (the writer thread drops stdin at once), a collector that keeps stdout
whole up to 1 MiB (more is an Exited error holding "1 MiB"), and the deadline now + timeout;
it waits on the calling thread and returns Ok(end). A stop flag already set when usage_json is
called makes the owner report Stopped without creating a run directory.

## The test seam

start_owned is generic over what it starts, so every owner rule is tested without a process:
pub(super) trait Confined: Send { fn take_io(&mut self) -> ConfinedIo; fn exited(&mut self) ->
bool; fn retire(&mut self, kill_first: bool) -> Quiescence; } with ConfinedIo { stdin:
Option<Box<dyn Write + Send>>, stdout: Box<dyn Read + Send>, stderr: Box<dyn Read + Send> };
pub(super) fn start_owned<T: Send + 'static>(start: Box<dyn FnOnce(&PrintStop) ->
anyhow::Result<Option<Box<dyn Confined>>> + Send>, collect: Box<dyn FnOnce(Box<dyn Read +
Send>) -> anyhow::Result<T> + Send>, input: Vec<u8>, timeout: Duration, stop: PrintStop) ->
anyhow::Result<(JoinHandle<AgyRunEnd<T>>, PrintStop)> (Ok(None) from start means "not
started"). The real Confined (BoundaryRun: spawned boundary, identity, group id, run home,
proxy, socket directory) implements retire as the teardown above, including run.finish. Keep
every function under 50 lines and every production file under 400.

## Traps (doc/loom/knowledge)

- mistakes/untrusted-value-boundaries.md, "Byte-Index Slicing Panics on a Multi-Byte String From
  an Untrusted Source": the stderr tail is cut on a char boundary.
- mistakes/tests-that-cannot-fail.md, "A Negative Test Asserting Only `is_err()` Can Pass For the
  Wrong Reason": every error test checks its text.
- mistakes/detached-spawn-in-tests.md, "Never Spawn a Surviving Process From a Test", and
  mistakes/live-state-pollution.md, "A CLI Probe With Valid Input Started a Real Provider Run":
  no test starts agy or a boundary; the owner tests use the Confined fake.
- concerns/native-codex-qualification.md, "Exposure Facts": the proxy inspects no TLS; the
  allowlist is the three agy hosts and nothing else.

## Tests you add

print_parse_tests.rs: ERROR status with error and finished_reason; a line that is not JSON
before the result; a result line without newline at EOF; missing usage fields are 0; an
unknown status is an error; collect_drops_overlong_line_then_keeps_result (a 9 MiB line, then
a result line: the returned bytes are that result line, under 1 KiB);
collect_keeps_result_before_unterminated_overlong_tail (a result line, then 9 MiB with no
newline: the earlier result is returned); collect_retains_at_most_the_line_cap (collect_into
with max 1 MiB over a reader that lazily yields 64 MiB of one unterminated line in 64 KiB
chunks: Ok(empty) and line.capacity() at most 2 MiB + 64 KiB afterwards).
print_tests.rs, all through start_owned with a fake Confined whose stdout is a reader fed from a
std::sync::mpsc channel (a read blocks until the test sends or drops the sender) and which
counts retire calls and records kill_first:
- deadline_ends_a_stalled_run_without_a_waiter: timeout 200 ms, the fake never writes or
  exits; the test sleeps 1 s without calling wait or is_finished (a caller busy elsewhere,
  as the terminal is while Claude runs), then is_finished() is true, retire ran once with
  kill_first true, and wait() is TimedOut { after: 200 ms };
- stop_before_spawn_starts_nothing: stop() before start_owned; the start closure is never
  called (a counter stays 0) and wait() is Stopped;
- stop_during_spawn_is_seen: the start closure sets the stop flag and then returns the fake;
  wait() is Stopped and retire ran once;
- stop_during_run_retires_and_reports_stopped: stop_and_wait(5 s) on a stalled fake returns
  true, retire ran once with kill_first true, wait() is Stopped;
- stop_after_completion_is_a_noop: the fake writes one result line and closes stdout; wait() is
  Exited(Ok) with status Success; then stop() and stop_and_wait(1 s) return at once (true),
  and retire ran exactly once (with kill_first false);
- start_error_reaches_the_caller: the start closure returns Err("boom"); start_owned returns
  Err holding "boom" and the phase is Done;
- shared_flag_stops_a_run: a PrintStop made with from_flag(flag); the test stores true into the
  flag directly (not through stop()) while the stalled fake runs; wait() is Stopped within 2 s,
  retire ran once with kill_first true, and stop_and_wait(1 s) is true afterwards;
- deadline_leaves_a_shared_flag_unset: from_flag(flag), timeout 200 ms, a stalled fake; wait() is
  TimedOut and flag.load() is false;
- stop_with_an_unverified_boundary_keeps_the_run_directory_and_lease: the fake's retire returns
  Unverified; the run home was created under a temporary agy root; after a stop, wait() is
  Stopped and both the run directory and the lease still exist; the same test with a fake whose
  retire returns Released finds both gone (recovery of the kept pair is
  sweep_keeps_an_unreleased_boundary and sweep_reclaims_a_released_boundary in w3);
- usage_json called with an already-set flag reports Stopped and creates no run directory;
- a reused PrintStop is refused with "already served a run";
- into_result texts for TimedOut and Stopped;
- model or effort unknown refused before anything starts; a not-signed-in login home refused
  with AGY_NOT_SIGNED_IN (HOME and LOOM_HOME in a temporary directory under
  #[serial_test::serial]); usage_json and spawn_print are not reached in tests with a real agy.

## Checks

```bash
rustfmt --edition 2021 --check <each file you changed>
cargo build --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib agy::print
cargo test --manifest-path loom/Cargo.toml --lib agy::contract_tests
```

Write logs to "${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/w4-<step>.log". A failure in a file you
do not own: stop and report it. Never run the full suite.

Record mistakes, decisions and surprises at once with loom memory note or loom memory decision;
never edit doc/loom/knowledge. Report: files changed, each check with its result, anything
unresolved.

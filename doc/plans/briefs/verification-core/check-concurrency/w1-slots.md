Read doc/plans/briefs/verification-core/common.md first, in full: decisions D2.3, D2.4, D2.7 and D2.8 and the twelve rules bind you. This brief is otherwise self-contained.

# check-concurrency / w1-slots

Statements about the repository were read at 3d7d3271f, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code; comments, test names and messages hold for a project in any language (a check command, a checkout, its build output), with a toolchain named only where a test needs one; errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!`; no names of people, no home or scratch paths. You write no git and nothing under `.loom/`. A test that spawns or signals a process owns it through `crate::test_stand_in` and passes `cargo test --manifest-path loom/Cargo.toml --test integration stand_in_signal_guard`.

Agent: `loom-senior-software-engineer` (opus), effort medium. Start first: every other worker of the stage compiles against your API, which is pinned below and must not move.

## Problem

D2.3: a check command of a host job holds a check slot while it runs; the ceiling `ceilings.check_commands` counts commands across every job of one project; an integration-verify command and an `exclusive` criterion hold every slot. A gate job is its own process (`host_verify/runner.rs` spawns `loom stage verify-host`), so the slot is a counted semaphore across processes. You build it, take it in the one function every project command of a host job passes, and make the per-command process bookkeeping safe for commands that run at once on several threads of one job.

## Files you own

- loom/src/verify/criteria/slots.rs (new)
- loom/src/verify/criteria/slots_tests.rs (new; declared at the end of slots.rs as `#[cfg(test)] #[path = "slots_tests.rs"] mod tests;`)
- loom/src/verify/criteria/mod.rs (the `pub(crate) mod slots;` line and nothing else: `host_verify`, `goal_backward/truths.rs` and two contract files name `crate::verify::criteria::slots`, which a private module refuses; the contract session adds `#[cfg(test)] mod slots_contract_tests;`, which you keep)
- loom/src/verify/criteria/executor.rs
- loom/src/verify/criteria/executor_slot_tests.rs (new; declared in executor.rs as `#[cfg(all(test, unix))] #[path = "executor_slot_tests.rs"] mod slot_tests;`)
- loom/src/verify/criteria/spawn_observer.rs
- loom/src/verify/criteria/escapees.rs
- loom/src/verify/criteria/escapees_tests.rs and loom/src/host_verify/tests_runner_group.rs (only if the `Send + Sync` bound below stops one of their observer closures from compiling)

Read-only: loom/src/verify/criteria/slots_contract_tests.rs (frozen by the contract session). loom/src/verify/criteria/confine.rs is at 400 lines: you add nothing to it.

## Facts the design rests on (3d7d3271f)

- Every project command reaches `executor.rs::run_prepared_live`: acceptance criteria and probes (`runner.rs::execute`), contract tests and impact-selected tests (`probe.rs`, through the runner), goal-backward and `after_stage` (`goal_backward/truths.rs`, `dead_code.rs`, `wiring_tests.rs` through `run_spec_in_optional_stage`), a freeze's contract runs (`contracts/freeze/prepared.rs` through `run_spec_in_stage_network`), the format gate (through the runner), and a test job's command (stage `worker-tests`, through `run_spec_in_stage_network`). The daemon's `before_stage` (`orchestrator/core/stage_preflight.rs`) and provision (`orchestrator/provision.rs`, `run_provision_with_timeout`) and the dry run (`commands/plan/verify/dry_run_exec.rs`) reach it too, in processes that are no host job.
- `spawn_observer.rs` keeps the job's observer in a `thread_local!` holding an `Rc`, behind a `!Send` guard, because a process-wide observer once captured a parallel test's spawns (knowledge: mistakes/spawn-observer-and-group-retirement-races.md, first entry). A command spawned on a thread without the observer gets no group anchor, leads its own session, and is not written to the job's `groups` file, so retiring the job never reaches it (`confine.rs::spawn_retaining_resources`, `host_verify/signals.rs`).
- Each confined command of a job gets its own anchor and process group (`host_verify/store/groups.rs::start_guarded_group` per spawn). The timeout sweep (`escapees.rs::members`) also counts as the command's an orphan in the job child's shared session that started no earlier than the leader. With two commands at once, a sibling's orphan matches. A confined Linux command lives in its own pid namespace, so the case arises under Seatbelt on macOS and under `inherit`.
- `safe_fs::open_safely` opens with `O_NOFOLLOW | O_CLOEXEC` (`fs/safe_fs.rs`). Two descriptors of one process on one file conflict under `flock`, so threads of one process that each open their own descriptor contend as processes do.
- In the lib test binary the user configuration is a thread-local redirect, unset on a fresh thread (`user_config/mod.rs::read_config_path`); a ceiling read on a criterion thread in a lib test sees the built-in default.

## The pinned API (module `crate::verify::criteria::slots`, all `pub(crate)`)

```rust
pub(crate) const SLOTS_DIR: &str = "check-slots";
/// The configuration key's own maximum, so the pool enforces what is shown.
pub(crate) const MAX_SLOTS: usize = crate::user_config::ceilings::MAX_CHECK_COMMANDS as usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotMode { One, All }
impl SlotMode {
    /// `All` for `StageType::IntegrationVerify`, `One` for every other type.
    pub(crate) fn for_stage(stage_type: StageType) -> Self;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WaitState {
    /// Time during which at least one command of the job waited, finished waits only.
    pub(crate) waited: Duration,
    /// Set while a command of the job waits now.
    pub(crate) waiting_since: Option<DateTime<Utc>>,
}

pub(crate) type Ceiling = Arc<dyn Fn() -> usize + Send + Sync>;
pub(crate) type WaitSink = Arc<dyn Fn(WaitState) + Send + Sync>;

pub(crate) struct Pool { /* state root's check-slots directory, ceiling */ } // Send + Sync
impl Pool {
    /// Creates `<state_root>/check-slots` (mode 0700) without following a link.
    pub(crate) fn new(state_root: &Path, ceiling: Ceiling) -> Result<Self>;
    /// One attempt, never sleeps; `None` when the gate is held or no slot is free.
    pub(crate) fn try_one(&self) -> Result<Option<Held>>;
    pub(crate) fn one(&self) -> Result<Held>;
    pub(crate) fn all(&self) -> Result<Held>;
}
/// Released on drop: `flock(LOCK_UN)` on each descriptor, then close.
pub(crate) struct Held { /* gate and slot descriptors */ }

pub(crate) struct JobPool { pub(crate) pool: Pool, pub(crate) mode: SlotMode, pub(crate) on_wait: WaitSink }
#[must_use = "dropping the guard leaves the job's pool"]
pub(crate) struct JobPoolGuard { /* !Send */ }
/// Install `job` for every later command this thread runs and every thread
/// `scoped` starts from it.
pub(crate) fn enter_job_pool(job: JobPool) -> JobPoolGuard;
pub(crate) fn in_job() -> bool;
/// The ceiling as read now, when this thread is in a job.
pub(crate) fn ceiling_now() -> Option<usize>;
/// Run `f` with every command this thread runs holding every slot.
pub(crate) fn exclusive<T>(f: impl FnOnce() -> T) -> T;
/// The slot(s) for one command: `None` outside a job; every slot in mode
/// `All` or inside `exclusive`; else one. Waits as long as it must.
pub(crate) fn hold_for_command() -> Result<Option<Held>>;
/// `scope.spawn(f)` with this thread's job pool and spawn observer installed
/// in the new thread for the length of `f`.
pub(crate) fn scoped<'scope, 'env, T: Send + 'scope>(
    scope: &'scope std::thread::Scope<'scope, 'env>,
    f: impl FnOnce() -> T + Send + 'scope,
) -> std::thread::ScopedJoinHandle<'scope, T>;
```

Workers w2 (the runner), w3 (the job child) and w5 (`SlotWait::from(&WaitState)`) call exactly these. Spawn observer additions, in `spawn_observer.rs`:

```rust
pub struct SpawnObserver(pub Box<dyn Fn() -> Result<GroupAnchor> + Send + Sync>); // bound added
#[derive(Clone)] pub(crate) struct ObserverHandle(/* Arc of the installed observer */);
pub(crate) fn current_observer() -> Option<ObserverHandle>;
impl ObserverHandle { pub(crate) fn install(&self) -> SpawnObserverGuard; }
/// Whether the command whose anchor leads group `anchor_pgid` has shared the
/// job child's session with another anchored command of this observer.
pub(super) fn shared_session(anchor_pgid: u32) -> bool;
```

And in `escapees.rs`: `impl Leader { pub(super) fn without_session_orphans(self) -> Self }` (sets `started` to `None`, which the sweep already reads as "count no session orphan").

## Design (settled; the reasons are what a reviewer will ask for)

1. **Files.** `<state root>/check-slots/gate` and `<state root>/check-slots/slot-<i>`, created on first use with `O_CREAT` through `open_safely` on a descriptor of the state root; a non-regular entry is an error. The kernel drops an `flock` when its holder dies, so a crashed job leaves no held slot; the files stay and cost nothing. The slots live under the state root because a daemon serves one project (D2.4, "per project").
2. **One slot.** Fast path: `try_one`. When it gives `None`, the command is waiting: enter the wait clock (item 6), then loop: take the gate `LOCK_EX` blocking; read `n = ceiling().clamp(1, MAX_SLOTS)`; for every index in `0..n` and every index of an existing `slot-<i>` file at or above `n`, try `LOCK_EX | LOCK_NB`; count the indices another holder has as busy; keep the first index below `n` you locked and release every other one you locked. When you hold one and `busy < n`, release the gate and return; otherwise release everything and the gate, sleep `POLL` (100 ms) and retry. Every decision is made under the gate and holders only ever release, so the count is exact: after a lowered ceiling no new command starts until the commands still holding indices at or above the new ceiling have drained, and a raised ceiling offers the new indices at the next attempt. The ceiling is read at every attempt, never cached (D2.4: no reload is built; a change applies to the next command).
3. **Every slot.** Take the gate `LOCK_EX` blocking and keep it in `Held`; then lock, blocking and in ascending order, every index in `0..n` and every existing slot file. While the gate is held no single taker can decide, so an all-taker waits only for commands already running: it cannot starve. Before it holds the gate it competes with single takers that hold the gate for microseconds per attempt and then sleep `POLL`. Two all-takers serialise on the gate. No deadlock: a single taker never needs the gate while it holds a slot, a thread never holds two `Held` at once, and every taker locks slots in ascending order. The fast path of `all` tries the gate and every slot with `LOCK_NB` first and only then enters the wait clock.
4. **Descriptors.** Every descriptor is `O_CLOEXEC` (`open_safely` adds it), so a command spawned on another thread holds a copy only between its fork and exec. Release with `flock(LOCK_UN)` before close, so that copy can never keep a slot locked.
5. **Thread scope.** The job pool is a `thread_local!` like the spawn observer, for the same recorded reason: the lib test binary runs `run_job` tests on parallel threads of one process, each with its own state root, and a process-wide pool would hand one test's slots to another. In production one host job is one process and its pool is entered once, on the thread that runs `run_job` (w3), before the job kind is dispatched; `scoped` hands the pool and the observer to the job's criterion threads (w2, w3). A command on a thread with no pool takes no slot: the daemon, the operator's `loom check` outside a session and the dry run never enter one.
6. **Wait clock.** Per job pool: a mutex over `{waiting: usize, since: Option<DateTime<Utc>>, waited: Duration}`. A command that must wait increments `waiting` (0 to 1 sets `since` and calls `on_wait`), and on leaving decrements it (1 to 0 adds `now - since` to `waited`, clears `since` and calls `on_wait`). `on_wait` is called under the mutex so the job file is never written out of order. The figure is the union of wait intervals: seconds during which at least one command of the job waited (D2.3 d). A command that takes its slot on the fast path writes nothing.
7. **Taking the slot** in `run_prepared_live`: `let slot = super::slots::hold_for_command()?;` before `let start = Instant::now();`, so the wait is outside the command's timeout (`child.wait(timeout)` starts after the spawn) and outside its `duration` (D2.3 c). The slot is held until the command's processes are retired and its output collected; bind it as `let _slot`, which drops at the end of the function. `run_prepared_live` is 48 lines at 1d0bfb57d and the limit is 50, so its two other changes go into small functions beside it: `fn spawn_alone(prepared: &mut PreparedCommand)` in place of the call of `prepared.spawn_retaining_resources()`, and `fn stop_escapees(leader: Leader)` in place of the call of `kill_escapees` (item 9). `spawn_alone` holds a process-wide `static SPAWN: Mutex<()>` across that one call on every system but Linux: there the standard library creates a pipe or a socket pair and marks it close-on-exec in two steps, so a command forked by a sibling thread between them would inherit this command's output pipe, keep it open after the command ended, and make a passing criterion read as one whose output never completed. Linux creates both with the flag set. Helper processes started elsewhere in the job child (git) are not covered; say so in the function's comment.
8. **Observer for several threads.** `SpawnObserver`'s callback gains `+ Send + Sync`; the thread-local holds `Arc<Installed>` where `Installed` keeps the observer and a registry of the anchors it started that are still live (anchor pgid and an `Arc<AtomicBool>` "shared"). `prepare_group` registers each new anchor: when another anchor of the same `Installed` is live, it sets every live entry's flag and its own. `GroupAnchor::retire` removes its entry (keep a `Weak<Installed>` in the anchor; `GroupAnchor::new` keeps its signature). The flag is sticky: an orphan of a sibling that ended still cannot be told apart. `current_observer`/`install` copy the `Arc` to another thread; a thread nobody installed one on still gets none, so `another_threads_spawn_is_not_observed` keeps passing unchanged. Rewrite the module's doc paragraph that says the job runs every criterion on one thread.
9. **A timeout never signals a sibling** (D2.3 e). In `stop_escapees`, called by `run_prepared_live` at a timeout: `let leader = if leader.anchor.is_some_and(super::spawn_observer::shared_session) { leader.without_session_orphans() } else { leader };` before `kill_escapees(leader)`. Members of the command's own group and processes whose parent chain reaches the job child through its leader or anchor are still found; only the session-orphan rule is dropped for a command that ran beside another. Under bubblewrap nothing is lost: the command's processes stay in its pid namespace, whose init is the launcher's child, and `--die-with-parent` empties it. Under Seatbelt and `inherit`, a process that left the command's group and whose parent exited is no longer killed at that command's timeout when the command ran beside another. Rewrite the "Limit:" paragraph of `escapees.rs` to say exactly that. Running such jobs one command at a time is rejected: it would forfeit the stage's concurrency on every macOS host and in every `inherit` stage to clean up a double-forked orphan of a timed-out command, which already escapes today when it starts its own session.

## Tests (names pinned: the stage's acceptance greps them)

slots_tests.rs (a `tempfile::TempDir` state root; the ceiling from an `Arc<AtomicUsize>` the test changes; each wait is a bounded poll on a condition, never a bare sleep the result depends on):
- `a_single_taker_takes_free_indices_up_to_the_ceiling`: ceiling 2: two `try_one` give `Some`, the third `None`.
- `a_lowered_ceiling_waits_for_holders_above_it`: ceiling 3, three holders; lower to 1; release holder of index 0: `try_one` is `None`; release the other two: `Some`.
- `a_raised_ceiling_applies_at_the_next_attempt`: ceiling 1, one holder, `try_one` `None`; raise to 2: `Some`.
- `an_all_taker_blocks_new_single_takers_and_waits_for_running_ones`: ceiling 2, thread A holds one; thread B calls `all()`; poll until `try_one` from a third handle gives `None` though a slot is free (B holds the gate); B has not returned; release A: B returns; after B drops, `try_one` is `Some`.
- `two_all_takers_never_hold_at_once`: two threads each take `all()` and record enter and leave under a shared mutex; the intervals do not overlap.
- `a_dropped_held_frees_its_slot` and `a_planted_symlink_is_refused` (a symlink named `slot-0` to a file outside the state root makes `try_one` an error and writes nothing through it).
- `outside_a_job_no_slot_is_taken`: `hold_for_command()` is `Ok(None)` on a thread with no pool.
- `the_wait_clock_counts_overlapping_waits_once`: a job pool whose `on_wait` records every `WaitState`; the test holds `all()` through a second `Pool` on the same root; two scoped threads call `hold_for_command()`; poll until the sink saw `waiting_since` set; release after holding for at least 600 ms; both threads return; the last state has `waiting_since == None` and `waited` at least 600 ms and below twice the held time.
- `scoped_threads_inherit_the_pool_and_the_observer`: in a thread spawned with `scoped`, `in_job()` is true and `current_observer()` is `Some`; in one spawned with `scope.spawn`, both are absent.
- `a_slot_held_by_another_process_counts_and_is_freed_when_it_dies`: real processes, because two handles of one process would also pass with a coordinator that lives in memory. The test re-executes itself (as `escapees_tests.rs::run_as_host_child` does) as a child that takes one slot on a state root given in its environment, writes `held` and sleeps; the child is owned through `crate::test_stand_in`. Ceiling 1: `try_one` in the parent is `None`; kill the child: `Some` within a bounded poll. A second child takes `all()` at ceiling 4: `try_one` is `None`; a ceiling lowered to 2 while it holds, then its death: two `Some`, the third `None`.

executor_slot_tests.rs:
- `a_slot_wait_is_outside_the_timeout_and_the_duration`: a job pool on the test thread, ceiling 1; the test holds `all()` from a second `Pool`; a thread runs `true` through `run_spec_with_timeout` with `CommandConfinement::Inherit` and a 1 s timeout; release after 1.5 s; the result succeeded, did not time out, and its `duration` is under 1 s.
- `a_command_inherits_no_slot_descriptor`: under a held slot of a job pool, an `inherit` command that lists its open descriptors (`ls /dev/fd`) prints the same list as the same command run with no pool.
- `a_timeout_never_signals_a_sibling_command`: model it on `escapees_tests.rs::run_as_host_child` (the test re-executes itself as a session leader and installs an anchor observer). Two `inherit` commands on two `scoped` threads: A is `sleep 30` with a 1 s timeout, started first; B starts after A, leaves a double-forked orphan that writes its pid to a file, and sleeps 5 s. After A times out, the orphan is alive; after B ends, the test kills it through a `StandIn`. Without item 9 the sweep of A kills the orphan.
- spawn_observer.rs tests module: `anchors_of_one_observer_that_overlap_are_marked_shared` (two `prepare_group` calls from two threads of one installed observer: both flags set; a third anchor started after both retired is not).

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 --check loom/src/verify/criteria/slots.rs loom/src/verify/criteria/slots_tests.rs loom/src/verify/criteria/executor.rs loom/src/verify/criteria/executor_slot_tests.rs loom/src/verify/criteria/spawn_observer.rs loom/src/verify/criteria/escapees.rs
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::slots
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::executor
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::spawn_observer
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::escapees
cargo test --manifest-path loom/Cargo.toml --test integration stand_in_signal_guard
wc -l loom/src/verify/criteria/slots.rs loom/src/verify/criteria/executor.rs loom/src/verify/criteria/spawn_observer.rs
```

The crate compiles once w2, w3, w4 and w5 have returned too; a compile error outside your files is theirs. A compile error in the frozen contract file names a signature you changed: match it, never edit that file.

## Traps

- `flock` has no FIFO order and a waiting `LOCK_EX` does not stop a new `LOCK_EX` from another descriptor; item 3's gate is what bounds an all-taker's wait. Do not add a second lock order.
- A blocking `flock` returns `EINTR` on a signal: retry.
- `Held` must be `Send` (a scoped thread may drop it) and `JobPoolGuard` must not be.
- The wait clock's `on_wait` writes a file: never call it for a command that took its slot on the fast path.
- Do not read the ceiling once per job, and do not cache `UserConfig`: the closure is called at every attempt.

## Report

Files written with line counts; each command above and its result; any signature you could not keep and why; whether escapees_tests.rs or tests_runner_group.rs needed an edit; anything left undone.

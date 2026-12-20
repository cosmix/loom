# w1-quota-core: agy quota reading, poller, history and time-left inputs

Tier: sonnet (`loom-software-engineer`). Read doc/plans/briefs/agy-support/common.md first; this
brief repeats nothing it says. You are a leaf worker: spawn no subagents, run no git, edit only the
files you own. Load `loom-rust` (through `/loom-skills`) before starting. Record mistakes,
decisions and surprises with `loom memory note` / `loom memory decision` at once; never edit
doc/loom/knowledge and never use Claude Code auto-memory.

## Goal

agy becomes a third quota provider with the id `agy`: the daemon poller reads `agy usage --json`
through `crate::agy::print::usage_json`, caches the reading as `quota/agy.json`, keeps it in the
quota history, and the time-left estimate and the statistics quota series include it.

## Files you own

- `loom/src/quota/agy.rs` (new), `loom/src/quota/agy_tests.rs` (new)
- `loom/src/quota/model.rs`, `loom/src/quota/model_tests.rs`, `loom/src/quota/mod.rs`
- `loom/src/quota/poller.rs`, `loom/src/quota/poller_tests.rs`
- `loom/src/quota/history.rs`, `loom/src/quota/history_store.rs`,
  `loom/src/quota/history_store_tests.rs`
- `loom/src/tokens/model.rs`, `loom/src/tokens/quota_points.rs`,
  `loom/src/tokens/quota_points_tests.rs`, `loom/src/tokens/pass_memo.rs` (one type only)
- `loom/src/global_stats/quota.rs`

Read-only (frozen contracts, written before you start; keep their `#[cfg(test)] mod ...;`
declaration lines): `loom/src/quota/agy_contract_tests.rs`,
`loom/src/tokens/quota_points/contract_tests.rs`, `loom/src/global_stats/quota/contract_tests.rs`.
Read-only interfaces from agy-boundary (pinned in common.md S1 "print"; consume them exactly and do
not redesign them):

- `crate::agy::agy_lane() -> AgyLane` (`AgyLane::Native` or `AgyLane::Unavailable(String)`); it
  starts no agy process.
- `crate::agy::print::usage_json(timeout: Duration, stop: &PrintStop) ->
  anyhow::Result<AgyRunEnd<String>>`.
- `PrintStop::from_flag(flag: Arc<AtomicBool>)` shares the poller's shutdown flag: setting the flag
  stops the run. One handle serves one run ("already served a run" otherwise), so build a fresh one
  for every call. Never call `stop()` or `stop_and_wait()` on it from the poller: that would set the
  daemon's shutdown flag.
- `AgyRunEnd<T>`: `Exited(anyhow::Result<T>)`, `TimedOut { after: Duration }`, `Stopped`.

On a stop the boundary's own owner thread kills and retires the process group (on Linux inside
`REAP_GRACE_SECS`, 2 s; on macOS 2 s more for the EOF grace), so the whole stop fits the daemon's 5 s
join. This stage never signals a process and never removes an agy directory. The run directory and
its lease go only when the boundary is proven released; a stop that cannot prove it leaves both for
the next sweep (`sweep_run_homes`, run by the next agy run or `loom agy status`). That is the one
documented exception to "nothing of agy remains after a stop", and agy-boundary's tests pin it
(`stop_during_run_retires_and_reports_stopped`, `sweep_keeps_an_unreleased_boundary`,
`sweep_reclaims_a_released_boundary`).

Sibling workers: w2-budget-and-tui owns the Model Budget section and the TUI quota line and adds
`agy: None` to the `QuotaSnapshot` literals in its files; w3-web-meters owns the web side, the web
fixtures and `loom/src/commands/status/web/model_tests.rs`. Until w3 has added the agy reading to
`fixture_status` and the fixtures, `commands::status::web::model_tests::fixture_matches_serde_output`
is theirs to fix, never yours.

## Order

Do step 1 first and in one go: the crate's test build compiles only once the new field, the new
enum variant and `quota::agy` exist, and the other workers' tests wait on it.

## 1. The public surface (first)

- `loom/src/quota/model.rs:9-13`: `QuotaSnapshot` gains
  `#[serde(default, skip_serializing_if = "Option::is_none")] pub agy: Option<ProviderQuota>,` after
  `codex`. Fix the doc comments that say "both providers" (`:8`) and the `plan` doc (`:22`: plan is
  `None` for Claude and agy).
- `loom/src/tokens/model.rs:174-186`: `QuotaProvider` gains `Agy` after `Codex` (wire "agy" through
  the existing kebab-case rename).
- `loom/src/quota/mod.rs`: `pub mod agy;` beside `pub mod codex;` (`:10`); `read_snapshot`
  (`:37-42`) reads `agy: cache::read_provider(work_root, "agy")`; its doc says each provider.
- `loom/src/quota/agy.rs` with these signatures and real bodies (step 2):

```rust
pub fn parse_usage(json: &str, now: i64) -> anyhow::Result<ProviderQuota>
pub fn settle_usage(end: AgyRunEnd<String>, now: i64) -> anyhow::Result<Option<ProviderQuota>>
pub fn poll_once(now: i64, shutdown: &Arc<AtomicBool>) -> anyhow::Result<Option<ProviderQuota>>
```

Then add `agy: None` to the one literal in your files (`quota/mod.rs` tests do not build one;
`read_snapshot` is the only site in `quota/`).

## 2. The parser (`quota/agy.rs`)

Shape of the input, from a real `agy usage --json`: one JSON object; `status` is `"SUCCESS"` on
success; `command.data.groups` is an array of groups, each with `buckets`, each bucket with `id`,
`window`, `remaining_fraction` and, when the bucket is not full, `reset_time`. Bucket ids:
`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`.

Rules (the contracts pin them):

- Parse with `serde_json::from_str::<serde_json::Value>`; invalid JSON is an error.
- A top-level `status` that is present and not `"SUCCESS"` is an error whose text names the status
  passed through `crate::context::untrusted::inline_safe` (pattern: `quota/codex.rs:261`).
- `command.data.groups` missing or not an array is an error ("agy usage output has no quota
  groups").
- Walk every group's buckets and match by `id` only: `gemini-5h` gives `WindowKind::FiveHour`,
  `gemini-weekly` gives `WindowKind::SevenDay`; every other id is ignored. Never classify by the
  `window` field: `3p-5h` also says `"5h"`.
- `used_percent = (1.0 - remaining_fraction) * 100.0` read with `as_f64()` (an integer `1`
  reads as `1.0`), passed through `model::clamp_percent` (pattern `quota/codex.rs:72-85`); a
  non-numeric fraction drops that window.
- `resets_at`: `reset_time` parsed with `chrono::DateTime::parse_from_rfc3339` to epoch seconds;
  absent or malformed gives `None` and never fails the poll.
- First match per kind wins; `windows` is ordered five-hour then seven-day; a missing bucket leaves
  its window out (both missing gives `Ok` with empty windows, as Codex does).
- `observed_at: now`, `plan: None`, `error: None`.

`poll_once(now, shutdown)` is `settle_usage(usage_json(AGY_DEADLINE,
&PrintStop::from_flag(Arc::clone(shutdown)))?, now)` with a private
`const AGY_DEADLINE: Duration = Duration::from_secs(30);` (the call takes about 3 s; the deadline
bounds a hung call and is enforced by the boundary's owner thread whether or not this thread waits).
`settle_usage` is pure so a unit test drives every end:

- `Exited(Ok(text))` gives `Ok(Some(parse_usage(&text, now)?))`.
- `Exited(Err(e))` gives `Err(e)` (a provider failure).
- `TimedOut { .. }` gives `Err` with the text "agy usage did not finish within 30 s" (the seconds
  come from `AGY_DEADLINE.as_secs()`); a genuine failure the poller records.
- `Stopped` gives `Ok(None)`: a shutdown, never a provider failure.

Keep functions under 50 lines.

Unit tests in `quota/agy_tests.rs` (`#[cfg(test)] #[path = "agy_tests.rs"] mod tests;`):
`settle_usage_parses_an_exited_reading`, `settle_usage_passes_an_exit_error_through`,
`settle_usage_names_the_deadline_on_a_timeout` (Err holding "30 s"), `settle_usage_treats_a_stop_as_no_reading`
(`Ok(None)`, never `Err`); a 3p bucket
alone yields no window; a fraction above 1 or below 0 clamps; a non-numeric fraction drops the window
and keeps the other; groups missing; empty groups gives empty windows; status absent is accepted.

## 3. The poller (`quota/poller.rs`)

- Add `use super::agy;` beside `use super::codex;` (`:17`). The stage's wiring check looks for the
  text `agy::poll_once` (no parenthesis: the poller passes it as a function pointer) in poller.rs.
- `run_quota_poller` (`:73`) takes `shutdown: &Arc<AtomicBool>` instead of `&AtomicBool`
  (`spawn_quota_poller` already passes `&shutdown`, an `Arc`; `poll_codex` keeps its `&AtomicBool`
  through deref). A third `agy_state = ProviderState::new()`; after the Codex poll,
  `if now >= agy_state.next_due && !shutdown.load(Ordering::SeqCst) { poll_agy(work_root, &mut
  agy_state, shutdown); }` with the same comment reason as `:89`.
- Extract the failure branch of `poll_codex` (`:266-270`) into
  `fn record_poll_failure(provider: &str, work_root: &Path, state: &mut ProviderState, message: String)`
  (record_failure on the cache, then record_error with `next_interval(state.interval, true)`) and
  call it from `poll_codex`; Codex behaviour stays identical.
- Seam types, so a test can drive the shutdown path without a real agy:

```rust
type LaneFn = fn() -> AgyLane;
type ReadFn = fn(i64, &Arc<AtomicBool>) -> anyhow::Result<Option<ProviderQuota>>;
```

- `fn poll_agy(work_root: &Path, state: &mut ProviderState, shutdown: &Arc<AtomicBool>)` calls
  `poll_agy_with(work_root, state, shutdown, crate::agy::agy_lane, agy::poll_once)`.
- `pub(super) fn poll_agy_with(work_root: &Path, state: &mut ProviderState, shutdown:
  &Arc<AtomicBool>, lane: LaneFn, read: ReadFn)`, in this order:
  1. `lane()` is `Unavailable`: `apply_agy_poll(work_root, state, None)` and return.
  2. Recheck: `shutdown` already set after the lane qualified: return with nothing read, recorded or
     rescheduled (the loop is ending).
  3. `read(epoch_now(), shutdown)`. `Ok(None)` (a stop): return; publish nothing, record no
     failure, leave the cache, the history and `state` untouched. `Ok(Some(q))`:
     `apply_agy_poll(.., Some(Ok(q)))` (a complete reading is valid even if the flag flipped as it
     finished). `Err(e)`: if `shutdown` is set, return silently (a stop that raced the process
     exit must not look like a provider failure); otherwise `apply_agy_poll(.., Some(Err(e)))`.
- `pub(super) fn apply_agy_poll(work_root: &Path, state: &mut ProviderState, outcome:
  Option<anyhow::Result<ProviderQuota>>)` keeps this signature (pub(super), because the frozen
  contract agy-poll-writes-cache-and-history in quota/agy_contract_tests.rs calls it directly, with
  ProviderState::new() and a work root in a temporary directory): `None` clears the cached agy
  reading (`cache::clear_provider(work_root, "agy")`, error ignored) and reschedules quietly
  (`state.next_due = Instant::now() + state.interval`, the no-credentials pattern of `poll_claude`
  at `:138-150`); `Some(Ok(q))` is `finish_poll("agy", ...)`, which writes `quota/agy.json` and one
  row of `quota/history/agy.jsonl` (the contract checks both files); `Some(Err(e))` is
  `record_poll_failure("agy", work_root, state, e.to_string())`.
- The planning server runs the same poller thread (`loom/src/plan_server/summaries/mod.rs` calls
  `spawn_quota_poller` and detaches it, `:91-103`), so `loom plan` polls agy as well; no change is
  needed there. Its stop sets the same flag, and the detached thread's boundary owner ends the run
  and retires the boundary on its own, so the server's stop never waits on agy. The module doc says
  both hosts of the poller.
- Update the module doc (`:1-14`, "polls both providers") and the `spawn_quota_poller` doc
  (`:38-46`): an agy read ends within the daemon's 5 s join after the flag is set (the boundary kills
  and retires the run itself), and an unverified teardown leaves its run directory and lease for the
  sweep. The daemon joins its threads one after another against one 5 s deadline, so the agy stop
  shares that budget with the threads joined before the poller.
- Tests in `poller_tests.rs` (pattern: the `finish_poll` tests at `:50` and `:66`). The seam fakes are
  plain `fn` items that use their `shutdown` argument, never captured state:
  - `apply_agy_poll_none_clears_the_cache`: `None` removes an existing `agy.json` and leaves
    `last_error` unset.
  - `apply_agy_poll_some_ok_writes_cache_and_history`: `Some(Ok)` writes `agy.json` and a history
    row.
  - `apply_agy_poll_some_err_keeps_the_windows`: `Some(Err)` after a success keeps the windows,
    sets the error and doubles the interval.
  - `shutdown_during_a_blocked_agy_read_joins_within_the_budget`: write `agy.json` (observed a few
    seconds before now) and one history row; record the file's bytes and the history point count;
    run `poll_agy_with` on a thread with a Native lane fake and a read fake that loops (10 ms
    sleeps) until its `shutdown` argument is set, then returns `Ok(None)`; after 100 ms assert the
    thread has not finished; set the flag; `recv_timeout(Duration::from_secs(5))` on the thread's
    result must succeed (the daemon's join budget); assert `agy.json` bytes are unchanged, the
    history count is unchanged, `state.last_error` is `None` and `state.interval` is `POLL_INTERVAL`.
  - `an_error_that_races_a_stop_is_not_a_failure`: the read fake stores `true` into `shutdown` and
    returns `Err("agy exited")`; the cache holds no error text and `last_error` is `None`.
  - `an_error_without_a_stop_is_a_failure`: the same fake without the store; `last_error` is set,
    the interval doubled and the cache carries the error text.
  - `a_stop_before_the_read_never_calls_it`: the flag is set before the call; the read fake panics
    if called.
  - `an_unavailable_lane_clears_the_cache_without_reading`: the lane fake is `Unavailable`, the
    read fake panics if called, an existing `agy.json` is removed.

The release of the boundary and the state of the run directory and lease after a real stop are
agy-boundary's to prove (`stop_during_run_retires_and_reports_stopped`,
`shared_flag_stops_a_run`, `stop_with_an_unverified_boundary_keeps_the_run_directory_and_lease`,
`sweep_keeps_an_unreleased_boundary`); the plan's operator step 23 checks the same on the real
daemon. This stage's tests prove only that the poller passes the flag, publishes nothing and fails
nothing on a stop.

## 4. The history store (`quota/history_store.rs`)

`PROVIDERS` (`:15`) becomes `["claude", "codex", "agy"]` and every fixed-size array and index grows
with it. The compiler does not catch this: `load_history_files` (`:116-121`) builds a `[HistoryFile;
2]` from `PROVIDERS[0]` and `PROVIDERS[1]`, `bound_history` (`:139-163`) keeps `starts` as
`[usize; 2]`, `oldest_file_index` (`:165-174`) compares two files, and `files[index]` in
`record_observation_at` (`:59`) panics at run time for index 2. Replace each fixed array with a
`Vec` built from `PROVIDERS.iter()`; `oldest_file_index` returns the first index whose next row has
the strictly smallest `observed_at` (ties go to the lowest index, as today). After the change
`rg -F '; 2]' loom/src/quota/history_store.rs` finds nothing. `history.rs` reads `PROVIDERS` through
`provider_name`/`provider_index` (`:267-278`) and needs no logic change; fix any "both" wording.
This is what makes `crate::quota::read_history(work_root, "agy", ..)` serve the agy history,
which agy-accounting's `attach_quota_history` (commands/usage) calls; the frozen contract
`agy-history-is-kept` pins it.

Tests in `history_store_tests.rs`: one beside `retention_evicts_the_oldest_row_across_both_providers`
(`:167`) that evicts the oldest row across three providers when agy holds it, and one that a
claude, a codex and an agy observation written in turn are each read back.

## 5. Time left and statistics

- `tokens/quota_points.rs:22-25`: add `(QuotaProvider::Agy, "agy", snapshot.agy)` after Codex;
  the doc at `:18` names all three.
- `quota_inputs` (`:43-51`) returns `[PathBuf; 6]`: the three snapshots (claude, codex, agy), then
  the three histories in the same order. Its only caller is the pass memo
  (`tokens/pass_memo.rs:205`); the memo stores the stamps as `[Option<FileStamp>; 4]`
  (`pass_memo.rs:97`): make it `; 6]` and change nothing else in that file.
- `quota_points_tests.rs`: `quota_inputs_are_the_files_the_quota_writers_create` (`:145`) loops over
  `["claude", "codex"]`; add `"agy"`.
- `global_stats/quota.rs:12`: `PROVIDERS: [&str; 3] = ["claude", "codex", "agy"]`. The wire doc in
  `global_stats/wire.rs:23` belongs to a later stage: leave it.

## Traps

- doc/loom/knowledge/mistakes/plan-authoring.md, "A plan changed behaviour that unlisted frozen
  tests pin": every struct literal of `QuotaSnapshot` must gain the field; yours is
  `read_snapshot`.
- doc/loom/knowledge/mistakes/verification-v2-delivery.md, "A Single Fact Mirrored in Three
  Places": the provider list lives in `history_store.rs`, `quota_points.rs` and
  `global_stats/quota.rs`; change all three.
- doc/loom/knowledge/mistakes/verification-v2-delivery.md, "Test Modules Wired by `#[path]` Read
  as Unwired": declare `agy_tests.rs` with `#[path]` as the sibling modules do.
- Untrusted text: every string from agy output that reaches a cache file or an error goes through
  `inline_safe` (doc/loom/knowledge/architecture/usage-evidence.md, "Rules that must not regress").
- No network, no real agy in tests: `poll_once` is never called from a test.

## Checks

```bash
rustfmt --edition 2021 <each .rs file you changed>
cargo test --manifest-path loom/Cargo.toml --lib quota::
cargo test --manifest-path loom/Cargo.toml --lib tokens::quota_points
cargo test --manifest-path loom/Cargo.toml --lib tokens::model
cargo test --manifest-path loom/Cargo.toml --lib global_stats
```

Never run the full suite. Report: files changed, each check with its result, anything unresolved.

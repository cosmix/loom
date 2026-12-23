Read `doc/plans/briefs/native-units-and-admission/common.md`, `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` and `doc/plans/briefs/native-units-and-admission/admission/skeleton-surface.md` first.

# admission / a1-admission-limit

Lane: codex terra, effort high; common.md rule 13 binds you. About 25 minutes. Wave 1: starts with p1-pressure; depends on no other worker of this stage.

Every statement about the repository below was read at commit 3d7d3271f, before `PLAN-agy-support` and plans 1 to 3 merged and before the skeleton stages. Read each file of the code map again at the stage base before editing, and anchor every edit by symbol name or by a sentinel phrase found with `rg -F`, never by a line number. If the tree at the stage base contradicts this brief or `common.md`, stop and report; change nothing on your own.

## Goal

Item AD1 of `common.md`: the working limit of each provider as pure transitions over `ProviderAdmission`, and one function that applies a tick's facts to an `AdmissionState`. By default no provider has a bound: a working limit stands only after a lagging signal, and it is dropped once it has risen back to the count it was cut from. Stage `dispatch` calls `apply_tick` on every daemon tick, before it places any entry; it is built beside this stage and calls only the signatures of `skeleton-surface.md`.

## Files you own

- `loom/src/units/admission.rs` (types and file access by the skeleton; you write the bodies of the stubs listed below and nothing else)
- `loom/src/units/admission_limit_tests.rs` (new)

A contract file `loom/src/units/admission/contract_tests.rs` may exist, declared in `admission.rs` by `#[cfg(test)] mod contract_tests;`: keep that line and never edit that file.

## Read first

- `loom/src/units/admission.rs` at the stage base: `ProviderAdmission { ceiling: Option<usize>, limit: Option<usize>, cut_from: Option<usize>, last_throttle_at: Option<DateTime<Utc>>, grown_at: Option<DateTime<Utc>> }`, `ProviderAdmission::bound()` (the lower of `ceiling` and `limit`, None when neither stands), `AdmissionState { claude, codex, agy }` with `of` and `of_mut`, `load` and `save` (real, from the skeleton; do not change them), `BACKOFF_HOLD_SECS` (60), `Ceilings` with `of`, `ProviderTick { count, ended_starts, waiting_for_room }`, `TickFacts { now, ceilings, throttles, claude, codex, agy }` with `of` and `of_mut` (real), and the stubs `AdmissionState::with_ceilings`, `apply_ceiling`, `apply_ceilings`, `on_throttle`, `on_clean_end`, `on_quiet_time`, `apply_tick`. `skeleton-surface.md` gives their signatures and doc comments.
- `loom/src/units/throttle.rs`: `ThrottleSignal { provider: Implementer, at: DateTime<Utc>, source: ThrottleSource }` and `ThrottleSource` (real in the skeleton).
- `loom/src/models/stage/implementers.rs`: `Implementer::{Claude, Codex, Agy}` (`Copy`, `Eq`).

## The rules (AD1), as the functions apply them

Every function returns a new value and keeps these invariants on it: `ceiling` is None or at least 1; `limit` and `cut_from` are both None or both Some; when Some, `1 <= limit <= cut_from` (a rise that reaches `cut_from`, or the ceiling when one stands, drops both, see 5 and 6); and `limit <= ceiling` when a ceiling stands. Write one private helper `norm(ceiling: Option<usize>) -> Option<usize>` (`ceiling.filter(|c| *c > 0)`).

1. `AdmissionState::with_ceilings(ceilings)`: each provider `ProviderAdmission { ceiling: norm(ceilings.of(p)), limit: None, cut_from: None, last_throttle_at: None, grown_at: None }`.
2. `apply_ceiling(state, ceiling)`: `ceiling` becomes `norm(ceiling)`; a standing `limit` above it is lowered to it; `cut_from` and `last_throttle_at` are kept. A provider with no limit keeps none: the ceiling bounds it through `bound()` at once.
3. `apply_ceilings(state, ceilings)`: `apply_ceiling` for each provider with `ceilings.of(p)`.
4. `on_throttle(state, count, at)`, in this order:
   - **Dropped:** when `last_throttle_at` is `Some(t)` and `at <= t`, return the state unchanged. A daemon restart that reads a worker's rows again applies nothing twice.
   - **Hold:** when a limit stands and `last_throttle_at` is `Some(t)` with `(at - t).num_seconds() < BACKOFF_HOLD_SECS`, only `last_throttle_at` becomes `Some(at)`.
   - **Cut a standing limit:** `limit = (limit / 2).max(1)`; `cut_from` is kept.
   - **First cut:** `cut_from = count.max(1)`, `limit = (count / 2).max(1)`.
   - After a cut, `last_throttle_at = Some(at)`, `grown_at = None`, and `limit` is lowered to the ceiling when one stands. A cut that leaves `limit == cut_from` (count 1) is stored as it is: the provider holds at 1 until one clean end drops it.
5. `on_clean_end(state, started_at, waiting_for_room)`: with no standing limit, unchanged. The attempt is clean when `started_at` is `Some(s)` and `last_throttle_at` is None or strictly earlier than `s` (a signal at the start instant is "since the entry started"). When clean and `waiting_for_room`: `next = limit + 1`; when `next >= cut_from`, or a ceiling stands and `next >= ceiling`, `limit` and `cut_from` both become None (the provider is without a working limit; a ceiling still bounds it through `bound()`); otherwise `limit = next`. Otherwise unchanged. When the limit is dropped, `grown_at` becomes None too. No quota reading enters this function, because a quota window can stay past the threshold for days.
6. `on_quiet_time(state, now)` (the recovery by time, ruled on 2026-12-20: a throttle is a condition of minutes, so a limit must not wait on unit ends alone). With no standing limit, unchanged. `from` is the later of `last_throttle_at` and `grown_at` (with a limit standing, `last_throttle_at` is Some); `periods = (now - from).num_seconds() / BACKOFF_HOLD_SECS`, taken as 0 when negative and capped at 64. For each period: `limit = limit.saturating_mul(2)`; when it reaches `cut_from`, or the ceiling when one stands, `limit`, `cut_from` and `grown_at` all become None and the loop ends. When a limit still stands after `periods >= 1`: `grown_at = Some(from + periods * BACKOFF_HOLD_SECS seconds)` (the end of the last whole period, never `now`). A signal inside the hold moves `last_throttle_at`, so the quiet time is measured from the last signal of the episode.
7. `apply_tick(state, facts)`: for each of `Implementer::Claude`, `Codex`, `Agy`, in one private function `tick_provider(state: &ProviderAdmission, provider: Implementer, facts: &TickFacts) -> ProviderAdmission`:
   - `apply_ceiling(state, facts.ceilings.of(provider))`;
   - the signals of `facts.throttles` whose `provider` is this provider, sorted by `at`, each through `on_throttle` with `facts.of(provider).count` (the first cuts, the rest of one episode fall in the hold);
   - then each `started_at` of `facts.of(provider).ended_starts` through `on_clean_end` with that provider's `waiting_for_room`, judged against the `last_throttle_at` just set. Several clean ends in one tick raise the limit once each;
   - then `on_quiet_time` with `facts.now`.
   A signal of one provider never reaches another provider's state.

The four choices AD1 now states are settled: the hold applies only while a limit stands; a second cut keeps the first `cut_from`; a first cut at a count of 0 stores 1; one tick's signals fold in time order. A lost attempt is no clean end (the caller leaves it out of `ended_starts`).

No function reads a file or the clock: every time comes in as an argument or inside `facts`. No function cancels or counts anything: workers above a cut limit or a lowered ceiling keep running, and placement (worker pl1) finds no room. Keep each function under 50 lines and `admission.rs` under 400 lines.

## Tests to write (`admission_limit_tests.rs`, module `units::admission::limit_tests`)

Declare at the end of `admission.rs`:

```rust
#[cfg(test)]
#[path = "admission_limit_tests.rs"]
mod limit_tests;
```

The fake clock is a helper `fn t(secs: i64) -> DateTime<Utc>` (`Utc.timestamp_opt(1_800_000_000 + secs, 0).unwrap()`); no test reads `Utc::now()`. A helper `signal(provider, secs)` builds a `ThrottleSignal` with `ThrottleSource::CodexError` (the source does not matter to admission). `NONE = Ceilings::default()`. A helper `facts(count)` gives `TickFacts` with every provider's `count` set and nothing else. A helper `cut(limit, cut_from, at)` builds a `ProviderAdmission` with no ceiling. `const ALL: [Implementer; 3]`.

- `no_limit_stands_before_a_lagging_signal`: `with_ceilings(&NONE)` gives `bound() == None` for all three; ten ticks with count 12, clean ends and waiters keep it None. Rejects a default count cap.
- `a_signal_sets_half_the_count`: from no limit, one signal with count 12: limit 6, `cut_from` 12; count 5: 2 and 5; count 1: 1 and 1; count 0: 1 and 1.
- `a_standing_limit_halves_from_itself`: `cut(6, 12, t(0))` and a signal at `t(61)` with count 9: limit 3, `cut_from` 12.
- `a_restart_applies_no_signal_twice`: one tick with a Claude signal at `t(10)` and count 8 gives limit 4; `apply_tick` again on the result with the same facts gives a state equal to the first result; a signal at `t(5)` is dropped too. Rejects a fold that ignores `last_throttle_at`.
- `signals_inside_the_hold_cut_nothing`: after a cut at `t(0)` (limit 4), signals at `t(30)` and `t(59)`: limit 4 and `last_throttle_at == Some(t(59))`; then a signal at `t(119)`: limit 2. Rejects measuring the hold from the cut and a hold of `<=`.
- `many_signals_in_one_tick_cut_once`: count 12, three Claude signals at `t(3)`, `t(1)`, `t(2)` in one tick: limit 6 and `last_throttle_at == Some(t(3))`. Rejects a cut per signal and an unsorted fold.
- `a_throttle_lowers_only_its_provider_within_one_tick` (the plan's acceptance names this test): for each provider `p` of `ALL`, from `with_ceilings(&NONE)`, one tick with count 8 everywhere and one signal of `p`: `p` has limit 4 and its signal time; the other two equal to the state before the tick, field for field.
- `a_clean_end_with_a_waiter_raises_the_limit_by_one`: `cut(3, 12, t(0))`, an end started at `t(5)`, waiting: 4.
- `a_clean_end_without_a_waiter_holds_the_limit`: same, `waiting_for_room: false`: 3.
- `an_end_that_started_before_the_last_signal_is_not_clean`: started at `t(-5)` and at `t(0)`: both 3. Rejects `<=` in the clean test.
- `an_end_with_no_start_time_is_not_clean`: `started_at: None`: 3.
- `a_signal_in_the_same_tick_makes_earlier_starts_unclean`: no limit, one tick with count 8, a Claude signal at `t(10)` and a Claude end started at `t(5)`, waiting: limit 4.
- `the_limit_is_dropped_when_it_reaches_cut_from`: `cut(2, 4, t(0))`, clean ends with a waiter one at a time: 3, then `limit == None` and `cut_from == None`, `bound() == None`. Rejects a limit kept at `cut_from` and growth past it.
- `the_limit_never_passes_the_ceiling` (the plan's acceptance names this test): for each provider, ceiling 3, `cut(1, 12, t(0))`, twenty ticks on the fake clock each with three clean ends started after `t(0)`, waiting: after every tick `limit <= 3` and `bound() <= Some(3)`; after the last one `limit` and `cut_from` are None. Rejects an unclamped rise and a limit held at the ceiling for the rest of the run.
- `without_a_ceiling_the_limit_recovers_to_no_bound`: the same ticks with no ceiling: `bound()` rises and is None from the tick a rise would reach 12. Rejects a limit that stays forever.
- `a_lowered_ceiling_applies_at_once`: no limit, ceilings from None to `Some(2)` in one tick: `bound() == Some(2)` for that provider; `cut(4, 12, ..)` with ceiling `Some(3)`: limit 3.
- `a_ceiling_of_zero_is_no_ceiling`: `Some(0)`: `ceiling == None` and `bound() == None`.
- `a_tick_with_no_facts_changes_nothing`: a mixed state (Claude `cut(2, 6, t(0))`, Codex none, agy ceiling 5) and facts with `now` at `t(59)`, the same ceilings and no signal or end: equal to the input.
- `a_quiet_hold_period_doubles_the_limit`: `cut(1, 12, t(0))`; `on_quiet_time` at `t(59)`: 1; at `t(60)`: 2 with `grown_at == Some(t(60))`; the result again at `t(119)`: 2; at `t(125)`: 4 with `grown_at == Some(t(120))`. Rejects doubling per tick and a period measured from the tick time.
- `twelve_cut_to_one_recovers_in_four_hold_periods_with_no_end` (the plan's acceptance names this test): signals at `t(0)`, `t(60)`, `t(120)` with count 12 give limit 1 and `cut_from` 12; ticks every 5 s with no signal, no end and no waiter: the limit is 2, 4, 8 after one, two and three hold periods and `bound()` is None from `t(360)`. Rejects growth that waits for a unit to end.
- `a_signal_restarts_the_quiet_period`: `cut(2, 12, t(0))`, a signal at `t(50)` (inside the hold) and a tick at `t(100)`: limit 2; a tick at `t(110)`: 4.
- `doubling_respects_the_ceiling_and_one_jump_covers_a_long_gap`: ceiling 3, `cut(1, 12, t(0))`, one tick at `t(600)`: `bound() == Some(3)` and no limit stands (the doubling passed `cut_from`); without a ceiling the same tick gives `bound() == None`.
- `apply_ceilings_touches_every_provider`: `apply_ceilings(&with_ceilings(&NONE), &Ceilings { claude: Some(1), codex: Some(2), agy: Some(3) })`: each provider's ceiling as given.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::admission
rustfmt --edition 2021 --check loom/src/units/admission.rs loom/src/units/admission_limit_tests.rs
wc -l loom/src/units/admission.rs
```

Run them in the foreground. `units::admission` also selects the skeleton's own tests of `load` and `save` and any contract tests; all must pass.

## Traps

- No default cap: a provider with no signal and no ceiling has `bound() == None`. Never compare a count with a number the user did not set or a signal did not cause.
- `last_throttle_at` is the newest applied signal's time. The tick time is never stored: `grown_at` is the end of a whole hold period.
- Never subtract counts (`count - limit` underflows `usize`).
- Do not add fields to the shared types or change `load`/`save`; a missing field is a report to the main agent.
- `TickFacts::of`, `Ceilings::of` and `AdmissionState::of` are the skeleton's; use them, and write no second match on the provider.

## Report

Files changed with line counts; the commands above and their results; lines added and deleted outside tests; any assumption you made about the skeleton's code.

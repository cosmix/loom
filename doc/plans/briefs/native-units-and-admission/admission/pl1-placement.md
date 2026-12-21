Read `doc/plans/briefs/native-units-and-admission/common.md`, `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` and `doc/plans/briefs/native-units-and-admission/admission/skeleton-surface.md` first.

# admission / pl1-placement

Lane: codex terra, effort high; common.md rule 13 binds you. About 25 minutes. Wave 2: starts when p1-pressure returns (its `provider_view` tests read `quota::pressure`), beside b1-budget-routing.

Every statement about the repository below was read at commit 3d7d3271f, before `PLAN-agy-support` and plans 1 to 3 merged and before the skeleton stages. Read each file of the code map again at the stage base before editing, and anchor every edit by symbol name or by a sentinel phrase found with `rg -F`, never by a line number. If the tree at the stage base contradicts this brief or `common.md`, stop and report; change nothing on your own.

## Goal

Item AD4 of `common.md` (D4.6, D4.7): `units::place::place` decides, for one waiting entry whose `after` are all passed, the lane it is admitted on and why it left its own provider, or that it waits and which bound holds it. By default no provider has a bound, and with no bound and no signal every ready entry is admitted on its own provider. Stage `dispatch` builds the input and the view and calls it; it is built beside this stage and calls only the signatures of `skeleton-surface.md`.

## Files you own

- `loom/src/units/place.rs` (types by the skeleton; you write the bodies of the stubs)
- `loom/src/units/place_tests.rs` (new)

A contract file `loom/src/units/place/contract_tests.rs` may exist, declared in `place.rs` by `#[cfg(test)] mod contract_tests;`: keep that line and never edit that file.

## Read first

- `loom/src/units/place.rs` at the stage base: `PlaceInput<'a>`, `ProviderView { lane_available, count, ceiling, limit, under_pressure, used_percent }`, `PlaceView` with `of`/`of_mut` (real), `Placement::{Admit { lane, shift }, Wait(Option<WaitReason>)}`, and the stubs `PlaceInput::from_entry`, `ProviderView::blocked_by`, `ProviderView::has_room`, `reading_of`, `provider_view`, `place`.
- `loom/src/units/waits.rs` (real in the skeleton): `WaitReason { WorkingLimit, Ceiling }`, `ShiftReason { LeadingSignal, NoRoom, LaneUnavailable }`.
- `loom/src/units/lane.rs` (real in the skeleton; `shared-types.md` has the table): `Lane` is plan 3's enum `crate::models::stage::units::Lane` (ten variants, with `provider()` and `is_floor()`; `units::lane` declares no lane type), `rung_up(lane) -> Option<Lane>` (`None` at the top), `entry_lane(from, to, mechanical) -> Lane` (the rung of the same place class on `to`; on Codex a Floor unit enters at `Lane::CodexLuna` only when `mechanical`, else `Lane::CodexTerra`; a Top unit enters at `Lane::CodexSol`, never `Lane::CodexAstra`).
- `loom/src/units/queue.rs`: `QueueEntry` (`kind`, `lane`, `mechanical`, `attempts: Vec<AttemptRecord>`), `UnitKind::{Implement, Review, Fix, Lead}`, `AttemptEnd::{Passed, OwnFailure, Throttled, Lost}`.
- `loom/src/quota/pressure.rs` (worker p1): `under_pressure(Option<&ProviderQuota>, now: i64, threshold_percent: f64) -> bool` (the leading signal) and `used_percent(..) -> Option<f64>`, both false/None for a stale, failed or missing reading.
- `loom/src/units/admission.rs`: `ProviderAdmission { ceiling, limit, cut_from, last_throttle_at }`.
- `loom/src/quota/model.rs`: `QuotaSnapshot { claude, codex, agy: Option<ProviderQuota> }`.
- `loom/src/models/stage/implementers.rs`: `Implementers` (`Implementers::new(vec![..])`, `includes_claude`, `includes_codex`, `includes_agy`; list order carries no meaning).

## The rule

AD3 and AD4 of `common.md`, as the operator set them: every ready unit starts; a leading signal shifts a new eligible unit to a provider with headroom; what cannot shift stays put; only a bound (a working limit after a lagging signal, or a ceiling the user set) makes a unit wait. Unknown headroom (no fresh reading) counts as room.

## The change

1. `PlaceInput::from_entry(entry, licensed)`: `kind` cloned, `lane`, `mechanical` from the entry; `first_attempt = entry.attempts.is_empty()`; `licensed`.
2. `ProviderView::blocked_by`: `Some(WaitReason::Ceiling)` when `ceiling` is `Some(c)` and `count >= c`; else `Some(WaitReason::WorkingLimit)` when `limit` is `Some(l)` and `count >= l`; else None. `has_room`: `blocked_by().is_none()`. No bound is room; a count above a bound has no room, and nothing is cancelled.
3. `reading_of(snapshot, provider)`: `snapshot.claude.as_ref()`, `.codex` or `.agy` by provider.
4. `provider_view(reading, now, shift_percent, lane_available, count, state)`: `ceiling: state.ceiling`, `limit: state.limit`, `under_pressure: quota::pressure::under_pressure(reading, now, shift_percent)`, `used_percent: quota::pressure::used_percent(reading, now)`.
5. `place(entry, view)`, in this order. `own = entry.lane.provider()`; `mine = view.of(own)`.
   1. A kind other than `Implement` is Claude only: when `own` is not Claude it gets `Wait(None)` (a malformed entry never runs elsewhere). Such an entry skips step 3.
   2. When `mine` has `lane_available`, room and no `under_pressure`: `Admit { lane: entry.lane, shift: None }`.
   3. Only for an `Implement` entry with `first_attempt == true` (ruled on 2026-12-20: an entry that has had an attempt carries partial work and failing output, climbs its own provider's ladder, and never moves for headroom or for room; debugging never goes to Codex): the candidates are the providers `p != own` that `entry.licensed` includes, whose view has `lane_available`, room and no `under_pressure`. Choose by a private `fn better(a: (Implementer, &ProviderView), b: ..) -> Ordering`: `used_percent` ascending, where `None` sorts after every `Some` and two `Some` compare by `f64::total_cmp`; then `count` ascending; then the fixed rank Claude 0, Codex 1, agy 2. Iterate in the fixed order Claude, Codex, agy (never the order of `implementers`) and take the minimum. The answer is `Admit { lane: entry_lane(entry.lane, p, entry.mechanical), shift: Some(reason) }`, where `reason` is `LaneUnavailable` when `mine.lane_available` is false, else `NoRoom` when `mine` has no room, else `LeadingSignal`.
   4. When `mine` has `lane_available` and room, leading signal or none: `Admit { lane: entry.lane, shift: None }`. A leading signal alone never holds an entry back.
   5. When `mine.lane_available` is false (no licensed provider took the entry in step 3), Claude, whether the stage licenses Claude or not, first attempt or not (the one move left to a later attempt): `claude = view.of(Implementer::Claude)`; when `claude.has_room()`, `Admit { lane: entry_lane(entry.lane, Implementer::Claude, entry.mechanical), shift: Some(ShiftReason::LaneUnavailable) }`; otherwise `Wait(claude.blocked_by())`. At 62beb743c a stage that lists an unavailable native lane runs on Claude; a unit never stalls on a provider program that is not installed or not signed in. Claude's lane is always available, so this step never applies to a Claude entry.
   6. Otherwise `Wait(mine.blocked_by())`: the own lane is available and the own provider is at a bound, so the reason is always `Some`. The only `Wait(None)` is the malformed entry of step 1.

   Step 4 requires `lane_available` (AD4 step 3). The entry's own lane is never changed on its own provider: a plan's own `Lane::CodexAstra` or `Lane::CodexLuna` stays as written. Only a shift goes through `entry_lane`, and `entry_lane` never gives `Lane::CodexAstra`.
6. Keep `place` under 50 lines by the private helpers `fn takes(view: &ProviderView, pressed_ok: bool) -> bool`, `fn best_other(entry, view) -> Option<Implementer>`, `fn shift_reason(mine: &ProviderView) -> ShiftReason` and `fn fallback_to_claude(entry, view) -> Placement` (step 5). No function reads a file, the environment or the clock.

## Tests to write (`place_tests.rs`, module `units::place::tests`)

Declare at the end of `place.rs`:

```rust
#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
```

Helpers:

- `fn pv(count, limit: Option<usize>, pressed: bool, used: Option<f64>) -> ProviderView` with `lane_available: true` and `ceiling: None`; set `ceiling` by hand where a test needs it.
- `fn view(claude, codex, agy) -> PlaceView`; `fn input<'a>(kind, lane: Lane, mechanical, licensed: &'a Implementers) -> PlaceInput<'a>`.
- `fn stays(lane) -> Placement` (`Admit { lane, shift: None }`) and `fn shifted(lane, reason) -> Placement` (`Admit { lane, shift: Some(reason) }`).
- `FREE = pv(0, None, false, Some(10.0))` (no bound), `ROOM = pv(0, Some(6), false, Some(10.0))`, `FULL = pv(6, Some(6), false, Some(10.0))` (a cut limit at 6).
- `ALL3 = Implementers::new(vec![Claude, Codex, Agy])`. Tests name lanes by variant; no test parses a spelling.

No bound and no signal (the default):

- `twelve_entries_of_one_provider_are_admitted_in_one_pass`: a Claude-only stage, Claude `FREE`; place twelve `Lane::Sonnet` entries one after another, adding one to `view.claude.count` after each `Admit` as the tick does: all twelve are `stays(Lane::Sonnet)` and the count ends at 12. The plan's acceptance names this test. Rejects any default cap.
- `no_bound_keeps_every_entry_on_its_own_provider`: `ALL3`, all `FREE`, Codex at 0%, Claude at 60%: a `Lane::Haiku` entry: `stays(Lane::Haiku)`.

A leading signal shifts and never stalls:

- `a_leading_signal_shifts_to_a_provider_with_headroom`: `ALL3`, Claude `pv(3, None, true, Some(80.0))`, Codex `FREE` at 5%: a `Lane::Haiku` entry: `shifted(Lane::CodexTerra, LeadingSignal)`; a `Lane::Sonnet` entry: `shifted(Lane::CodexSol, LeadingSignal)`.
- `a_pressed_provider_alone_still_admits`: a Codex-only stage, Codex `pv(40, None, true, Some(90.0))`: a `Lane::CodexTerra` entry: `stays(Lane::CodexTerra)`. Rejects holding work back on a leading signal alone.
- `a_pressed_provider_admits_when_every_other_is_pressed`: `ALL3`, all three pressed and unbounded: a `Lane::Sonnet` entry: `stays(Lane::Sonnet)`.
- `a_pressed_other_provider_is_not_entered`: Claude `FULL`, Codex room pressed at 80%, agy room at 50%: `shifted(Lane::AgyNeon, NoRoom)` for a `Lane::Sonnet` entry.
- `provider_view_reads_the_leading_signal_at_the_users_threshold`: a reading observed at `now` with a seven-day window at 80% and no reset: `under_pressure` true at 75.0, false at 85.0, `used_percent` `Some(80.0)`; the same window resetting in 600 s: false; observed 900 s before `now`: false and `None`; with `error`: false and `None`; `None`: false and `None`.

No room:

- `one_provider_stage_waits_when_its_provider_is_full`: a Claude-only stage, Claude `FULL`, the others with room: `Wait(Some(WorkingLimit))`.
- `a_ceiling_wait_names_the_ceiling`: Claude `pv(4, Some(2), false, ..)` with `ceiling: Some(4)`, Claude-only: `Wait(Some(Ceiling))`; with `ceiling: Some(8)`: `Wait(Some(WorkingLimit))`.
- `an_unlicensed_provider_is_never_entered`: a Codex-only stage, a `Lane::CodexTerra` entry, Codex `FULL`, Claude and agy `FREE` at 0%: `Wait(Some(WorkingLimit))`.
- `a_full_provider_moves_the_entry_to_the_lowest_used_percent`: `ALL3`, `Lane::Sonnet` entry, Claude `FULL`, Codex room at 30%, agy room at 10%: `shifted(Lane::AgyNeon, NoRoom)`.
- `own_provider_with_room_wins_over_a_lower_used_percent`: `Lane::Haiku` entry, Claude room at 90% and not pressed (reset soon), Codex at 0%: `stays(Lane::Haiku)`. Rejects moving by used percent alone.
- `equal_used_percent_goes_to_the_lower_count`: Claude `FULL`, Codex `pv(3, None, false, Some(20.0))`, agy `pv(1, None, false, Some(20.0))`: agy.
- `a_full_tie_follows_claude_codex_agy`: a `Lane::CodexTerra` entry, Codex `FULL`, Claude and agy equal in percent and count: `shifted(Lane::Haiku, NoRoom)`; a `Lane::AgyHelium` entry, agy `FULL`, Claude and Codex equal: `shifted(Lane::Haiku, NoRoom)`.
- `listed_order_means_nothing`: the case of `a_full_provider_moves_the_entry_to_the_lowest_used_percent` with `implementers` `[agy, codex, claude]`, `[codex, claude, agy]` and `[claude, codex, agy]`: the same answer each time.
- `a_count_above_the_bound_has_no_room`: `pv(5, Some(3), ..)`: `has_room` false and, with nothing else licensed, `Wait(Some(WorkingLimit))`; `pv(500, None, ..)`: `has_room` true.

Unavailable lanes and no reading:

- `an_unavailable_lane_is_never_entered`: Claude `FULL`, Codex room at 0% with `lane_available: false`, agy room at 50%: agy; with agy also unavailable: `Wait(Some(WorkingLimit))`; a `Lane::CodexTerra` entry whose own lane is unavailable, Claude `FREE`: `shifted(Lane::Haiku, LaneUnavailable)`; the same with nothing else licensed: see `an_unavailable_lane_with_no_other_provider_runs_on_claude`.
- `an_unavailable_lane_with_no_other_provider_runs_on_claude`: a Codex-only stage (Claude not licensed), Codex `FREE` with `lane_available: false`, Claude `FREE`: a `Lane::CodexTerra` entry gives `shifted(Lane::Haiku, LaneUnavailable)`; a `Lane::CodexSol` entry gives `shifted(Lane::Sonnet, LaneUnavailable)`; a `Lane::CodexSol` entry with `first_attempt: false` gives `shifted(Lane::Sonnet, LaneUnavailable)` (the fallback is the one move a later attempt may make); an agy-only stage with agy unavailable and a `Lane::AgyHelium` entry gives `shifted(Lane::Haiku, LaneUnavailable)`; with Claude `FULL`: `Wait(Some(WorkingLimit))`. Rejects a unit that stalls on a missing or signed-out provider program, and `Wait(None)` for it.
- `a_provider_without_a_fresh_reading_sorts_after_every_reading`: Claude `FULL`, Codex room with `used_percent: None`, agy room at 95% unpressed: agy. Rejects treating no reading as 0%.
- `no_reading_does_not_hold_the_own_provider`: `Lane::CodexTerra` entry, Codex room with `None` and unpressed: `stays(Lane::CodexTerra)`.

Rungs on entering another provider:

- `a_floor_entry_enters_codex_at_terra`: `Lane::Haiku` entry, not mechanical, Claude `FULL`, only Codex with room: `shifted(Lane::CodexTerra, NoRoom)`.
- `a_mechanical_floor_entry_enters_codex_at_luna`: the same, mechanical: `shifted(Lane::CodexLuna, NoRoom)`. With the last test, the plan's acceptance "codex luna only for a unit marked mechanical".
- `a_top_entry_enters_codex_at_sol`: `Lane::Opus` entry, Claude `FULL`, only Codex with room: `shifted(Lane::CodexSol, NoRoom)`; also with `mechanical: true`; also when Claude is pressed with room: `shifted(Lane::CodexSol, LeadingSignal)`. The plan's acceptance "codex astra never on entering a provider".
- `a_middle_entry_enters_agy_at_neon`: `Lane::Sonnet` entry, only agy with room: `shifted(Lane::AgyNeon, NoRoom)`.
- `an_own_astra_lane_is_kept`: a `Lane::CodexAstra` entry with Codex room: `stays(Lane::CodexAstra)`; a `Lane::CodexLuna` entry, not mechanical, with Codex room: `stays(Lane::CodexLuna)`.

Kinds and the ladder:

- `review_fix_and_lead_entries_stay_on_claude`: for each of `Review`, `Fix`, `Lead` on `Lane::Sonnet`: Claude `FULL`, Codex and agy room: `Wait(Some(WorkingLimit))`; Claude room and pressed, Codex with headroom: `stays(Lane::Sonnet)`.
- `a_claude_only_kind_off_claude_waits`: a `Fix` entry on `Lane::CodexTerra` with Codex room: `Wait(None)`.
- `a_later_attempt_never_leaves_its_provider` (the plan's acceptance names this test): `first_attempt: false` throughout. A `Lane::Sonnet` entry with Claude pressed and with room, Codex and agy with headroom: `stays(Lane::Sonnet)`; with Claude `FULL`: `Wait(Some(WorkingLimit))`, never Codex or agy, whatever their readings. A `Lane::CodexSol` entry (a Codex unit that failed on terra) with Codex `FULL`, Claude room: `Wait(Some(WorkingLimit))`; with Codex pressed and with room: `stays(Lane::CodexSol)`.
- `from_entry_marks_a_first_attempt`: a `QueueEntry` with no attempt record: true; with one `OwnFailure` record: false; with one `Throttled` record (queued again on the same rung): false. Build the entry with every field of `shared-types.md` (a local `fn entry(lane, attempts) -> QueueEntry`).
- `reading_of_picks_the_provider_reading`: a snapshot with three distinct readings: each provider gets its own.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::place
rustfmt --edition 2021 --check loom/src/units/place.rs loom/src/units/place_tests.rs
wc -l loom/src/units/place.rs
```

Run them in the foreground.

## Traps

- `Implementers` order is not a preference: never iterate it to choose.
- `f64` has no `Ord`: use `total_cmp`; never `partial_cmp(..).unwrap()`.
- Never compute `limit - count` or `ceiling - count`: a count above a bound underflows `usize`.
- No default cap: compare a count only with a `ceiling` or `limit` that is Some.
- A leading signal decides only where an entry starts. It never yields `Wait`.
- `codex_lane()` and `agy_lane()` read the machine; `place.rs` never calls them. The caller passes `lane_available`.
- `UnitKind` may not be `Copy`; compare with `matches!` or `==`.

## Report

Files changed with line counts; the commands above and their results; lines added and deleted outside tests; and whether any case needed a `Wait(None)` beyond the malformed entry of step 1.

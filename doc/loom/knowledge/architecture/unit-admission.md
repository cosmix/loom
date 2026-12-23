# Unit Admission

> Limits, placement, throttles

## Working Limit

No count bounds a provider's workers by default. `units/admission.rs` keeps, per provider, the user's ceiling and a working limit in `<work dir>/units/admission.json`; the bound is the lower of the two, or none.

- Only a lagging signal (a throttle from the provider) sets a limit. It becomes half the count the signal was seen at (`cut_from` records the count); a standing limit halves, never below 1.
- Signals within `BACKOFF_HOLD_SECS` (60 s) of the last are one episode. A signal not newer than the last is dropped.
- The limit rises by one on a clean attempt end while an entry waits for room, and doubles after each quiet hold period. At `cut_from`, or the ceiling, it is dropped.
- Signals 61 to 120 s apart never back the limit below half, because the quiet period doubles it before the next cut (operator ruling: doubling per quiet period).
- A throttle row stamped ahead of the daemon's clock (the clock stepped back) stops both recoveries for the length of the step; clamping it would apply one signal again on each re-read.

## Ceiling Keys

`ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers` (0 is none), `ceilings.shift_percent` (default 75) and `ceilings.max_parallel` have a project tier and are read on every tick (`unit_dispatch.rs::read_limits`); a key that cannot be read keeps its last value. Loom sets no bound for the machine.

## Placement

`units/place.rs::place`, for one ready entry:

1. A review or other non-implement entry on a native lane waits.
2. The entry's own lane, when available, has room and shows no quota pressure.
3. A first attempt of an implement entry moves to another licensed provider with room and no pressure: the lowest used share, then fewest workers, then Claude, Codex, agy.
4. The own lane when it has room, pressed or not: a leading signal shifts and never stalls.
5. An unavailable lane falls back to Claude at the equivalent rung, else waits on Claude's bound. A first attempt in this state does not take a pressed licensed provider although it has room; that is the intended reading, and the ruling on it belongs to the operator.

A later attempt waits for room on its own provider. A move goes to the equivalent rung, never to codex astra. A unit whose start was refused on a shifted provider is not sent there again (`UnitTickState.refused_shifts`); a refused entry is never moved to a native provider other than its own, and sorts after entries with no refusal (`place_pass/order.rs`).

Pressure is `quota/pressure.rs::under_pressure`: a fresh reading (600 s) with a window at or past the shift percent that does not reset within 1800 s.

## Throttle Signals

`units/throttle.rs` matches the first 4096 bytes of each provider field, lowercased, `_` and `-` as spaces. `authentication_failed` is never a throttle. Numbers must stand alone (no adjacent ASCII letter or digit). Sources: Codex error and failed turn, agy prompt error, Claude API error rows in a started worker's transcript.

| Marker | Status |
| --- | --- |
| Claude `server_error` with `529` or `overloaded` | observed |
| `rate limit`, `429`, `too many requests`, `usage limit`, `quota exceeded`, `overloaded`, `resource exhausted`, `resource has been exhausted` | constructed from provider documentation |
| `at capacity`, `experiencing high demand` | constructed from Codex CLI messages |

No native throttle has been observed; check the table against the first real one.

## Waits and Shifts

`units/waits.rs` totals, per plan, the seconds ready workers waited behind a working limit or a ceiling, and the units shifted by reason (leading signal, no room, lane unavailable), in `<work dir>/units/waits.json`. The settings screens show the figures beside each ceiling, and the finished-plan statistics record carries them as `waits`.

## Open Gaps

- Claude throttle signals read on a tick are lost when saving the admission state fails (`place_pass.rs`).
- An unreadable cancel request can make `native_state` answer nothing, so slot counting may omit a live worker of a stage that is not executing.
- The pinned doc comments of the shared admission, waits, lane and throttle types are partly missing.
- The native throttle fold lets the latest event win, so a later event can clear `will_retry = false`; a frozen contract pins that in `index_fold`, leaving the reducer (`native_worker/machine`) as the place to change it.
- `index::unit_state` takes a unit's newest record by `created_at`, so `status`, `result` and `wait` address an older ended record after a wall-clock step back across a provider change.

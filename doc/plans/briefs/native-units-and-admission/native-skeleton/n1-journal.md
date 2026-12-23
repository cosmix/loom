# native-skeleton / n1-journal

Lane: codex sol, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent.

## Goal

SK6 and NS5/NS7's journal: the event `Throttled` and its fold into `NativeUnitState.throttle`, the event `Child`, `NativeChild` and its fold into `NativeUnitState.children`, the field `Usage.child` and `NativeUsage.child`, the manifest fields `subagents` and `subagents_off`, and the inert projections `children_line` and `family_record`. Every body is real except the two projections.

This worker belongs to stage `native-skeleton` (merge list, "Two skeleton stages"). Workers n2 to n5 start after you and compile against your fields: write the type changes first and run the check.

## Files you own

- `loom/src/native_worker/model.rs`, `loom/src/native_worker/model_event.rs` (new), `loom/src/native_worker/model_event_tests.rs` (new), `loom/src/native_worker/model_tests.rs`
- `loom/src/native_worker/index_fold.rs`, `loom/src/native_worker/index_tests.rs`
- `loom/src/native_worker/index_jobs.rs`
- `loom/src/native_worker/index.rs`, `loom/src/native_worker/index_children.rs` (new)
- `loom/src/native_worker/acp/answers.rs` and `loom/src/native_worker/admission.rs`: one literal line in each (item 9); workers n4 and n5 edit these files after you

## Read first

- `shared-types.md`, section "The native journal event".
- `native-subagents/skeleton-surface.md` sections 2 (the manifest fields), 7 (the journal) and 10 (the projections).
- `loom/src/native_worker/model.rs` (384 lines at 92a48901c): `NativeManifest`, `NativeEvent`, `impl NativeEvent` with `json_escaped_len`, `NativeUnitState`; `model_tests.rs` (the `Usage` literal at the sentinel `let event = NativeEvent::Usage {`).
- `index_fold.rs` (`fold`, `event_phase`, `apply_event`); `index_jobs.rs` (`NativeUsage`, `usage_in`); `index.rs` (the `#[path]` module lines, `mod fold_impl;`).
- `doc/loom/knowledge/mistakes/codex-worker-briefing.md`, "A New Journal Event the Real Supervisor Refused".

## What to build

1. The enum `NativeEvent` stays in `model.rs` with both new variants: the stage's `after_stage` checks and three later stages search that file for them. Measure `model.rs`. Move `impl NativeEvent` and `fn json_escaped_len` unchanged into a new `model_event.rs`, declared in `model.rs` as `#[path = "model_event.rs"] mod event;` (the pattern of `index.rs`). Put `NativeChild` (surface section 7, derives `Debug, Clone, PartialEq, Eq, Serialize, Deserialize`) in `model_event.rs` too and re-export it from `model.rs` with `pub use event::NativeChild;`, so `crate::native_worker::model::NativeChild` is its path. `model.rs` ends below 400 lines; report its count.
2. `NativeEvent`: after `Usage`'s last field, `#[serde(default, skip_serializing_if = "Option::is_none")] child: Option<String>,` with the doc of the surface; new variants `Throttled { will_retry: bool }` (doc of shared-types) and, after it, `Child { id, title, parent, live }` as section 7 writes it. The enum keeps `deny_unknown_fields`.
3. `NativeUnitState`: after `startable_since`, `pub throttle: Option<(DateTime<Utc>, bool)>,` and `pub children: Vec<NativeChild>,` with their docs. `NativeManifest`: last, `#[serde(default, skip_serializing_if = "std::ops::Not::not")] pub subagents: bool,` (with this attribute a manifest with subagents off serialises to the same bytes as one without the field) and `#[serde(default, skip_serializing_if = "Option::is_none")] pub subagents_off: Option<String>,` with the surface's docs.
4. `index_fold.rs`: the `fold` literal takes `throttle: None, children: Vec::new(),`. `apply_event` gains `NativeEvent::Throttled { will_retry } => state.throttle = Some((record.at, *will_retry)),` (the newest event wins in journal order), the `Child` arm of section 7 (guarded by `state.outcome.is_none()`), and in the `Terminal` arm, after the outcome is set, every child's `live` becomes false. A private `fold_child` as section 7 describes. `apply_event` holds 46 lines against the limit of 50 a function (`loom/tests/maintainability.rs`): put the work of the new arms, ending the children on `Terminal` included, in private helpers beside `fold_child`, so that `apply_event` stays at or under 50 lines. `event_phase` is not changed: both new events move no phase.
5. `index_jobs.rs`: `NativeUsage` gains `pub child: Option<String>,` last; `usage_in` destructures `child` and fills it.
6. `index.rs`: beside `mod fold_impl;`, `#[path = "index_children.rs"] mod children; pub use children::{children_line, family_record};`. `index_children.rs`: section 10 as written, both functions inert with the doc line `Inert: returns None until replaced by stage native-subagents.`
7. Literal sites in your files: `index_tests.rs` (its `NativeManifest {` helper and the `NativeUnitState` it builds, if any) and `model_tests.rs` (the `Usage` literal takes `child: None`; any manifest literal takes `subagents: false, subagents_off: None`). Every other site is worker n2's or n3's.
8. Search every caller of `store::read_events` and of `index::invocation_state` (`rg -n "read_events\(|invocation_state\(" loom/src`) for an assumption on the number or position of events (the mistake above: `supervisor/claim.rs` accepted only an exact event list). A `Throttled` or `Child` event arrives mid-run, after `ThreadStarted` and before `Terminal`. Report each caller you read and whether it holds; change none outside your files (report a break).
9. The two production literals outside your other files, so that the library compiles when you return: `acp/answers.rs::usage_action` gains `child: None,` after `thought`, and the `NativeManifest` literal of `admission.rs::admit_start` gains `subagents: false, subagents_off: None,`. Change nothing else in those two files.

## Tests to write

- `model_event_tests.rs` (declared from `model_event.rs`): `a_throttled_event_round_trips` (JSON `{"kind":"throttled","will_retry":true}` both ways); `a_child_event_round_trips_with_and_without_a_title_and_a_parent`; `a_usage_event_without_child_reads_as_the_workers_own` (JSON of today's `Usage` reads with `child: None` and writes back without the key); `a_manifest_without_the_subagent_fields_reads_them_off` (today's manifest JSON gives `subagents: false`, `subagents_off: None` and writes back without `subagents` or `subagents_off`); `settlement_text_is_still_clamped` (the moved `clamp_settlement_text` cuts a long `Terminal` reason as before).
- `index_tests.rs`: `the_newest_throttle_event_is_folded` (two `Throttled` events, `false` then `true`: `throttle` is the second's time and `true`); `a_child_is_folded_and_ends_with_the_invocation` and `a_child_that_runs_again_is_not_ended` (section 7's cases, exactly); `a_child_event_after_terminal_changes_nothing`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::model
cargo test --manifest-path loom/Cargo.toml --lib native_worker::index
cargo build --manifest-path loom/Cargo.toml --lib
```

The test targets compile only once workers n2 to n5 have updated every literal, so the two `cargo test` commands cannot pass when you return: `cargo build --lib` is what proves your files. Finish your edits, then report the first error of `cargo test` and the commands still to run; the main agent runs them after every worker has returned.

## Traps

- `model.rs` is within 16 lines of the limit before your change: move first, then add.
- Stage `native-lane` deletes `Queued`, `Dequeued`, `Predecessor` and `NativeUnitState.after` later; leave them.

## Report

Files changed; `model.rs`'s line count; each `read_events` caller read and its verdict; lines added and deleted outside tests.

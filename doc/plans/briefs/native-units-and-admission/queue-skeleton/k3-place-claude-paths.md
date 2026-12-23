# queue-skeleton / k3-place-claude-paths

Lane: agy helium, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent.

## Goal

SK8 for stage `admission`'s placement (types and two accessors real, functions stubs), and the visibility changes stages `throttle-signals` and `claude-units` call (merge list S2 and the `claude_running.rs` row). A floor-lane copy job: every declaration is written out in the surfaces; no design choice is open.

## Files you own

- `loom/src/units/place.rs` (created empty by the main agent)
- `loom/src/subagent_lifecycle/claude_running.rs`
- `loom/src/commands/hook/reviewer_model.rs`

## Read first

- `admission/skeleton-surface.md`, section `loom/src/units/place.rs`: copy it whole.
- `throttle-signals/skeleton-surface.md`, section 3: the code of `proven_path` and the wrapper.
- `loom/src/subagent_lifecycle/claude_running.rs`: `fn proven_transcript` (it holds the body you split) and its tests in `claude_running_tests.rs`.
- `loom/src/commands/hook/reviewer_model.rs`: `fn resolve_for`.

## What to build

1. `place.rs`: the surface's file as written, including its `use` lines and doc comments. Real bodies: `PlaceView::of` and `PlaceView::of_mut` (a `match` on `Implementer` with no `_` arm). Every other function: `todo!("replaced by stage admission")`, each unread parameter named with a leading underscore (`_entry`, `_licensed`, `_snapshot`, `_provider`, `_reading`, `_now`, `_shift_percent`, `_lane_available`, `_count`, `_state`, `_view`; a `&self` method needs none). Derives as the surface gives them; `Placement` is `Copy, Eq` (merge list S4). No test module line and no `place_tests.rs`: stage `admission` adds them.
2. `claude_running.rs`: replace the body of `proven_transcript` by the call to a new `pub(crate) fn proven_path<'a>(path: &'a Path, parent_session_id: &str, agent_id: &str) -> Option<&'a Path>` holding the old checks, as section 3 of the throttle-signals surface writes it; make `proven_transcript` `pub(crate)` (claude-units surface section 6); `fn recently_active` in the same file becomes `pub(crate) fn recently_active`, nothing else. Doc comments as in the surface.
3. `reviewer_model.rs`: `fn resolve_for` becomes `pub(crate) fn resolve_for`. Nothing else.

## Tests to write

None new: the existing `claude_running_tests.rs` (`a_path_naming_another_agent_is_not_trusted`, `a_path_with_parent_dir_or_relative_form_is_not_trusted`, `a_wrong_extension_is_not_trusted`) prove the split kept the behaviour; they must pass unchanged.

Contract files (merge list, "Contract files the skeleton declares"): you declare and create, each with one doc line and its `#[cfg(test)] mod` line in the parent the table names: `loom/src/units/place/contract_tests.rs`. The parent files of those lines are yours for that line.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib subagent_lifecycle::claude_running
cargo test --manifest-path loom/Cargo.toml --lib commands::hook::reviewer_model
cargo clippy --manifest-path loom/Cargo.toml --lib --tests -- -D warnings
```

`place.rs` compiles once worker k1 has written `QueueEntry` and `UnitKind` and worker k2 has written `ProviderAdmission`, `WaitReason` and `ShiftReason`. If they have not yet, finish your edits, then report the first error and the commands still to run.

## Traps

- Do not add `#[allow(...)]` anywhere: every item of `place.rs` is `pub` in a `pub mod` and does not warn.

## Report

Files changed; lines added and deleted outside tests.

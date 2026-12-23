Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagents / s6-family-status

Lane: agy helium, effort high; common.md rule 13 binds you, about 20 minutes. Starts with s1 to s5.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed, unless its section names the program version it was read at: every fixture you build from a claim carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the user's `loom subagents probe`; where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

The text surfaces of NS3 and NS5: the `children:` line of `loom subagents status` and `result`, the family section of a native unit's review brief (stage dispatch calls it, DP6), and the scheduling report's per-provider subagent lines that `loom status` shows.

## Files you own

- `loom/src/native_worker/index_children.rs` (created by the skeleton: bodies of `children_line` and `family_record`)
- `loom/src/native_worker/index_children_tests.rs` (new; declared in `index_children.rs`: `#[cfg(test)] #[path = "index_children_tests.rs"] mod tests;`)
- `loom/src/orchestrator/scheduling_report_subagents.rs` (created by the skeleton: body of `subagent_alerts`, and its tests in a `#[cfg(test)] mod tests` at the end, as `scheduling_report_codex.rs` has)

Remove the `Inert: ... replaced by stage native-subagents.` doc line of every body you write: the plan's leftover search is `rg -n "replaced by stage" loom/src loom-hooks`.

Read only: `native_worker/model.rs` (`NativeChild`, `NativeUnitState`, `NativeManifest.subagents`), `orchestrator/scheduling_report.rs` (`Alert`, `Severity`, `SchedulingReport.native_subagents`), `scheduling_report_codex.rs` (the pattern), `commands/subagents/native_view.rs` (the skeleton's call sites).

## The change

`children_line(children)`: `None` when empty; else `children: ` and each child in order, joined by `, `: `<id>`, then ` (<title>)` when known, then ` live` (`live`), ` ended` (`ended`), or ` stopped` (neither: the invocation ended before the stream reported the child's end).

`family_record(work_dir, state, changed)`: `None` when `state.children` is empty. Else this Markdown, each line ending in `\n`:

```text
## Subagents of this unit

The worker started <n> subagent(s) of its own; they wrote in this unit's worktree, so every changed file below may hold their work.

- <id>: <title, or "what it was asked was not reported">
...

Files of this unit that changed: <changed joined by ", ", or "none">.
```

followed, when any child is not `ended`, by `Incomplete: the provider's stream reported no end for <ids joined by ", ">.`, and, when the invocation's `provider.log` (`store::invocation_dir(work_dir, stage, invocation)`, read with a bounded no-follow reader, last 256 bytes) ends with `supervisor::io::CAPPED_MARKER`, by `Incomplete: the provider log reached its cap; the stream after it was not kept for inspection.`. An unreadable log adds nothing.

`subagent_alerts(report)`: one `Alert { severity: Severity::Info, text }` per line of `report.native_subagents`, in order.

## Tests

`index_children_tests.rs`: `no_children_prints_nothing`; `line_names_each_state` (live, ended, stopped, with and without a title); `family_record_counts_and_flags_incomplete` (two children, one without an end → the `Incomplete:` line names it); `family_record_without_a_title`; `family_record_flags_a_capped_log` (a record dir whose `provider.log` ends with the marker).

`scheduling_report_subagents.rs` tests: `each_line_is_one_info_alert`; `no_lines_no_alerts`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::index
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::scheduling_report
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::native_cli_view_tests
rustfmt --edition 2021 --check loom/src/native_worker/index_children.rs loom/src/native_worker/index_children_tests.rs loom/src/orchestrator/scheduling_report_subagents.rs
```

`native_cli_view_tests` must pass unchanged: a unit without children prints as at 62beb743c.

## Report

Files and line counts; checks and results; lines added and deleted outside tests (about +80); sentences made false: none.

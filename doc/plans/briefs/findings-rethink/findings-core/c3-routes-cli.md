# C3: apply rules, routes, CLI, findings attachment, past-run import wiring

Read `doc/plans/briefs/findings-rethink/common.md` first: D5, D10 to D13 are your spec. Rust.
Codex unit queued after C1 (`--after codex:C1`).

## Files you own

- `loom/src/planning/findings/apply.rs`, `loom/src/planning/findings/apply_tests.rs` (new)
- `loom/src/plan_server/trace/**` except contract test files
- `loom/src/cli/types_ops.rs` (`PlanCommands::Findings`), `loom/src/cli/dispatch.rs` (its arm),
  `loom/src/commands/plan/findings.rs` (new), `loom/src/commands/plan/mod.rs`, shell completion
  routing tests under `loom/src/completions/` that list `loom plan` subcommands
- `loom/src/plan_session/attachments/**` (the `Findings` kind)
- `loom/src/plan_server/wire/fixtures/` attachment fixtures that list attachment kinds, if any

## Where things are

- Routes: `plan_server/trace/mod.rs:99-122` `findings_routes()`; `status_route.rs` (`check_feature`
  ~:48-68, `update_ledger` ~:70-95 with the `normalized_hash` guard and `save_document`,
  `status_of` ~:100); `status_many_route.rs` (`MAX_STATUS_IDS`). Inline tests use the old format.
- Access: `Action::TriageFindings` (`plan_server/hosted/access/table.rs:30`).
- Person for `Decided-by:`: the request's identity as the comment and review routes read it
  (`rg -n "display_name" loom/src/plan_server/collab | head`); solo writes `you`.
- CLI: `cli/types_ops.rs:69-113` `PlanCommands`, `cli/dispatch.rs:74-85`, precedent
  `commands/plan/summary.rs` + `planning/summary/seal.rs` (claims by `LOOM_SESSION_ID`).
- Locking and write: `fs/locking.rs:39` `lock_plan`; `import_review`'s no-follow replace.
- Attachments: `plan_session/attachments/mod.rs:27-33` `AttachmentKind`, `:46` `Attachment`,
  `:77-110` inputs (`deny_unknown_fields`).
- Trace load for D5: `plan_server/trace/view_route.rs` (`/api/trace/<feature>`); call `import_pending` with
  `run_review_paths(project, slug)` for every plan of the feature, under the ledger lock, before the
  build. A failure is logged and never blocks the trace.

## Required outcome

1. `apply_sort(ledger_text, result: &SortResult, ctx: &ApplyContext) -> ApplyOutcome { text,
   applied: usize, refused: Vec<Refusal> }`, pure, rules exactly D12. `SortResult` (serde, JSON,
   `deny_unknown_fields`): `{ groups: [{id: "G-<n>"|"new-<k>", title, summary, importance}],
   entries: [{id, group?: "G-<n>"|"new-<k>", importance?, duplicate_of?, close?: {reason,
   citation: {path, line?} | {plan, stage?}}}] }`. `ApplyContext` answers `path_exists(path,
   line)` and `plan_exists(slug, stage)` (closures, so tests need no filesystem).
2. Routes per D10, all-or-nothing, hash guard, one save; `move` and `group` new. Each new route
   declares the same `RouteAccess` as `status` in `findings_routes()` and requires
   `Action::TriageFindings` in its handler as `status_route.rs:60` does. Delete the
   `addressed`/`unaddressed`/`dismissed` handling.
3. CLI per D11 with `--json` output of applied and refused counts; exit 1 on a malformed result,
   0 with refusals listed otherwise.
4. `AttachmentKind::Findings { ids, group, label }` with input validation (1 to 200 ids of the form
   `F-<n>`, group `G-<n>` or none, label at most 120 chars).
5. Update every test in your files.

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib planning::findings::apply
cargo test --manifest-path loom/Cargo.toml --lib plan_server::trace::
cargo test --manifest-path loom/Cargo.toml --lib plan_session::attachments
cargo test --manifest-path loom/Cargo.toml --lib cli::
```

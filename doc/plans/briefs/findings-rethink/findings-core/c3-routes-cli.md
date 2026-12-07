# C3: apply rules, routes, CLI, findings attachment, past-run import wiring

Read `doc/plans/briefs/findings-rethink/common.md` first: D5, D10 to D13 are your spec. Rust.
Codex unit queued after C1 (`--after codex:C1`). Line numbers below are from the tree before this
plan; locate each site with `rg` or `loom map --outline`, never by line.

## Files you own

- `loom/src/planning/findings/apply.rs`, `loom/src/planning/findings/apply_tests.rs`,
  `loom/src/planning/findings/write.rs`, `loom/src/planning/findings/write_tests.rs` (new), and
  the module lines in C1's `loom/src/planning/findings.rs`, added after C1 returned: `pub mod
  apply;`, `pub mod write;`, `#[cfg(test)] mod apply_tests;`, `#[cfg(test)] mod write_tests;`,
  `#[cfg(test)] mod apply_contract_tests;` and `#[cfg(test)] mod write_contract_tests;` (if
  missing)
- `loom/src/plan_server/trace/**` except contract test files, including the new
  `plan_server/trace/findings_import.rs` and its tests; the findings assertions of the existing
  `plan_server/trace/contract_tests.rs` and `status_many_contract_tests.rs` (INTEGRITY lists them)
- `loom/src/cli/types_ops.rs` (`PlanCommands::Findings`), `loom/src/cli/dispatch.rs` (its arm),
  `loom/src/commands/plan/findings.rs` (new), `loom/src/commands/plan/mod.rs`, shell completion
  routing tests under `loom/src/completions/` that list `loom plan` subcommands
- `loom/src/plan_session/attachments/**` (the `Findings` kind, input, block format and parse)
- `loom/src/plan_server/uploads/mod.rs` (`resolve_for`), `loom/src/plan_server/chat/draft_continue.rs`
  and `loom/src/plan_server/wire/tests_chat.rs` (exhaustive `AttachmentInput` matches ~260 and
  ~410)

Read-only, frozen at the contract phase: every `*contract_tests.rs` file the stage's CONTRACT
SURFACE names. Declare `#[cfg(test)] mod move_contract_tests;` and `mod import_contract_tests;`
in `plan_server/trace/mod.rs` if the contract session left them out.

## Where things are

- Routes: `plan_server/trace/mod.rs` `install` (~53) and `findings_routes()` (~99-122);
  `status_route.rs` (`check_feature` ~48-68, `pub(super)` today; `update_ledger` ~70-95 with the
  `normalized_hash` guard and `save_document`; `status_of` ~100; the empty-reason refusal
  ~124-127); `status_many_route.rs` (`MAX_STATUS_IDS`). Inline tests use the old format.
- Access: `Action::TriageFindings` (`plan_server/hosted/access/table.rs:30`).
- Person for `Decided-by:`: `ApiRequest.person: Option<Arc<Person>>` (`plan_server/ids.rs:61`),
  `Person.display_name` (as `collab/commits.rs:69` reads it); `None` (solo) writes `you`.
- CLI: `cli/types_ops.rs:69` `PlanCommands`, `cli/dispatch.rs:71-86` `dispatch_plan`, precedent
  `commands/plan/summary.rs` (its arm is written
  `crate::commands::plan::summary::execute(command)`) and `planning/summary/seal.rs`.
- Locking and write: `fs/locking.rs` `lock_plan` (in `plan_lock_dir()`, outside a session's
  sandbox; the sessions stage allows it for the sessions that run these commands);
  `import_review`'s no-follow replace.
- Attachments: `plan_session/attachments/mod.rs` `AttachmentKind` (~27), `Attachment` (~46),
  `AttachmentInput` (~77, untagged) and `FileTag` (~85) with `deny_unknown_fields` inputs;
  `format.rs::format_message(text, attachments)` and `file_header`; `parse.rs::parse_unwrapped`
  and `parse_header`.
- Past-run import (D5): `plan_server/review/built.rs::run_review_paths(project, slug)`
  (`pub(crate)`); `PlanContext::on_batch` (`plan_server/context.rs:206`), run after
  `project.refresh` and skipped on the initial batch; `ctx.read_only()`; shutdown precedent
  `plan_server/trace/settle_queue.rs`.

## Required outcome

1. `apply_sort(ledger_text, result: &SortResult, ctx: &ApplyContext) -> ApplyOutcome { text,
   applied: usize, refused: Vec<Refusal { id, reason }> }`, pure, rules exactly D12 (not in
   batch, changed since the sort read it, not open, pinned, unknown id, group full, unsafe or
   missing citation path, a gone citation that is not the entry's own `Where:` path or still
   exists, missing plan or stage, missing duplicate target, new group without a title).
   `SortResult` (serde, JSON, `deny_unknown_fields`): `{ groups: [{id: "G-<n>"|"new-<k>", title,
   summary, importance}], entries: [{id, group?: "G-<n>"|"new-<k>", importance?, duplicate_of?,
   note?, close?: {reason, citation: {path, line?} | {plan, stage?} | {gone}}}] }`.
   `ApplyContext` holds the `SubmittedBatch` and answers `path_exists(path, line)` and
   `plan_exists(slug, stage)` (closures, so tests need no filesystem); `apply_sort` itself
   refuses an absolute path, a `..` component, and (through `path_exists`) a symlink component.
   `SubmittedBatch::of(ledger_text, ids)` hashes each listed entry's text as `Sorted:` does. A
   closure reason is cut so `closed: <reason> (<citation>)` fits the 200-character cap with the
   citation intact; a `note` is cut to 200 characters and written as `Note:` on an entry left
   open.
2. `planning::findings::write` (D11): `set_statuses`, `add_entry` and `apply_result_file`, each
   under `lock_plan` with a fresh read and the no-follow replace, all or nothing.
   `apply_result_file` builds the `ApplyContext` from the tree (`path_exists` with the D2 path
   rules, `plan_exists` from the feature's plans), reads and removes the result file under the
   lock, and answers `Ok(None)` when the file is absent; the sessions stage calls it from the
   server process when a sort session ends.
3. Routes per D10, all-or-nothing (every id checked before the one save), hash guard; reopen
   pins; `move` refuses a destination past `MAX_GROUP_MEMBERS`; `move` and `group` new (handlers
   `move_route::move_route` in `trace/move_route.rs` and `group_route::group_route` in
   `trace/group_route.rs`, the names the move contract calls),
   registered as `path: "/api/findings/move"` and `path: "/api/findings/group"` with the status
   routes' role and access, each requiring `Action::TriageFindings` in its handler through
   `check_feature`. Make `check_feature` `pub(in crate::plan_server)`. Delete the
   `addressed`/`unaddressed`/`dismissed` handling; accept an empty drop reason.
4. CLI per D11: `set` and `add` only (no `apply`), each a thin call into `write::set_statuses`
   or `write::add_entry` (written `crate::planning::findings::write::set_statuses(..)` or through
   a `use` import, so the source graph binds the call; the stage's reachable check follows
   `dispatch_plan` to `set_statuses`); exit 1 with the error on an unknown id, printing nothing
   written. The dispatch arm is `crate::commands::plan::findings::execute(command)`.
5. The findings attachment exactly as common.md D13 pins it (Rust input and `Attachment` fields,
   block header, parse round trip, `resolve_for` against the input's own feature's ledger, every
   exhaustive match updated, including `draft_continue.rs::available`'s missing-name arm, which
   names a findings input by its label). Add a round-trip test in `plan_session::attachments`,
   and a `plan_server::uploads` test with features `alpha` and `beta` that each hold an `F-1`
   with different text: each findings input resolves to its own feature's text.
6. Past-run import (D5): `findings_import.rs` with `install(ctx: &Arc<PlanContext>)` called from
   `trace::install` and `import_feature(ctx: &PlanContext, feature: &str) -> anyhow::Result<usize>`
   (pub; the import contract calls it): gather `run_review_paths` for every plan with
   `plan.feature == Some(feature)` under the project read guard, drop the guard, then call
   `planning::findings::import_pending(root, feature, &paths)`. `install` spawns one thread named
   `loom-plan-findings-import` that imports every feature once and stops between features when
   the server is stopping, and registers a batch hook that imports each feature whose plans
   directory or a top-level `doc/plans/` or `doc/plans/archive/` run review is in the batch. Both
   skip a read-only server; a failure is logged with `tracing::warn!`. `view_route.rs` stays
   read-only.
7. Update every test in your files.

## Verify

While C2 and C4 are still working, verify with

```bash
cargo check --manifest-path loom/Cargo.toml --lib --message-format short 2>&1 | rg 'src/(planning/findings/(apply|write)|plan_server/(trace|uploads|chat/draft_continue|wire/tests_chat)|plan_session/attachments|cli/|commands/plan/)'
```

and aim for zero errors in your own files. The main agent runs these after the wave:

```bash
cargo test --manifest-path loom/Cargo.toml --lib planning::findings::apply
cargo test --manifest-path loom/Cargo.toml --lib planning::findings::write
cargo test --manifest-path loom/Cargo.toml --lib plan_server::trace::
cargo test --manifest-path loom/Cargo.toml --lib plan_session::
cargo test --manifest-path loom/Cargo.toml --lib plan_server::uploads
cargo test --manifest-path loom/Cargo.toml --lib cli::
```

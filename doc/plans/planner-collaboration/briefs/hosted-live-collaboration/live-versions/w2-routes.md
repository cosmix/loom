# live-versions W2: history routes and restore

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md`,
`doc/product/planner-collaboration/section_07.md` ("The timeline", "Comparing versions",
"Restoring a version") and the "interface-drift:" memories (role check, read filter, request
test helper) first. You own only the files listed for W2. W1 implements `Versions` in parallel;
call it through the API in common.md and the plan's CONTRACT SURFACE line for this stage.

## Grounding

- Route modules: `RouteSpec { method, path, body, role, handler }` (`plan_server/routes.rs`),
  `ApiRequest`/`ApiResponse` and `QueryParams` (`plan_server/request.rs`); read
  `plan_server/files/mod.rs` and `files/diff.rs` as the pattern for GET routes with a `path`
  query (`wire::paths::to_doc_rel`, doc-relative paths on the wire).
- Plan 1 replaces route `Role`s with its per-feature check in hosted mode: use its landed API.

## What to build

- `routes.rs` (`pub fn routes() -> Vec<RouteSpec>`; the main agent registers it). Every GET
  route declares its access (plan 1's test fails a route without one) and filters what it lists
  through `ctx.access().visible(&person)` (which hides only missing features and other people's
  kickoff drafts; every signed-in person reads every existing feature's history); `compare` declares
  `RouteAccess::Feature { action: Action::ReadHistory, from: TargetFrom::DocQuery("path") }`:
  - `GET /api/history?path=&before=&kind=&person=`: `HistoryPage { versions: [VersionView],
    more }` (50 per page) with `RouteAccess::Feature { action: Action::ReadHistory, from: TargetFrom::DocQuery("path") }`.
  - `GET /api/history/feature?feature=&before=`: every document's recent versions newest first,
    including removed documents (paths with versions whose file is gone); `RouteAccess::Feature {
    action: Action::ReadHistory, from: TargetFrom::Query("feature") }` and every listed path
    filtered through `ctx.access().visible(&person).doc(..)`.
  - `GET /api/history/compare?path=&from=&to=` (`to` a version id or `current`):
    `ComparisonView { before, after, passages: [{ start, end, author: AuthorView }] }`; texts
    over 1 MiB answer 413 as `files/diff.rs` does. Named comparisons are queries of this route:
    `from=turn:<turn key>` resolves through `turn_range`; `from=settled` to the last Settle
    version; the web builds "changed while open" and plan 3 builds "since you last looked" and
    "since my approval" from stored version ids.
  - `GET /api/history/restore-preview?path=&version=`: `RouteAccess::Feature { action: Action::ReadHistory, from: TargetFrom::DocQuery("path") }`;
    `{ open_by: [PersonView], running_turn:
    Option<{ chat, turn }>, has_errors: bool, locked: bool }` from `LiveDocs::viewers`, the
    running turn that changed the document and the plan validation of the version's text.
  - `POST /api/history/restore` JSON `{ path, version, block: Option<{start,end}>,
    with_errors: bool }`: `RouteAccess::Handler` plus `ctx.access().require(&person, &Target::of_doc(rel),
    Action::RestoreVersion, false)` (editor or owner), refuse a locked plan,
    refuse a plan with errors unless `with_errors`, then `Versions::restore`.
- `restore.rs`: the block revert: take the `before` text of the comparison's changed block and
  splice it into the current text at the block's current range (mapped with
  `text::position::map_range` from the compared version to now); `Removed` answers 409.
- `wire/history.rs`: the view types above with serde, `deny_unknown_fields`, and the fixture
  `wire/fixtures/history.json` round-tripped by a test like `wire/message.rs` `assert_fixture`.

## Tests

`route_tests.rs`: each route for a viewer (a person with no grant), paging, the 413 path, restore with and without
errors, a block revert after the block moved, restore-preview naming open people; drive them
with plan 1's `serve_hosted`, `get_as` and `post_as` from `plan_server/tests/support.rs`. Route contract
tests in `versions/route_contract_tests.rs` exist; never edit them.

## Done when

The module compiles (`cargo build --manifest-path loom/Cargo.toml`); Codex runs no
fixture-backed tests, the orchestrator runs `--lib plan_server::live::versions::`. Report the
route list and view types for the web worker.

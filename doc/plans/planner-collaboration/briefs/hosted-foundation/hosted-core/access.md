# hosted-core / access — roles, actions, the permission table and route declarations

Read `../common.md` first. Section 02 "Roles" and "Role permissions" are your contract: the
permission table there is the only source; do not add, merge or drop rows.

## You own

- `loom/src/plan_server/hosted/access/mod.rs` (the pinned types), `access/table.rs` (`permits`),
  `access/target.rs` (`Target::of_doc`, `TargetFrom` resolution helpers), `access/table_tests.rs`
- `loom/src/plan_server/routes.rs` (`RouteSpec.access: RouteAccess`, and a test that every route
  declares one)
- the `access:` field of every `RouteSpec` literal in: `files/mod.rs`, `search/mod.rs`,
  `features.rs`, `concept/routes.rs`, `guidance/brief_route.rs`, `commands/mod.rs`,
  `review/routes.rs`, `summaries/routes.rs`, `pressure/routes.rs`, `run/routes.rs`,
  `run/abandon/route.rs`, `uploads/mod.rs`, `chat/drafts.rs`, `trace/mod.rs`,
  `trace/view_route.rs`, `web_fetch/routes.rs`, and the test literals in `routes.rs`,
  `gate_tests.rs`, `tests/shutdown_pending.rs` and `commands/contract_tests.rs` (there also add
  the gate worker's new `ApiRequest` field, `person: None`). Not `server_info/mod.rs` (the web
  worker's) and not `tests/support.rs` (the gate worker's).

## The permission table

`permits(role, action, own)` encodes section 02's table row for row, with an exhaustive `match`
on `Action` (no wildcard). Rows marked "Own" (`EditOwnComment` for every role from commenter up;
`ResolveThread` for a commenter) need `own == true`; `ResolveThread` for editor and owner ignores
`own`. `TakeOwnership` is `Editor` only (owners already own; non-members who may take ownership
are decided by stage membership-and-roles, not this table). `LeaveFeature` is every role.
`table_tests.rs` holds one test per row asserting the four roles' answers exactly as the table
reads, so a changed row fails a named test.

## Targets

`Target::of_doc(repo_rel)`: `planning::kinds::feature_dir_name` gives `Some(feature)` ->
`Feature(feature)`; otherwise `planning::kinds::classify` returning `Plan { feature: None, .. }`,
`Brief`, or `RunReview` -> `Standalone`; everything else under `doc/` (knowledge, the summary
store, other documents) -> `ProjectWide`. Section 02: standalone plans are open to every signed-in
person with an editor's rights, project-wide documents are read-only for everyone.
`pub fn role_for_open_target(target: &Target) -> Option<FeatureRole>` returns `Some(Editor)` for
`Standalone`, `Some(Viewer)` for `ProjectWide`, `None` for `Feature` (membership decides).
`TargetFrom::DocQuery(name)`: the query value is doc-relative (the value of `path=` gets `doc/` prefixed, see
`wire::paths::to_doc_rel`); resolve it through `planning::paths::check_relpath_syntax` and prefix
`doc/`. `Query(name)` names a feature slug. `PathTail(prefix)` takes the path after the route's
prefix as a feature slug (`/api/trace/<feature>`). Expose `pub fn resolve(from: &TargetFrom,
req_path: &str, query: &QueryParams) -> Option<Target>`.

## Route declarations

| Route | `access` |
| --- | --- |
| `GET /api/tree`, `/api/features`, `/api/search`, `/api/kickoffs`, `/api/summaries/panel` | `Handler` (the handler filters the list by visibility) |
| `GET /api/doc`, `/api/diff/head` | `Feature { ReadDocuments, DocQuery("path") }` |
| `GET /api/diff/turn`, `/api/turn-sections` | `Handler` (the turn's paths decide) |
| `GET /api/hashes`, `/api/open-questions`, `/api/implemented-by`, `/api/built` | `Handler` |
| `GET /api/compare`, `/api/at-commit`, `/api/ref`, `/api/settled-version` | `Feature { ReadHistory, DocQuery("path") }` where the route takes `path`, else `Handler` |
| `GET /api/concept/<key>` | `Handler` (the page key names the feature) |
| `GET /api/trace/<feature>` | `Feature { ReadDocuments, PathTail("/api/trace/") }` |
| `POST /api/save` | `Feature { EditDocuments, DocQuery("path") }` |
| `POST /api/restore` | `Handler` (paths in the body; `RestoreVersion`) |
| `POST /api/settle` | `Feature { MarkSettled, DocQuery("path") }` |
| `POST /api/settle-all` | `Feature { MarkSettled, Query("feature") }` |
| `POST /api/findings/status` | `Handler` (`TriageFindings`) |
| `GET /api/session/brief`, `/api/session/commands` | `Handler` (the session's feature, `JoinChat`) |
| `POST /api/attachments` | `Handler` (`AddressClaude` on the chat's feature) |
| `POST`/`DELETE` `/api/kickoffs/...` | `Handler` (only the person's own kickoff) |
| `/api/summaries/rebuild`, `auto`, `release`, `answer` | `Handler` (`EditDocuments` on the summary's feature) |
| every `/api/run/*` and `/api/pressure/*` route | `SoloOnly` |
| `GET /api/web-fetch` | `Open` |
| `POST /api/web-fetch` | `SoloOnly` |

Confirm each target parameter by reading the handler (`req.query.get(..)`) before declaring
`Query`/`DocQuery`; when the handler reads its target from the body, declare `Handler`. A route
missing from this table gets `Handler` and a line in your report. In solo mode `access` is never
read; `role` keeps its meaning there.

## Contracts this worker's code must pass

`permission-table-matches-section-02` (see the plan). Add a test in `routes.rs` that every route of
`all_routes()` whose path starts with `/api/run/` or `/api/pressure/` is `SoloOnly` and that no
route is `Open` except `/api/server`, `/api/me`, `/api/nickname` and `GET /api/web-fetch`.

## Report

Every route whose declaration differs from the table, and why.

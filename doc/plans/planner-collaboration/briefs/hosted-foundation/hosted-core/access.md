# hosted-core / access — roles, actions, the permission table and route declarations

Read `../common.md` first. Section 02 "Roles" and "Role permissions" are your contract: the
permission table there is the only source; do not add, merge or drop rows.

## You own

- `loom/src/plan_server/hosted/access/mod.rs` (the pinned types, with the derives `common.md`
  gives), `access/table.rs` (`permits`), `access/target.rs` (`Target::of_doc`, `resolve`),
  `access/table_tests.rs`
- `loom/src/plan_server/routes.rs` (`RouteSpec.access: RouteAccess`, the hosted branch of
  `install_all`, and the route tests below)
- the `access:` field of every `RouteSpec` literal in: `files/mod.rs`, `search/mod.rs`,
  `features.rs`, `concept/routes.rs`, `guidance/brief_route.rs`, `commands/mod.rs`,
  `review/routes.rs`, `summaries/routes.rs`, `pressure/routes.rs`, `run/routes.rs`,
  `run/abandon/route.rs`, `uploads/mod.rs`, `chat/drafts.rs`, `trace/mod.rs`,
  `trace/view_route.rs`, `web_fetch/routes.rs`, and the test literals in `routes.rs`,
  `gate_tests.rs`, `tests/shutdown_pending.rs` and `commands/contract_tests.rs`. Not
  `server_info/mod.rs` (the web worker's) and not `tests/support.rs` (the gate worker's).
- the gate worker's new fields in two test files you own: `headers: Vec::new()` in the
  `RequestHead` literal of `gate_tests.rs`, and `person: None, sign_out_url: None` in the
  `ApiRequest` literal of `commands/contract_tests.rs`
- `summaries/routes.rs::writable`: the holder test becomes `req.ctx.acts_as_holder(req.browser)`
  (pinned in `common.md`, written by the gate worker in parallel), so hosted rebuild, release and
  answer requests get `AnswerRight::Holder`; solo is unchanged
- `summaries/mod.rs::install` and `summaries/rebuilds/api.rs` (Decision 26): right after
  `set_rebuilds`, call `rebuilds.set_auto(..)` with `plan.summaries_auto`: in hosted mode
  `ctx.hosted().config.summaries_auto`; in solo `user_config::load_strict(ctx.root(), <the
  plan.summaries_auto KeySpec>)` (`plan_server::run` already refused a bad value at start; if the
  read fails now, keep the default `true` and log a lifecycle warning). Add
  `pub fn auto_enabled(&self) -> bool` beside `set_auto` (it reads the scheduler's setting under
  the same lock), and fill `ServerInfo.summaries_auto` from it in `server_info/mod.rs` (one line in
  the web worker's file; tell them).
- `summaries/routes.rs::auto` in solo: after the holder check and the body, write the key with
  `user_config::set_scoped(ctx.root(), scope, <spec>, &ConfigValue::Bool(enabled))`, where `scope`
  is `ConfigScope::Project` when `user_config::source_of` answers `Project` or
  `.loom/work/config.toml` exists, else `ConfigScope::User` (Decision 19's rule, resolved just
  before the write); only on success call `set_auto`. A failed write answers 500
  `{"error":"config_write","message":...}` and leaves the scheduler unchanged. Update
  `summaries/routes/tests.rs` (redirect the user file with `user_config::redirect_user_config`;
  never the real `~/.loom`): the save lands in the project file when it exists, else the user
  file, and a read-only target file leaves the scheduler and both files unchanged. Contract
  `solo-summaries-auto-in-config` (the gate worker's `hosted_gate_contracts.rs`) must pass.

All paths above are under `loom/src/plan_server/`.

## The permission table

`permits(role, action, own)` encodes section 02's table row for row, with an exhaustive `match`
on `Action` (no wildcard). Rows marked "Own" (`EditOwnComment` for every role from commenter up;
`ResolveThread` for a commenter) need `own == true`; `ResolveThread` for editor and owner ignores
`own`. `GrantRoles` is `Owner` only (the table's last row; who may lower their own role is
stage membership-and-roles' handler rule, not this table).
`table_tests.rs` holds one test per row asserting the four roles' answers exactly as the table
reads, so a changed row fails a named test.

## Targets

`Target::of_doc(repo_rel)`: `planning::kinds::feature_dir_name` gives `Some(feature)` ->
`Feature(feature)`; otherwise `planning::kinds::classify` returning `Plan { feature: None, .. }`,
`Brief`, or `RunReview` -> `Standalone`; everything else under `doc/` (knowledge, the summary
store, other documents) -> `ProjectWide`. Section 02: everyone signed in reads standalone plans,
superowners and owners (the planner levels) edit them, and project-wide documents are read-only
for everyone.
`pub fn role_for_open_target(target: &Target) -> Option<FeatureRole>` returns `Some(Viewer)` for
`ProjectWide` and `None` for `Feature` and `Standalone` (stage membership-and-roles decides them
from the person's grants and level).

`pub fn resolve(from: &TargetFrom, req_path: &str, query: &QueryParams) -> Option<Target>`:

- `DocQuery(name)`: the value is relative to `doc/` (the form `/api/doc` takes).
  `planning::paths::check_relpath_syntax` already returns the path joined under `doc/`; pass that
  to `Target::of_doc` and add no second `doc/`.
- `RepoDocQuery(name)`: the value is repository relative (`doc/product/planner-collaboration/index.md`, the form
  `/api/at-commit` takes); strip `doc/` with `wire::paths::to_doc_rel`, check the rest with
  `check_relpath_syntax`, then `Target::of_doc`. A value outside `doc/` resolves to `None`.
- `Query(name)`: the value is a feature slug.
- `PathTail(prefix)`: the path after the route's prefix is a feature slug (`/api/trace/<feature>`).
- A missing or invalid value resolves to `None`.

Unit tests in `table_tests.rs` (or a `target_tests.rs` beside `target.rs`):
`resolve(DocQuery("path"))` with `path=product/alpha/index.md` gives `Feature("alpha")`;
`resolve(RepoDocQuery("path"))` with `path=doc/product/alpha/index.md` gives `Feature("alpha")`;
`DocQuery` with `path=doc/product/alpha/index.md` does not give `Feature("alpha")`; `Query`,
`PathTail`, a standalone plan and a knowledge document each give the expected target.

## Route declarations

Each row matches the route modules and the query parameters their handlers read.

| Route | `access` |
| --- | --- |
| `GET /api/tree`, `/api/features`, `/api/search`, `/api/summaries/panel` | `Handler` (every signed-in person reads them; `/api/features` adds the person's role per feature, the panel drops a missing feature's ids) |
| `GET /api/kickoffs`, `GET /api/kickoffs/<id>` | `Handler` (the person's own kickoffs only) |
| `GET /api/doc`, `/api/diff/head`, `/api/diff/turn` | `Feature { ReadDocuments, DocQuery("path") }` |
| `GET /api/turn-sections` | `Handler` (`session` and `turn`; the turn's paths decide) |
| `GET /api/hashes`, `/api/open-questions`, `/api/implemented-by` | `Handler` (project-wide lists; a missing feature's paths dropped) |
| `GET /api/built` | `Feature { ReadDocuments, DocQuery("section") }` |
| `GET /api/compare` (`commit`), `GET /api/ref` (`name`) | `Handler` |
| `GET /api/at-commit` | `Feature { ReadHistory, RepoDocQuery("path") }` |
| `GET /api/settled-version` | `Feature { ReadHistory, DocQuery("path") }` |
| `GET /api/concept/<key>` | `Handler` (the page key names the feature) |
| `GET /api/trace/<feature>` | `Feature { ReadDocuments, PathTail("/api/trace/") }` |
| `POST /api/save` | `Feature { EditDocuments, DocQuery("path") }` |
| `POST /api/restore` | `Handler` (paths in the body; `RestoreVersion`) |
| `POST /api/settle` | `Feature { MarkSettled, DocQuery("path") }` |
| `POST /api/settle-all` | `Feature { MarkSettled, Query("feature") }` |
| `POST /api/findings/status` | `Handler` (`TriageFindings`) |
| `GET /api/session/brief`, `/api/session/commands` | `Handler` (the session's feature, `JoinChat`) |
| `POST /api/attachments` | `Handler` (`AddressClaude` on the chat's feature) |
| `POST /api/summaries/rebuild`, `/api/summaries/release`, `/api/summaries/answer` | `Handler` (`EditDocuments` on the summary's feature: `overview/<feature>/..` is that feature, `plans/<slug>` through the plan table; an unknown id answers as a missing feature) |
| `POST /api/summaries/auto` | `SoloOnly` |
| every `/api/run/*` and `/api/pressure/*` route | `SoloOnly` |
| `GET /api/web-fetch` | `Open` |
| `POST /api/web-fetch` | `SoloOnly` |

`POST /api/save` stays a hosted route with its hash check; plan 2 re-routes its write through its
live document and keeps contract `role-table-enforced-on-routes` passing unchanged. There are no
POST or DELETE kickoff routes. Confirm each target parameter by reading the handler
(`req.query.get(..)`) before declaring `Query`, `DocQuery` or `RepoDocQuery`; when the handler
reads its target from the body, declare `Handler`. A route missing from this table gets `Handler`
and a line in your report. In solo mode `access` is never read; `role` keeps its meaning there.

## Hosted install

`routes::install_all` skips `pressure::install` and `run::install` when `ctx.is_hosted()`: their
routes are `SoloOnly`, and the run strip's poll thread and hooks have no use there. Every other
module installs as in solo. A test in `routes.rs` starts a hosted server with
`tests::support::serve_hosted(HostedConfig::for_tests(..))` and checks
`ctx.services().pressure_runs()` is `None`. Contract `hosted-installs-no-run-strip` proves the
run strip is neither published nor replayed on a repository with a run state, and
`hosted-summaries-auto-from-config` proves the scheduler follows `plan.summaries_auto` (both in
the plan; the gate worker's `hosted_gate_contracts.rs`, which your code must pass). `serve_hosted` is the gate worker's, written in the
same wave: write the test against its pinned signature and run it once the orchestrator reports
the gate worker's support has merged.

## Contracts this worker's code must pass

`permission-table-matches-section-02` (see the plan). Add a test in `routes.rs` that every route of
`all_routes()` whose path starts with `/api/run/` or `/api/pressure/` is `SoloOnly`, that
`POST /api/summaries/auto` and `POST /api/web-fetch` are `SoloOnly`, that `GET /api/at-commit`
uses `RepoDocQuery`, and that no route is `Open` except `/api/server`, `/api/me`, `/api/nickname`
and `GET /api/web-fetch`.

## Report

Every route whose declaration differs from the table, and why.

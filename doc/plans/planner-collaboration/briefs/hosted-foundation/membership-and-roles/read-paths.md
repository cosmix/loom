# membership-and-roles / read-paths — every read path filtered by membership

Read `../common.md` first (hosted-core is merged; check the pinned names against the tree and
record drift in loom memory). Section 02 "Who sees which features" is your contract: search,
cross-references, overviews, summaries and diffs never show text from a feature the person does not
belong to, and a link into such a feature shows the same page as a feature that does not exist.

The enforce and membership workers write in parallel with you; code against the surfaces pinned
in `common.md` "Membership interfaces": `ctx.access().visible(&person) -> Visible`
(`feature(&str)`, `doc(&Path)`, `target(&Target)`), `ctx.access().require(..)`,
`ctx.access().require_for_id(..)`, `hosted::access::enforce::denied_response(&AccessDenied)` (the
fixed 404/403 bodies), `membership::feature_flags` and `membership::orphans_for`. From
`enforce.md`: `chat::session_access(ctx, Some(session))` (a chat session's feature, plan and
starter) and `hosted::access::frames::filter_for(ctx, &Visible, person, msg)`. In solo mode
`req.person` is `None`: skip every filter and every check, so solo answers stay byte-identical.

## You own

The handlers (the `RouteSpec` declarations are hosted-core's) of every route declared
`RouteAccess::Handler` outside the membership routes, plus the list filters:

- `loom/src/plan_server/features.rs` (`/api/features`, below)
- `loom/src/plan_server/files/tree.rs`, `files/mod.rs` (`/api/tree` keeps visible feature
  directories, standalone plans and project-wide documents; also
  `pub(crate) fn current_tree_of(ctx: &PlanContext) -> Option<FileTree>`, the unfiltered tree from
  the text store and validation cache, `None` without a text store, which the enforce worker's
  `push::refresh_person` sends). `/api/diff/turn` and `/api/diff/head` are declared
  `Feature { ReadDocuments, DocQuery("path") }`, so the gate checks their `path` and
  `files/diff.rs` needs no edit
- `loom/src/plan_server/search/mod.rs` and `search/index.rs`: `SearchIndex::query` takes a
  `keep: &dyn Fn(&Path) -> bool` and drops chunks of documents it rejects before scoring, so
  counts and the cap of 50 never reveal them; solo passes a filter that keeps everything
- `loom/src/plan_server/concept/routes.rs` (resolve the page key's feature; an invisible feature
  answers exactly what an unknown page answers, 404 `not_found`), `concept/page.rs` (`PageContext`
  gains the reader's visibility, so `load_page` leaves out what the reader cannot see), and the
  cross-reference lists inside a visible page that point into an invisible feature
  (`implemented_by`, citations, `rests_on` links): drop them (`concept/links.rs`,
  `concept/body.rs`, only the filtering calls)
- `loom/src/plan_server/review/routes.rs`, `review/turn_routes.rs`, `review/compare.rs`: the
  `Handler` routes `/api/hashes` (visible documents only), `/api/open-questions`,
  `/api/implemented-by`, `/api/turn-sections` (the turn's paths decide: a session or turn the
  person cannot see answers exactly as an unknown session), `/api/compare` (takes `commit`; lists
  only visible changed documents), `/api/ref` (takes `name`; answers a commit and carries no
  feature text), and `/api/restore` (`RestoreVersion` on each path's target). The gate checks the
  rest: `/api/built` is `Feature { ReadDocuments, DocQuery("section") }`, and `/api/at-commit`
  takes a repository-relative `path` (`doc/product/planner-collaboration/index.md`) and is declared
  `Feature { ReadHistory, RepoDocQuery("path") }`; `DocQuery` paths are relative to `doc/` and
  never get a second `doc/` prefix.
- `loom/src/plan_server/trace/mod.rs`, `trace/status_route.rs` (`/api/findings/status`,
  `TriageFindings` on the ledger's feature)
- `loom/src/plan_server/summaries/routes.rs` (below); the rebuild facade
  (`summaries/rebuilds/**`) needs no edit, since its frames are filtered by the hub and the routes
  read what they need from `rebuilds.panel()`
- `loom/src/plan_server/guidance/brief_route.rs` and `commands/mod.rs` (`JoinChat` on the
  session's feature through `require_for_id`; an unknown session answers as a non-member; a
  session with no feature and no plan answers only its starter),
  `loom/src/plan_server/uploads/mod.rs` (`AddressClaude` on the running chat's target, as
  `Send` is checked)
- kickoff drafts, `loom/src/plan_server/chat/drafts.rs`, `chat/drafts/store.rs`,
  `chat/drafts/encode.rs` and `chat/drafts/handlers.rs` (`chat/drafts/delete.rs` needs no edit):
  the stored `Draft`
  gains `#[serde(default)] starter: Option<PersonId>`, which `create` fills from
  `ChatState::starter_person(session)` (the enforce worker's); write
  `pub(in crate::plan_server) fn starter_of(ctx: &PlanContext, session: &str) -> Option<PersonId>`
  in `chat/drafts.rs` (the enforce worker re-exports it from `chat/mod.rs`). `GET /api/kickoffs`
  and `GET /api/kickoffs/<id>` are `Handler`: each person sees only the kickoffs they started, and
  another person's draft answers as an unknown draft. There are no POST or DELETE kickoff
  routes. `chat/drafts.rs` is at 393 lines: move `routes()` into `chat/drafts/handlers.rs` first
  so the additions fit under 400.
- tests: `loom/src/plan_server/tests/hosted_reads.rs` (new) and its `mod` line in
  `loom/src/plan_server/tests/mod.rs`

Locate each handler with `loom map --outline` before editing; when a route's handler lives in a
file this list does not name, it is yours too, and you name it in your report. Never edit
`router.rs` or `chat/fetch_cmd.rs` (stage hosted-operation owns them in parallel).

## `/api/features`

Visible features only; standalone plans for everyone; moves only for visible paths. In hosted
mode each `FeatureView` carries `role`, `possibly_orphaned` and `may_take` from
`membership::feature_flags(ctx, person, &name)`, and the top-level `FeaturesView` carries
`orphans: Vec<String>` from `membership::orphans_for(ctx, person)` (possibly orphaned features the
person may take without being a member, names only). In solo mode the four fields are absent
(`#[serde(skip_serializing_if = "Option::is_none")]`), so solo's body is unchanged; the open
planner marks every card `owner`. The membership worker writes the zod schema and the fixture
`web/src/plan/api/fixtures/features-hosted.json`; add a test in `features.rs` that a hosted
answer serializes to that fixture's shape.

## Summaries (`summaries/routes.rs`)

- `GET /api/summaries/panel` answers the panel rewritten as the hub rewrites a `SummaryPanel`
  frame (`frames::filter_for`), so the route and the frame agree.
- A summary id maps to a target: `overview/<feature>/product` is `Feature(feature)`; every other
  id goes through `planning::summary::store::source_of(&project, id)` and `Target::of_doc` (a
  plan inside a feature is that feature; a standalone plan is `Target::Standalone`). An id with no
  source answers as a non-member.
- `rebuild` and `release` need `EditDocuments` on the target of every id in the body; `answer`
  needs it on every id of the open question (`rebuilds.panel().question` when its id matches).
- `POST /api/summaries/auto` is `SoloOnly` (hosted-core's declaration): hosted mode refuses it
  before the handler runs.

## Rules

- Filter before counting, ranking, truncating or hashing, so no number reveals a hidden feature.
- Never answer differently for "does not exist" and "exists but you are not a member": same status,
  same body, same headers. `tests/hosted_reads.rs` sends the same browser cookie on both
  requests (a handler response can set a cookie when none is sent) and asserts byte equality.
- Copy names out of `ctx.project()` and drop the guard before calling `ctx.access()`, which reads
  the records store (the knowledge records a deadlock risk from nested `ctx.project()` guards).

## Contracts this worker's code must pass

`non-member-reads-nothing` and `missing-and-forbidden-feature-look-alike` (see the plan). The
first calls every GET route with real parameters: `feature=alpha`,
`path=product/alpha/index.md`, `commit=<HEAD>` for `/api/compare` and `/api/at-commit` (with
`path=doc/product/alpha/index.md`), `name=` for `/api/ref`, `section=` for `/api/built`, alpha's
trace and concept keys, and `q=<alpha sentinel>`; an owner of alpha gets a non-error answer from
each. Tests run without Claude, so no real turn exists: for `/api/diff/turn` and
`/api/turn-sections` the contract asserts that the non-member's answer for a session of alpha is
byte-identical to the answer for a session id that does not exist, and asks no owner answer. In
`tests/hosted_reads.rs` repeat the owner half for every route you change, so a route that answers
400 for a missing parameter cannot pass for the wrong reason.

## Report

Each route you changed and how it filters; any route you found that returns feature text and was
not on this list.

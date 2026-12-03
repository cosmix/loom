# comments-reviews A1: reviews, settling and commits as the person

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` first, then the
plan's D15 to D17, then every `interface-drift:` memory; landed names win. Product contract:
`doc/product/planner-collaboration/section_06.md` (Reviews and approvals, Settling) and section
09's Commits. Knowledge: `architecture/planning-trace.md` (settle and settle commits). Load
`loom-rust`, `loom-git-workflow`.

You own `loom/src/plan_server/collab/reviews/**`, `loom/src/plan_server/collab/commits.rs` (and
`collab/commits/**` if it splits), `loom/src/plan_server/collab/mod.rs` (add `pub mod commits;`
only), `loom/src/plan_server/wire/reviews.rs`, `loom/src/plan_server/trace/{mod.rs,
settle_queue.rs, settle_commit.rs, settle_all.rs}` and `loom/src/plan_server/run/commit.rs`. C1
registers your module in `wire/mod.rs`, `wire/message.rs`, `frames.rs` and `routes.rs`; you expose
`collab::reviews::{routes() -> Vec<RouteSpec>, install(ctx)}` and `wire::reviews::ReviewsMessage`.

Solo settle, settle-all and the run dialog's commit behave exactly as today; their tests pass
unedited. CONTRIBUTING.md (isolated git config in tests: build each repository the way the tests of
`run/commit.rs` and `trace/settle_commit.rs` do, read them first; commands go through
`crate::git::user_git::user_git`) and CLAUDE.md (400 and 50 line limits) bind.

## Pinned shapes (W3 mirrors them in `web/src/plan/api/schema-reviews.ts`)

```rust
pub enum ReviewsMessage { Panel { feature: String, doc_path: String, panel: ReviewPanelView } }
pub struct ReviewPanelView { pub doc_key: String, pub doc_path: String,
    pub reviewers: Vec<ReviewerView>, pub open_threads: u32, pub settled: Option<SettledView> }
pub struct ReviewerView { pub person: PersonView, pub state: ReviewState, pub version: Option<String>,
    pub unrequested: bool, pub requested_by: Option<PersonView>, pub note: Option<String>,
    pub thread: Option<String>, pub at: Option<String>,
    pub withdrawn_reason: Option<WithdrawReason> }   // owner | cannot_comment, set when Withdrawn
pub struct ReviewCandidate { pub person: PersonView, pub role: FeatureRole }
pub struct SettledView { pub by: PersonView, pub at: String, pub version: String }
pub struct SettleSnapshotView { pub version: String, pub settled_by: PersonView, pub settled_at: String,
    pub reviewers: Vec<ReviewerView>, pub open_threads: u32 }
```

`ReviewState` serializes `requested|approved|stale|changes_requested|withdrawn`. The settle
preview route answers `{ reviewers: Vec<ReviewerView>, open_threads, warnings: Vec<String> }`.

## What to build

1. **Requests and answers** (`requests.rs`, `answers.rs`): request names one or more people whose
   effective role (`ctx.access().role_of_id`, group grants included) is commenter or more, never a
   viewer, with a note; withdraw by an owner; answers `approve` or `changes` (the latter with an
   optional thread id the browser created first) on the current version (`Versions::pin_current`
   of the document; for a plan, of the plan file). An answer without a request is allowed
   (`unrequested`). Withdraw a pending request when its reviewer's effective role drops to
   viewer, with reason `cannot_comment`, shown "withdrawn: can no longer comment" (section 02
   "Changing roles", section 06 "Withdrawing"). Install plan 1's role hook
   (`hosted::membership::on_change`): a `MembershipChange` for `RoleSubject::Person(id)` with
   `role` `Viewer` withdraws that person's open requests in the feature, unless a group grant still
   gives them commenter or more (recheck `role_of_id`); one for `RoleSubject::Group(_)` rechecks
   `role_of_id` for every reviewer with an open request in the feature and withdraws those now at
   viewer. A change of the person's groups at the provider fires no hook, so the panel builder and
   the answer route also recheck each open request's reviewer and withdraw one found at viewer
   (one write) before answering. Each change commits, pushes `Panel` through `push::to_members`
   and emits `CollabKind::Review`.
2. **States (D15)** (`state.rs`): `reviewer_states(requests, answers, changed_since, paths)` is
   pinned; production passes `Versions::changed_since`. The latest answer per reviewer decides; an approval is `Stale` when `changed_since` is
   true for any path; a plan's paths are the plan file plus
   `planning::briefs::bundle_files`. Never compare texts.
3. **Hosted settle (D16)** (`settle.rs`, `trace/settle_queue.rs`, `settle_commit.rs`,
   `settle_all.rs`, `trace/mod.rs`): in hosted mode `/api/settle` requires `MarkSettled` (owners);
   `GET /api/reviews/settle-preview?doc=` returns what the dialog shows. The settle order:
   `LiveDocs::write_now(path, BeforeSettle)`, the settle edit through `apply_as` as the person,
   `Versions::make(path, VersionKind::Settle { by, settled: true })`, the branch commit with the
   person as author, then `settle_snapshots` row under that version id (wiring check
   `collab::reviews::settle::` in `trace/`). `settle::snapshot(conn, feature, doc_key,
   changed_since, paths)` is pinned. `GET /api/reviews/snapshot?version=` returns
   `SettleSnapshotView` or 404. Settle-all in hosted mode settles each document the same way,
   owner only.
4. **Commit author (D17)** (`collab/commits.rs`): `CommitAuthor::of(person, host)` gives
   `Name <email>` with the email falling back to `<person id>@<host>`; names and emails with `<`,
   `>` or a newline are refused. `commit_as(root, paths, author, message) -> Result<String>`
   reuses `run/commit.rs`'s sequence with a new `author: Option<&str>` parameter passed as
   `--author` (solo passes `None`); `settle_commit.rs`'s `run_commit` passes `--author` the same
   way when the settle has a person (wiring check `--author` there). Never set `user.name`,
   `user.email` or the committer; hooks and signing run as today; never push.
5. **Commit changes**: `POST /api/feature/commit?feature=` with `{ paths, message }`, requiring
   `CommitChanges`, runs plan 2's `write_feature` first, then `commit_as` over the feature's
   changed documents with the run dialog's checks (`valid_paths`, `valid_message`), streaming the
   output to the caller as today's run commit does.
6. **Routes** (`collab/reviews/routes.rs`): the review rows of common.md's Routes table, with plan
   1's actions: request, withdraw and `GET /api/reviews/candidates?feature=&q=` `RequestReview`
   (candidates: plan 1's `people::suggest(q)` over everyone who has signed in, each with
   `role_of_id` on the feature, viewers included so the picker can grey them), answer (requested or not) `Approve`, settle,
   unsettle and settle all `MarkSettled`, GET and snapshot `ReadComments`, commit
   `CommitChanges`. Use plan 1's `serve_hosted_with`, `get_as`, `post_as` and `post_as_in` from
   `plan_server/tests/support.rs` in route tests.

## Tests

The stage's main agent writes `collab/reviews/contract_tests.rs`; declare it in `reviews/mod.rs`.
Add: a reviewer lowered to viewer has their request withdrawn with reason `cannot_comment`; a
reviewer whose own grant drops to viewer while a group grant keeps them commenter keeps their
request; lowering a group withdraws the requests of reviewers it alone made commenters; a viewer
cannot be requested; settle by an editor
refused; the settle sequence order (write, edit, version, commit, snapshot) observed through fakes;
`--author` with a fallback email; an author with a newline refused; solo settle commit unchanged
(no `--author`). Names `test_<action>_<condition>`.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib plan_server::collab::reviews::`,
`--lib plan_server::collab::commits::`, `--lib plan_server::trace::` and `--lib plan_server::run::`
pass; clippy clean.

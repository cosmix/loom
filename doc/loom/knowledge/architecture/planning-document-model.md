---
sources:
- loom/src/planning/mod.rs
- loom/src/planning/paths.rs
- loom/src/planning/checklist.rs
- loom/src/commands/plan/check.rs
---

# Planning Document Model

> Docs

## Module Map

`loom/src/planning/` (`mod.rs`) models a project's `doc/` tree for the planning app, the planning sessions and
`loom plan check`. Every rule below lives in one module and is pure unless the row says otherwise:

| Module | Owns |
| --- | --- |
| `kinds` | `DocKind` and `DocId` from a path alone; a vision is `vision_path(feature)` = `doc/product/<feature>/index.md` |
| `slug` | `plan_slug`, `plan_state`, `resolve_plans` (the winner per slug; strays and cross-home conflicts) |
| `discover` | no-follow walk of `doc/` (`DocTree`), bounded reads (`read_doc`, `read_doc_bytes`) |
| `sections`, `sections/metadata` | heading sections, GitHub anchors, line spans, hashes, plan metadata and stage spans |
| `paths` | `LockedSet`, `classify_write`, `check_relpath_syntax`, `symlink_component` |
| `watch`, `watch/pending` | polling `Watcher`, `Batch`, `OwnWrites` |
| `runtime` | per-project runtime directory: path computation, `LOOM_PLAN_STATE` provenance checks, and `create_runtime_dir` shared by the plan server and the summary CLI |
| `summary/` | the summary store: format, evaluation, seal, claims, engine; see [Summary Store](summary-store.md) |
| `vision`, `metaplan`, `implements`, `pressure`, `briefs`, `xref` | parsers over document text. `implements::parse` takes `section_NN#<anchor>` beside whole-section tokens (`ImplementsLine.anchors`, `whole`, `claims()`); `metaplan` reads each entry's `Covers:` line (`MetaplanEntry.covers`, `bad_covers`, `span_hash`); `briefs::bundle_files(project, plan_rel)` lists a plan's brief files from the loaded project (`briefs::plan_briefs` reads the disk for the run preflight) |
| `trace/`, `findings/` | the planning trace and the findings ledger; see [Planning Trace](planning-trace.md) |
| `problems`, `checklist`, `checklist/{items,offers}` | convention problems; the checklist |
| `refs` | the documents that depend on a document or heading, behind [`loom plan refs`](#loom-plan-check) |
| `project` | `Project::load` and `refresh`: tree, parsed documents, problems, checklist |

`loom/src/commands/plan/check.rs` is the CLI over `Project`. Contract tests: `loom/tests/planning_documents_contracts.rs`,
`planning_checklist_contracts.rs`, `planning_check_cli_contracts.rs`; each rule a contract names was mutation-checked
against its test, so a test going green under the mutated rule is a defect in the test.

## Kinds, Ids and Slugs

`classify(rel)` reads no file. A feature is a name (`[a-z0-9][a-z0-9-]*`, not `archive`, `briefs`, `plans` or `overview`; a bad name classifies as `other`) shared by `doc/product/<feature>/` and
`doc/plans/<feature>/`. `doc/product/<feature>/index.md` is the vision; `doc/product/<feature>/section_<digits>.md` a
product section; anything else under `doc/product/<feature>/` a product note; `doc/plans/<feature>/index.md` the feature's one metaplan (another `*metaplan*.md` there is an `Other` document, and follow-ups are entries under `## Follow-ups` in `index.md`); a `PLAN-` file in `doc/plans/<feature>/` or its `archive/` a feature plan;
`doc/plans/<feature>/briefs/<slug>/<file>` a brief. A `PLAN-` file in `doc/plans/` or `doc/plans/archive/` is a
standalone plan with briefs under `doc/plans/briefs/<slug>/`. A vision, section or metaplan at the top level
(an `index.md` directly under `doc/product` or `doc/plans`) raises `needs-feature`. `REVIEW-<plan slug>.md` directly in a plan home, its `archive/`, or the top of `doc/plans/` (where `fs::plan_review::generate` writes it) or `doc/plans/archive/` is a run
review ([run reviews](planner-feature-screens.md#run-reviews)); `doc/loom/knowledge/` is knowledge; the rest other.

`doc_id` is `product/<feature>/index`, `product/<feature>/section_NN`, `plan/<slug>` (the state is not part of the id,
so an id survives `loom run` renaming the file), else the path without `doc/`.

`DocKind` carries the owning feature (`Option<String>`; `None` for a top-level or standalone document). `slug::plan_feature` and `slug::plan_home` name a plan's feature and its home directory (`doc/plans/<feature>/` or `doc/plans/`, with a trailing `archive` removed); `PlanEntry.feature` is the winning copy's feature and `PlanEntry.conflicts` the copies in other homes. Any code that builds a brief-bundle or archive path takes the home from `plan_home` and never spells `doc/plans/briefs` or `doc/plans/archive` ([why](../mistakes/plan-server-delivery.md#moving-a-path-convention-left-hardcoded-homes-in-the-crate-2026-10-29)).

`plan_slug` strips at most one of `IN_PROGRESS-`, `DONE-`, `RETIRED-` (constants in `fs::plan_lifecycle`, imported, never
copied) and then requires `PLAN-` and a nonempty remainder. `plan_state`: `RETIRED-` is `Retired`; the archive
directory or `DONE-` is `Done`; `IN_PROGRESS-` is `Running`; else `Written`. `PlanState` orders
`Written < Running < Done < Retired`. `resolve_plans` keeps the most advanced copy per slug (ties: the smallest path);
a losing copy in the winner's home is a `stray` (`stray-plan-copy` problem), one in another home a conflict (`duplicate-plan-slug` problem). Everything referring to a plan goes through the
slug, so a link spelled `PLAN-foo.md` keeps working after the rename. The `RETIRED-` prefix marks an abandoned plan
under `<home>/archive/` (`doc/plans/archive/` or `doc/plans/<feature>/archive/`); a retired plan closes its metaplan entry and is read-only.

## Sections, Anchors and Hashes

`sections_of(text)` returns the preamble (lines before the first heading), one `HeadingSection` per ATX heading outside
a fence (`fence_mask`, shared with the knowledge splicer), each running to the next heading of the same or a shallower
level, and for plans the `<!-- loom METADATA -->` block plus one span per stage entry (extra addresses over the same
lines, not a re-partition). Setext headings are not recognised.

- Anchor = `github_slug(title)`: inline Markdown stripped, lowercased, only alphanumerics, space, `-`, `_` kept, each
  space becomes `-`; repeats get `-1`, `-2` in document order.
- `DocSections::find(anchor)`: `""` is the preamble, `loom-metadata` the metadata block, `stage:<id>` a stage entry,
  anything else the heading with that anchor. `loom-metadata` and `stage:` are reserved (app-only anchors): a heading
  slugged `loom-metadata` is never reachable, so an anchor's meaning does not change when a metadata block appears.
- `Span` lines are 0-based and end-exclusive. A text splits on `\n` with a final newline closing the last line, so N
  lines yield N and enclosing spans end at N.
- `normalized_hash`: `\r\n` and `\r` become `\n`, trailing spaces and tabs are dropped per line, whether the text ends
  with a newline is kept, then `source_graph::body_hash` (`sha256:<hex>`). A span's hash covers its lines joined with
  `\n` plus a final `\n`. The watcher, the summaries and `OwnWrites` all compare these hashes.

## Locked Set and Write Classification

`LockedSet::scan(root)` is recomputed from the current tree on every call; an error (including one from
`plan::inputs::collect_inputs`) must make the caller deny. The planning app's save route and the planning-session hook
ask the same `classify_write(locked, rel)`, which returns `DocArea`: `Locked(LockReason)`, `Knowledge`
(`doc/loom/knowledge/`, writable only through `loom knowledge`), `Summaries` (`doc/loom/summaries/`, only through
`loom plan summary seal`), `Doc`, or `OutsideDoc` (a `..` or root component, or nothing below `doc/`).

The locked set, by name and by reference:

- **By name** (locks a path whether or not it exists): `IN_PROGRESS-`, `DONE-` and `RETIRED-` plan spellings
  (`LockReason::PlanState`), anything under a plan home's `archive/` (`Archive`), a plan home's `REVIEW-*.md` (`RunReview`); a plan home is `doc/plans/` or `doc/plans/<feature>/`.
  Every comparison is made on the lowercased path (`fold`), so a plan file typed in lowercase is locked on a
  case-insensitive file system; folding only adds matches.
- **Brief-to-plan rule:** the briefs of a locked plan are locked (`BriefOfLockedPlan { slug }`): its bundle directory
  `<home>/briefs/<slug>/` by prefix, and every input `collect_inputs` lists for it. A `Written` plan and its briefs
  stay editable.
- `locked_paths()` feeds the spawn-time deny lists: it lists existing locked files outside the archive plus the
  `doc/plans/archive` directory itself, because the sandbox forbids a deny entry beneath another denied directory.
  `LockReason::PlanState` serialises through `serialize_with` (a newtype variant of a unit enum cannot be internally
  tagged): `{"reason":"plan_state","state":"running"}`.

`check_relpath_syntax(raw)` takes a request path relative to `doc/` and rejects an empty path, a leading `/`, a
backslash, a control character, more than 1024 bytes, an empty component and a `.` or `..` component; `symlink_component`
returns the first symlinked prefix of a path (lstat, no follow) and errors on a non-plain component.

## Discovery and Bounded Reads

`discover(root)` lists directories from a dirfd without following symlinks, because sessions can write `doc/`. It skips
dotfiles and editor temporaries and keeps a symlink only when it resolves to a regular file inside the canonical `doc/`
and outside `doc/loom/summaries` (`SUMMARIES`, defined once in `discover.rs`). Limits: depth 16, 20,000 entries,
`MAX_DOC_BYTES` = 8 MiB per document (`plan::inputs` shares the cap). `Project::load` surfaces a walk error as
`read_error` and `loom plan check` exits 2 on a load error. A public doc comment must not intra-doc-link the
`pub(crate)` `read_doc_bytes` (`cargo doc -D warnings` rejects it).

## Watcher and OwnWrites

`Watcher::poll` walks `doc/` (summary store included), compares each file's `(size, mtime_ns, inode)` with the previous
walk and hashes only differing files. The first successful walk returns `Batch { initial: true }` listing every file as
added. Differences accumulate in `Pending` and are delivered as one `Batch { added, changed, removed, renamed }` by the
first walk that finds nothing new; a removed file and an added file with the same hash pair as a rename. An unreadable
file gets an `unreadable:` sentinel hash and never pairs as a rename.

`OwnWrites` is shared with the summary engine: `register(rel, hash)` before a write, `unregister` when the write fails.
A registration is consumed by the first delivery that reports its path, and the check compares against the current
hash at delivery, so an own write is not reported while a later foreign edit is. `Watcher::spawn` returns
`Result<JoinHandle<()>>` (thread `loom-plan-watch`); a failed walk delivers nothing and leaves its message in the error
slot, which the next successful walk clears. `spawn` consumes the watcher, so a caller takes `error_slot()` first and
checks it, or failures go unseen.

## Runtime Directory

`runtime::runtime_paths_from(state, session, loom_dir, root)` computes paths without creating anything;
`runtime::create_runtime_dir` (pub, `loom/src/planning/runtime.rs`) creates the loom home and `<home>/plan/<key>` at 0700,
refusing symlinks, for both the plan server and `loom plan summary`. Outside a
planning session the directory is `<loom user dir>/plan/<project key>` (the user dir follows `LOOM_HOME`); the key is
`<sanitised root dir name>-<first 12 hex of sha256(canonical root)>`. `RuntimePaths` holds `lock`, `drafts`, `claims`,
`summaries.lock`, `summary-cost.jsonl` and `sessions` under it. Inside a session `LOOM_PLAN_STATE` names the directory
and must pass `check_state`: absolute, a real directory (not a symlink), owned by the current uid (`libc::getuid`;
`nix::unistd::getuid` needs a feature the tree does not enable), named exactly the key, a well-formed `LOOM_PLAN_SESSION`
(8 to 64 hex digits or dashes), and either a parent the caller cannot write (Seatbelt) or, under srt's private tmpfs over the
read-denied planning root, `drafts/`, `claims/` and `summaries.lock` mounted from another device than the state
directory (`runtime.rs::check_parent`). `server_runtime_paths` ignores `LOOM_PLAN_STATE` and returns its value so the caller can warn.

## Project View and Checklist

`Project::load(root)` discovers the tree, reads every Markdown document (bounded), parses vision, the metaplan,
`Implements:` lines, pressure records, cross-references and briefs, then derives problems and the checklist.
`Project::refresh(&Batch)` keeps a private text cache, re-reads only the batch paths plus documents the cache lacks, and
re-derives every field from the cached texts: a document's references depend on the whole tree (paths, slugs, other
documents' anchors), so a refreshed view equals a fresh `load` only if everything is re-derived. The cost is `doc/`
text held in memory.

`build_checklist(&DocTree, &ParsedDocs)` is a pure function. Six `Step`s (vision, product spec, metaplan, plans,
pressure test, run) carry a `StepMark` (`Done`, `Gap`, `Active`, `Optional`); `CurrentStep` is the earliest
gap, `Ready`, or `ReadyAllDone`. Rules the contracts pin:

- The vision's Specification sections table decides which sections are expected, in table order (the first missing
  section in that order is the gap). A table with header and delimiter but no body rows is a vision with no product spec
  (`Ok(vec![])`); body rows none of which is numbered are `NoNumberedRows` and raise `vision-table-unreadable`, so no
  offer guesses from an unreadable table.
- `ParsedDocs.sections_written` lists product sections holding a non-whitespace character; an unreadable file with size
  above zero counts as written, so no offer invites overwriting it.
- A metaplan entry is a level-2 heading naming a backticked plan file, in any lifecycle spelling (resolved by slug). A
  numbered entry heading without a plan file is a `metaplan-entry-without-plan` problem unless it says `no plan file`;
  an unnumbered level-2 heading is prose. Entries without a plan file are left out of step marks, items and
  `WritePlan` offers.
- Pressure-tested status never makes step 5 a gap (`ItemStatus::Untested`); offers exist per feature: `StartVision`, `FixVisionTable`, `WriteSection`, `AddSectionToVision`, `StartMetaplan`, `WritePlan`, `PressureTest`, `DraftAllSections`, `DraftAllPlans`, `PlanFollowUps` (the one offer of a finished feature, `CurrentStep::ReadyAllDone`) and `MoveIntoFeature` for a misplaced top-level document (`checklist/offers.rs`).

Problem codes (`problems.rs`): `bad-feature-name`, `broken-reference`, `broken-brief-reference`, `doc-missing`, `duplicate-plan-slug`,
`implements-anchor-missing`, `implements-broken`, `implements-duplicate`, `implements-missing`, `metaplan-entry-foreign-plan`,
`metaplan-entry-without-plan`, `missing-title`, `needs-feature`, `stage-line-unknown`, `stray-plan-copy`, `unlisted-section`,
`vision-table-unreadable`, and the trace codes `covers-bad-token`, `covers-anchor-missing`, `settled-bad`, `settled-duplicate`,
`findings-bad-entry`, `findings-duplicate-id`, `findings-bad-status`, `findings-old-format`, `findings-unknown-group` and `findings-unknown-resolves` (`problems/trace.rs`, `trace::collect`; each feature's `trace.problems` is appended by `problems::collect`, and the trace build leaves locked documents out). A locked document reports none; a stray copy is reported wherever it is.

Edge links between the documents are heading-level: an anchored `Implements:` token, a `Covers:` line and a finding's `Where:` on a spec section name headings. The concept page's `ImplementsView` (`SectionLink`) and `implemented_by` stay section-level, so a plan that implements one heading of a section links the whole section there; the heading-level edges are in the trace.
Cross-reference extraction masks fenced code (`fence_mask`).

## `loom plan check`

Prints the checklist and problems from `Project::load` of the git toplevel. Exit codes: 0 with no problem, 1 with any
problem, 2 on an error that prevents checking (no current directory, not inside a git repository, `Project::load`
failure). `--json` prints one pretty object `{schema: 1, root, checklist, problems}` pinned by
`loom/tests/fixtures/planning/check_schema.json`; human output passes every field through `inline_safe` (backticks
become U+02CB). Plans without an `Implements:` line raise `implements-missing`, so the command exits 1 on a tree that has
such plans; tests assert the JSON, not the exit code, for this repository's own `doc/`. `loom plan verify` resolves a
retired plan's brief bundle through `plan::inputs::bundle_dir`, which strips `RETIRED-` too.

### `loom plan refs <path>[#<anchor>] [--json]`

Read-only list of what depends on a planning document or heading (`planning/refs.rs::dependents`, `commands/plan/refs.rs`):
Markdown links and docs-root path tokens (`link`), metaplan `Covers:` lines, `Implements:` and
`Implements (stage:<id>):` lines, and the document's stub (a section's vision row, a plan's metaplan entry). A findings
ledger's `About:` lines are left out. An anchored query lists a reference that names no anchor, the same anchor, or a
heading whose span contains or lies inside the queried one. A link naming a heading that no longer exists resolves to
no target, so renames and removals are `loom plan check`'s case. Exit 0 when the target exists; exit 2 with one stderr
line and empty stdout for a non-document, an unknown heading, no git repository, a plan slug with several copies, or
documents sharing a `DocId`. `DocId` is not unique per path (sections numbered `1` and `01` share one,
`kinds.rs::doc_id`), so anything matching `Reference.target` by id alone merges their dependents. Path-token anchors
come from `xref::token_anchors`, which shares link stripping and the token-start test with `references()`; a separate
raw-line scan picks up anchors from link labels, absolute destinations and longer paths.

## Planning Session Guidance

What a planning session is told: the `loom-plan` plugin, the brief, the opening message and the model pair. Rendered per session by `planning::guidance` (`loom/src/planning/guidance/`), installed into the chat bridge by `plan_server::guidance` (`loom/src/plan_server/guidance/`).

## Layout and one-source rules

`plan-plugin/` at the repository root holds `.claude-plugin/plugin.json` (name `loom-plan`), `skills/` (`brainstorming`, `vision`, `section`, `metaplan`, `plan`, `refine`, `kickoff`, `knowledge`, `summaries`, `findings`, `sort-findings`) and `agents/` (`summary.md`, `overview.md`). The `findings` skill drives a chat started from a findings chip and `sort-findings` the background sort ([planner findings](planner-findings-selection-and-import.md#the-findings-chat)). It is embedded as `PLAN_PLUGIN` by `loom/build/assets.rs` beside `CLAUDE_COMMANDS` and the skills; the walker admits the `.claude-plugin` dot-directory only under that root. `install_all` never installs it: a session gets it only through the per-session copy below (see "Loom Assets Outside ~/.claude Need a Plugin" in [guidance-channels-and-plugin-scope](../conventions/guidance-channels-and-plugin-scope.md)).

- The two pressure commands have no second copy: `plan-plugin/` has no `commands/`, and `plugin.rs` renders `commands/pressure.md` and `commands/address.md` from `CLAUDE_COMMANDS` (`pressure.md`, `address.md`). Both carry the sentence forbidding edits to the plan's `## Pressure tests` section.
- The `knowledge` skill quotes `commands/distill.md`'s routing list; `knowledge_skill_preserves_every_distill_routing_line` (`planning/guidance/tests.rs`) takes distill.md lines 14-19 by position, so a change to that list is a change to the skill. The skill states ``Do not run `loom memory pending` or `loom memory resolve`.`` because the user's message names what to record, and writes only through `loom knowledge update`, `replace-section` or `annotate`.

## Per-kind render table

`render_session_guidance(kind, project, runtime, session_dir, models)` checks `StartBlocks::current` first (a present `config-block.json` refuses the start with `start blocked: <reason>`, an unreadable one fails closed), then writes `<session dir>/plugin/` and `<session dir>/brief.md`. `preflight` refuses a destination that already exists; `write_new` uses `create_new`, mode 0600 and `O_NOFOLLOW`, directories 0700. Each launch gets a fresh session directory, so a partial write is safe only for that reason.

| Kind | Plugin content | Brief | Model and effort |
| --- | --- | --- | --- |
| `Authoring` | manifest, every skill but `sort-findings`, both agents with `model:` and `effort:` rewritten | `common_brief.md` + `## Starting point` + project state | spec or plan pair by `step_class` |
| `Summary` | manifest, `skills/summaries/*` only, both agents rewritten | `summary_brief.md` | the overview pair |
| `FindingsSort` | manifest, `skills/sort-findings/*` only | the batch, groups, plans and result path (`guidance/sort.rs`) | the summary session pair |
| `Pressure` | manifest, `commands/pressure.md`, `commands/address.md` | the caller's `brief` | the caller's `model`, `effort` |

`rewrite_agent` demands exactly one `model:` and one `effort:` line in the frontmatter and fails otherwise. The summary agent takes the document pair, the overview agent the overview pair. The launch passes `--model`, `--effort`, `--plugin-dir` and `--append-system-prompt-file` (`plan_session/launch/script.rs`); the opening message rides the bridge, not argv (`opening_on_argv: false`).

## `[plan]` authoring keys and step classes

`plan.spec_authoring_model|effort` and `plan.plan_authoring_model|effort` (defaults in [model-and-effort-config](../conventions/model-and-effort-config.md)) resolve per key, project tier then user tier then default (`GuidanceModels::resolve`). `step_class` (`start.rs`) maps a start to `Spec` or `Plan`: vision, vision-table, add-section, write-section and review offers, a refine of a path under `doc/product` and the knowledge and no-step starts are `Spec`; metaplan, write-plan, add-plan, new-round offers and a refine of any other path are `Plan`; a `Message` start is `Plan` only when its first attachment lies under `doc/plans`.

## The brief's starting-point block

`brief.rs::starting_point` is derived from the rendered opening message: label (`loom plan:` and a `step` prefix stripped), target line, and the skill named by `Load the skill <skill>,`. `AuthoringStart` (`planning/guidance/start.rs`) has four variants, `Kickoff`, `Offer`, `Refine` and `Message`; a start needs an offer or typed text (`plan_server/chat/dispatch.rs`), and the block always reads the skill line. A `Message` start renders `Step: any, Refine.` and `Skill: loom-plan:refine.` with no `Target:` line, because it carries attachment paths and `opening_message` returns an empty string for it (the caller supplies the user's text). `project_state` then lists vision (`absent` or counts), metaplans, plan counts by state and the locked plan files (`IN_PROGRESS-PLAN-`, `DONE-PLAN-`, `RETIRED-PLAN-`). `common_brief.md` copies the seven-bullet conventions section of the product spec verbatim, heading and introduction included.

## Questions and background work in the brief

Every subagent the session spawns runs in the background, and so does a shell started with `run_in_background`. An agent reports with an `<agent-message>` hand-back and a `<task-notification>`, a shell with a `<task-notification>`; each opens a turn that is not the user's reply. `common_brief.md` has a section "Questions and background work" for this: ask a question last in a reply and end the turn; in a hand-back or notification turn do only what it calls for and never ask a waiting question again or call it unanswered; when the user's reply skips a waiting question, answer what they wrote and name the skipped one at most once. The bridge does not confirm a delivery with such a prompt unless its text equals the pasted message ([Delivery](planning-session-bridge.md#delivery), [the mistake](../mistakes/planner-ui-repair.md#a-question-was-reported-unanswered-after-a-background-turn)).

## The turn-end duty

An authoring turn that edited documents ends with `loom plan check` and nothing more (`common_brief.md` "The turn-end duty"); the `vision`, `section`, `refine` and `plan` skills repeat "Do not rebuild summaries at the end of the turn". The summaries a turn made out of date are rebuilt by the server's background scheduler once their inputs have stayed unchanged for `QUIET_PERIOD` (5 minutes, counted from the turn's end for edits made inside a turn), or at once on the user's Rebuild press ([Summary Store](summary-store.md#rebuilds-and-cost)). The authoring plugin still ships `agents/summary.md` and `agents/overview.md` (pinned by `tests/planning_guidance_contracts.rs` `authoring_plugin_carries_skills_and_agents_only`) for the one rebuild a chat makes itself: a summary sentence that misstates a right document, rebuilt through `loom plan summary brief --note` and `seal` (product spec section 10, "When the summary is wrong"). `Bash(loom plan summary *)` is pre-allowed for the Open and Team scopes for that path and for status checks (`plan_session/sandbox/permissions.rs`).

Three other duties live in the same brief and are guidance only, pinned by contract tests
(the ending and exploration contracts under `loom/src/planning/guidance/`):

- **Dependents check.** A turn that changes what a document decides runs `loom plan refs`, searches the feature's
  documents for plain-text mentions, and reports `Checked <n> documents; changed: ...; conflicts recorded: ...`. A
  conflict in a document the session may not edit (locked or outside the write scope) is recorded under
  `## Open questions` of one it may; the `refine` skill applies the same rule.
- **Ending the chat.** The chat ends when the user's request is done: no item is parked under `## Open questions` on
  the agent's judgment, and no "anything else?" turn. The bridge's agent-end path has no part in this
  ([Interrupt, end, teardown](planning-session-bridge.md#interrupt-end-teardown)).
- **Finding out how the code works.** Targets come from `loom knowledge context --query` and `loom map`; past one
  lookup or ranged read, `Explore` subagents answer concrete questions (haiku to locate, sonnet to read behaviour,
  `effort: medium`, `high` only to trace concurrency or a state machine) and the session opens only the cited ranges. `loom-plan:plan` and the `loom-plan-writer` skill state
  the same rule.

## Server installation and brief route

`plan_server::routes` installs `guidance::routes()`; `chat::install` calls `guidance::provider(ctx)`, which loads `GuidanceModels` once (defaults with a warning on error), builds one `PlanGuidance`, sets it with `ctx.services().set_guidance` and returns it for `ChatState.guidance`, so the bridge and the `GET /api/session/brief?session=<id>` route (viewer role) share one map of rendered `SessionBriefView`s. An unknown or missing session answers 404 `unknown_session`. Only `Authoring` starts reach `render_session_guidance` through `PlanGuidance::authoring`; the summary and pressure kinds are rendered by plans 10 and 11 (see [planning-guidance-follow-ups](../concerns/planner-follow-ups-followups.md#planning-guidance-follow-ups)).

## One Pipeline, Two Drivers

`loom::pressure` (`loom/src/pressure/`) is the one pipeline behind `loom pressure` and the planning server's pressure run. `run_pipeline(driver, &PipelineInput)` (`mod.rs`) walks `plan_steps` (`steps.rs`: `Step::{DeleteReport, Pressure{claude, codex, agy}, Address, Record}`; `Step::Pressure` runs Claude `/pressure` beside the optional Codex `$pressure` and the optional agy review) and calls a `PressureDriver` for each: `delete_report`, `run_pressure`, `run_address`, `address_skipped`. A `StepVerdict::Stop` deletes the report, writes no record and returns `PipelineOutcome::Stopped`. A step `Err` deletes the report and returns the error. `rounds >= 1` is asserted in `run_pipeline`.

`PipelineInput.codex` (from `CodexAvailability`, `availability.rs`) and `PipelineInput.agy` (the agy lane and `agy_plan_visible`, which refuses a plan that resolves outside the repository) choose the reviewers. Both false gives a Claude-only step list: report deletion and `/pressure` per round, no `Address`. Each round deletes both reports (`codex_report_path` and `agy_report_path`, `agy-<plan file name>` beside the plan) first; the agy report is written by loom from a `Success` answer with text, and agy writes no file. `Address` is present when either reviewer runs. At `Step::Address`, `run_step` runs `/address` only when `review_present(report)` holds (a regular file with a non-whitespace byte, read in chunks); otherwise it notes the round in `missing_rounds` and calls `address_skipped`. `review_present` is the one test of whether a reviewer wrote a review (for either report), used by `run_step`, the terminal's report line and the app's `classify`. A driver that waits on a completion marker must never start a session whose command can stop without writing it.

| Driver | Where | Runs steps as |
| --- | --- | --- |
| `TerminalDriver` | `commands/pressure/terminal.rs` (+ `spawn.rs`, `paths.rs`, `mod.rs::execute`) | foreground `claude` on the TTY with a marker file watched for completion; Codex in the background with a spinner |
| app driver | `plan_server/pressure/` (`driver.rs`, `driver/step.rs`, `driver/reviewers.rs`, `codex.rs`, `agy.rs`) | a pressure session through the planning bridge per Claude step; `codex exec` and the agy half (`AgyHalf`, a read-only agy print run) beside the `/pressure` session |

Both drivers stop an agy review through its `PrintStop`: a Stop or a failed or stopped Claude or Codex round stops the agy run and waits, and `AgyHalf::start` checks the stop flag after registering the handle and before spawning. The wire carries `PressureStepKind::Agy`, an agy status on the step view, agy slots in `PressureSlots`, `agy_missing`/`agy_models`/`agy_efforts` in `PressureOptions` and `agy: bool` on the run view; a non-Native lane settles the agy slots to defaults (`options::settle_agy_slots`) instead of failing.

The app offers a pressure test without Codex: `PressureOptions.codex_missing` carries the reason, `PressureRunView.codex` (fixed when the run is accepted) tells the browser whether a round has Codex and address stops, and a skipped address step has `StepState::Skipped`. The app's `address_skipped` publishes the skipped row and returns the stop verdict when a Stop is already accepted, so a Stop is honoured up to the record.

`marker_command` (`instruction.rs`) renders `touch -- <marker>` for the instruction and for both grants: the terminal's `--settings` hook and the app's exact `Bash(...)` allow rule (`plan_session/sandbox/permissions.rs`). The app's guard matches file tools only and never allows.

Everything shared lives in `loom/src/pressure/`: `models.rs` (`PressureModels::resolve`, `resolve_for`, `project_pressure_config`, `resolve_rounds`), `paths.rs` (`resolve_plan_path`, `codex_report_path`), `availability.rs`, `codex_run.rs` (`CodexRun`, `spawn_codex_with_fallback`, `unavailable_line`, `codex_args`), `instruction.rs`, `record.rs`. `commands/pressure/` keeps the terminal-specific half. The terminal resolves rounds with `resolve_rounds` (flag, then `[pressure] rounds`, default 1) while `plan_server/pressure/options.rs` defaults the dialog to a fixed 1 and validates 1..=10 (see [runtime-and-session-safety](../concerns/runtime-and-session-safety.md#pressure-backlog)).

## The Record

The pressure pipeline renders a `RecordLine` (date, model names, rounds, missing-review rounds, `codex`, `agy`, the agy ids per round), then calls `record::append_record` before deleting the final report. An empty Codex model renders as `unknown`. A Claude-only run renders `Claude <model>; <n> round(s), Claude review only (Codex not installed)`, also when only the Codex skill is missing; a run with skipped rounds renders `Codex review missing in round <list>` in place of `review addressed`. A run with agy appends `, Agy <model>-<effort>` and names `Agy review missing in round <list>` the same way; with neither reviewer the Claude-only line is unchanged. Readers of the section parse the dated list item only.

`append_to_text` preserves CRLF, places a record inside an existing unfenced `## Pressure tests` section before the next heading, or appends a new section. It uses the parsed metadata boundary, with a nonfenced marker fallback. The public text renderer preserves those placement rules.

File publication takes the stable per-plan lock also used by amendment and plan-server save. It reads a retained no-follow regular file with an 8 MiB cap and stages a synced sibling candidate. To avoid overwriting a noncooperating edit, it writes once with `O_APPEND` only if the renderer result extends the snapshot. An interior insertion, unsupported file mode or other unsafe case is refused before publication. The path and contents are checked again after writing; a conflict can leave a suffix or partial fragment and is reported for inspection, without destructive rollback.

## The Codex Half

The agy half has no model fallback chain and no configuration guard: its run is read-only, so it cannot change session configuration ([agy worker lane](agy-worker-lane.md)). `codex_model_candidates` orders the fallback chain (see [model-and-effort-config](../conventions/model-and-effort-config.md)); `unavailable_line` in `codex_run.rs` is the only judge of "model unavailable". The app's `CodexHalf` (`plan_server/pressure/codex.rs`) snapshots session configuration before Codex starts (`config_guard::snapshot`), records the Codex `ProcessIdentity` (pid plus start time) in the session record again after each fallback attempt, and compares snapshots after the step. A change ends the run with a reason starting `Codex changed session configuration` and writes a `StartBlocks` entry; a Codex still alive after `codex_exit_grace` (10 s) writes the block `Codex did not exit; session configuration cannot be checked`.

`config_guard` fingerprints regular files by SHA-256 through no-follow reads; symlinks by `readlinkat` target plus what an in-repo target serves (file digest, special kind, or the directory's tree), dangling/loop/outside links by target only; FIFOs, sockets and devices by kind, never followed. One Walker-owned work stack with `MAX_ENTRIES = 100_000` and `MAX_PATH_BYTES = 4096` fails closed past either, and past a work budget of `10 x MAX_ENTRIES`: the walker caches each real listing, kind, link target, resolution and digest per snapshot and charges every lookup its component count against that budget, so re-walks through nested up-links re-resolve nothing and the cost stays platform-independent (a portable open costs one `openat` per component); a real-directory `.claude/worktrees/` (Claude Code's own checkouts) is skipped. A link resolving to the repo root, `.git` or `.loom` is refused.

## Stop, Grace And Recovery

Stop and the holder-away grace go through the shared `driver/live.rs` state (each lock held for one short step). Stop terminates the current Claude session and Codex (SIGTERM, wait at most the exit grace, then the block above) and writes no record. Start-up recovery (`recover.rs`) tears a live pressure session down, terminates a recorded Codex only when its start time verifies against the stored identity (missing evidence never destroys), deletes that run's Codex report and names the run on the terminal. `PressureRunning` (`options.rs`) is the availability flag: set for the whole accepted run, cleared on every end; the ended `pressure_run` frame is published before it clears, so the dialog also refetches on `PlanMessage::PressureOptionsChanged` (sent after the clear and after a successful confirm-config).

Routes (`pressure/routes.rs`): `GET /api/pressure/options` Viewer; `POST /start` and `POST /confirm-config` `Role::HolderOrTake` (after a restart nobody holds authoring, and a persisted Codex block must stay confirmable); `POST /stop` Holder.

## Teammates

Claude Code 2.1.312 writes an in-process teammate's transcript where it writes a subagent's (`<transcript dir>/<session>/subagents/agent-<id>.jsonl`, `agent-<id>.meta.json` with `taskKind: in_process_teammate`). `teammates.rs` registers each with the bridge's `add_token_transcript`; usage is keyed by message id, so a file the bridge also tails is not counted twice. The settings key `teammateMode` is real in 2.1.312; whether a `--settings` file beats the user's own value is unobserved, and the driver's tmux pane check is the runtime guard. Revisit if Claude Code moves the files or drops `taskKind`.

## Terminal Driver Behaviour

`TerminalDriver` keeps `loom pressure`'s output as it was before the pipeline moved: a `Stopped` outcome is `Ok(())` with no completion lines, and stop reasons come from the terminal exit helpers (`spawn.rs::should_stop`, `claude_should_stop`). Codex fallback notes print after the foreground Claude session exits. `execute` resolves rounds with `resolve_rounds` and `render_dry_run` prints the planned steps from `plan_steps`. A Codex attempt leads its own process group, so the terminal's SIGINT never reaches it. `retire_on_signal` holds a `CodexRetirement` (`pressure/codex_run/retirement.rs`) that signals every run started through it on a termination signal; the process exits 130 and refuses any further fallback or run. A SIGKILL of `loom` runs no handler and still leaves Codex running. A finished worker leaves no group to signal, and a group is dropped once `killpg(group, 0)` finds it empty, which narrows and does not close the window for a recycled group id; a straggler that outlives its worker is not killed by a later cancel.

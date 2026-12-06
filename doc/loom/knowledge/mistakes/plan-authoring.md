# Plan Authoring

>

## Web stages left the embedded bundle stale

**What happened:** In the planner-ui-redesign plan only design-foundation rebuilt and committed web/dist. kickoff-session, feature-ui and document-ui changed web/src but did not commit a rebuilt dist. The installed binary therefore served the old frontend against the new plan-server API, so the planner looked unchanged and broke in many places.
**Why:** web/dist is committed and embedded at compile time (architecture/web-dashboard.md). The later stages' files globs did not include web/dist, and the plan rebuilt it only for integration-verify review fixes.
**Prevention:** Any plan whose stages change web/src either lists web/dist in each such stage's files and requires a rebuild-and-commit (with an acceptance check that dist matches src), or has a final stage that always rebuilds and commits web/dist.
**Fix:** Run bun run build in web/, commit web/dist, then reinstall the binary with dev-install.sh.

**Recurrence:** Commit 31561332 added the `disposition` issue field to the wire and to `web/src/api/schema.ts` without rebuilding `web/dist`. The schema objects are strict, so the old bundle rejected every frame with stage history and the dashboard header read "connection error". A schema or wire change needs the rebuild in the same commit.

## A Plan Handed Its Distill Stage a Side Document

**What happened:** a plan's knowledge-distill stage was told to update a brainstorming report outside doc/loom/knowledge, and the plan's overview pointed at that report for its reasoning instead of carrying it.

**Why:** the report was the working record of the discussion, so the plan author treated it as a live dependency of the plan.

**Prevention:** a distill stage only distills memories into loom knowledge, plus its usual user docs. A plan is self-contained: decisions and evidence that matter go in the plan text, and it never names a discussion document as an input or a deliverable.

**Fix:** the plan's reasoning moved into the plan, and the distill stage's task and files entry for the report were removed.

## A Pressure Teammate Held Its Report For A Side Check

**What happened:** during a pressure test of a plan, one teammate of six kept its final report back until an optional hook-suite run finished, and that run took far longer than its 3-minute estimate. The lead waited about 29 minutes without checking on it, then told the operator the wait was 8 minutes, a figure taken from the last message it had seen and not from the clock. Separately, long reports sent through an idle notification arrived cut off.

**Why:** the brief set no deadline and did not say that findings come before optional checks. An idle teammate with a background job looks like running work, and the lead treated silence as progress.

**Prevention:** a team brief says to report first and follow up on long checks, and to send a final report as several SendMessage messages, because the `result` field of an idle notification is truncated. The lead checks a quiet teammate's transcript as soon as its own estimate has passed, and states durations from `date`, never from the last message seen.

**Fix:** the lead told the teammate to send its report with that check marked pending.

## Re-validating review findings a prior round already folded in

**What happened:** An /address pass on a second pressure review began re-validating all nine findings, though most repeated the earlier round; the operator had to steer it.
**Why:** The pass read the review as new input and did not diff it against the plan first.
**Prevention:** For a later review round, first compare each finding with the current plan, then validate only the residual each finding adds.
**Fix:** Triage against the plan, keep the amendment text that is new, and report the rest as already addressed.

## A startup step scaled with one file's line length

**What happened:** `loom plan` printed nothing for about 44 s. One untracked 467 KB single-line JSON file under `doc/` took 41.85 s in `chunk_sections`, inside `SearchIndex::build`, which ran before the server announced its URL.

**Why:** `references_in_line` recounted the line's backticks for every candidate sentence end in every span, so cost grew with the square of line length. The announce came after every load step, so any slow step delayed the URL.

**Prevention:** Print the URL as soon as the port is bound, and treat input from the document tree as unbounded when writing per-line scans.

**Fix:** `plan_server/loading.rs` runs the load on its own thread. `sentence_ends` in `fs/knowledge/chunker/references.rs` computes sentence ends once per line.

## A plan rebuilt its bundle after the final review round

**What happened:** the planner-issue-fixes plan told integration-verify to rebuild and commit web/dist after its final loom-code-reviewer round. The pressure test caught it before the run.

**Why:** the review gate records each round's change fingerprint and refuses completion when the tree differs (verify/review/gate.rs, covers_review); only *.md prose is exempt, so a rebuilt bundle makes the final round stale.

**Prevention:** a stage that commits a rebuilt web/dist rebuilds it before its final review round, and any fix after that round means a rebuild and another round. A web stage that only builds dist to shoot screens restores it (git restore, git clean -fdq -- web/dist, then an empty git status --untracked-files=all web/dist) before its final round.

**Fix:** the plan's integration-verify order became gate, build, journeys, screens, issue walk, dist rebuild, review, commits.

## A plan declared files repository-relative under a working_dir

**What happened:** PLAN-planner-issue-fixes gave its stages `working_dir: loom` or `web` and declared `files` and the worker tables repository-relative (`loom/src/...`, `web/src/...`), with a note saying so. Retrieval (`context/rank_source/paths.rs::join_working_dir`) and the plan lints (`v2_lints/mod.rs::stage_touches_dir`) join each `files` entry to `working_dir`, so they read `web/web/src/...` and `loom/loom/src/...`. `loom plan verify` raised no error, and the worker-table lint passed only because table and `files` shared the wrong base. A pressure review caught it.

**Why:** older plans in `doc/plans/DONE-*` used repository-relative `files` under a `working_dir`, and the author copied that form.

**Prevention:** every YAML path in a stage with a `working_dir` is relative to it, `files` and the worker table's Files owned cells included; a file outside the package takes `../`. Only briefs, Brief path cells and prose stay repository-relative.

**Fix:** the plan's `files` and worker tables were rewritten to the working_dir base before any run.

## A plan changed behaviour that unlisted frozen tests pin

**What happened:** the planner-review-fixes plan allowed one planned edit of a frozen test. Its own decisions broke six more: a spine test reading the raw vision body, a concept contract pinning passage hrefs to `/files/`, the header test asserting a link named "Home", a chat contract finding the changed-since trigger by role button, the summaries contract asserting quota meters on `SummaryPanel`, and the fold label "Used 3 tools · edited 2 files". It also added a field to `Attachment` without counting the frozen struct literals. The pressure test caught all of them before the run.

**Why:** the author listed frozen contracts from memory of what each one is about, not by reading the assertions that each changed route, name, label or struct appears in.

**Prevention:** for every behaviour a plan changes (route, accessible name, label text, component output, struct field), run rg for that literal over the frozen test files: web contract files, Rust contract_tests modules and the tests/ contract targets with their support directories. Then either keep the frozen behaviour or list the edit, file and owner in a "Planned edits of frozen tests" table. For a new struct field, also run rg for its literal sites ("TypeName {") and give every site to one worker.

**Fix:** the plan kept the Home tab, the button trigger and the whole `SummaryPanel`, and listed the remaining edits in common.md "Planned edits of frozen tests".

## Frozen contracts specced against preconditions nobody checked

**What happened:** A pressure test of PLAN-fewer-disputes found four frozen contracts that no correct implementation could pass: a PUBLIC SURFACE rule (ZeroTests gives Error) contradicting its Decision and its own contract; a lint contract whose plan texts failed `plan::schema::validate`, so the lint never ran; move fixtures with no `Cargo.toml`, so `collection::rust::chain_problems` found no package; a reviewer-brief fixture whose worktree was not `.worktrees/<id>` on branch `loom/<id>`, which `stage_worktree_and_target` requires.
**Why:** Each scenario was written from the behaviour wanted, not from the preconditions of the function it calls.
**Prevention:** For every contract, read the called function's early returns and name each precondition in the scenario (manifest, layout, validation, preamble). Diff each PUBLIC SURFACE rule against the Decision and the contract scenario that test it. A contract plan text must itself pass `loom plan verify`.
**Fix:** The plan's PUBLIC SURFACE now states each fixture precondition, and the scenarios were rewritten to satisfy them.

## The Leaf Rule Forced Definition-Shaped Wiring Checks on Stages Whose Consumer Came Later

**What happened:** Over 31 days to 2026-11-07, six disputes came from `wiring` patterns such as `fn run_gate` that match only a definition. A stage that adds a unit whose consumer arrives in a later stage, or outside the plan, has nothing to wire. The cross-stage wiring-coverage warning (and the leaf rule in `version: 1`) still asked for a check, so under `--strict` the author invented one that matched the declaration. It passed while the unit had no caller, and completion's definition-site rule then rejected it.

**Why:** the only way to satisfy the coverage rule was to write a `wiring` entry, and the cheapest entry to write is the definition line. `reachable` was the right proof but doctrine did not prefer it.

**Prevention:** declare `consumer_deferred: "<reason>"` on a stage whose units have no consumer in the plan; prove reach with `reachable`; `loom plan verify` rejects a definition-shaped pattern (`v2_lints/wiring_definition.rs`). Never invent a check to satisfy a coverage warning: a check that cannot fail is a defect (see [tests-that-cannot-fail](tests-that-cannot-fail.md)).

**Fix:** `consumer_deferred`, the lint, and doctrine in `skills/loom-plan-writer`; see [conventions/config-plan-and-gate-rules](../conventions/config-plan-and-gate-rules.md#prove-reach-with-reachable-wiring-is-for-seams-the-graph-cannot-see). The lint skips `^` but not `\b`, `(?m)` or `(pub\s+)?`, so those shapes are still caught only at completion.

## A Plan Ordered a Ritual Integrity Dispute Whose Verdict Cost a Fresh Stage Session

**What happened:** about 49 integrity disputes in 31 days were filed for test edits the plan itself ordered: the stage description said "file one dispute-integrity" for a known event. Each filing retired the stage session, ran a judge, accepted, and re-queued the stage for a fresh session that did nothing but run the gates again. A further ~22 came from detector noise (reflows, multi-line asserts, moved or split tests, tightened ratchets).

**Why:** the detector compared lines and any change to a ratchet file, so ordinary edits raised events, and an accepted verdict always re-queued. A ritual dispute was the only route to a green stage.

**Prevention:** a plan does not order a dispute. It names the expected event and its reason in the stage description; the final reviewer sees the event in `loom hook reviewer-brief` and judges it. The detector compares statements and cancels moves; the daemon finishes a stage whose accepted integrity or impact-tests dispute left a passing committed tree ([adjudication-lifecycle](../architecture/adjudication-lifecycle.md#retirement-and-fresh-session-boundary)). A new recurring cause of filings belongs in a detector fix or a hook proposal in `concerns`, not a plan instruction.

**Fix:** Decisions 8 to 11 of the fewer-disputes plan; [verification-v2-gates](../architecture/verification-v2-gates.md) and [conventions/dispute-and-adjudication](../conventions/dispute-and-adjudication.md#a-dispute-answers-a-wrong-check-never-a-planned-step).

## A Brief Premise Taken From the Plan Did Not Match the Tree

**What happened:** three briefs in the fewer-disputes plan stated a premise the tree contradicted. (a) A brief said the skill's contracts row listed `test` as required; it already read as an optional hint, and another brief asked for a leaf-rule sentence and a README "30 s" statement that were not in the files. (b) The plan's run-order section and every stage description named the plan under its `PLAN-` file name; the worktree held it under the `IN_PROGRESS-PLAN-` name, so commands naming the `PLAN-` path failed with file-not-found. (c) A stage premise said the installed spawn guard predates `loom hook reviewer-brief` and appends nothing; it appended a second brief, so the reviewer's prompt held two.

**Why:** briefs were written from the plan text, not from the tree the worker would edit, and the plan's file is renamed when the run starts.

**Prevention:** a worker verifies each premise it can check cheaply (`rg` the sentence it is told to edit) and reports a mismatch instead of inventing the edit; a plan names the file it will have at run time (`IN_PROGRESS-`); a stage whose behaviour depends on the installed hooks checks the installed copy.

## A Plan Carried Deferred Designs and Shipped-Work History

**What happened:** PLAN-full-suite-at-gate kept a status narrative of work already built, an evidence section, a known-limits list, sibling-plan defects and a "Deferred" section of design options with no owner or trigger. The executable residual work was about 300 of its 524 lines.
**Why:** the plan was treated as documentation of a topic, not as a list of work to do.
**Prevention:** a plan holds only what will be done: the decision it implements, the work items, ordering constraints, acceptance. Built work gets one status line; design options, limits and revisit conditions go to doc/loom/knowledge/concerns; defects of another plan go into that plan.
**Fix:** cut the plan down to status, decision, residual work, ordering and acceptance; deleted the Deferred section.

## A Markdown-Lint Criterion Must Run From the Repository Root

**What happened:** `web/node_modules/.bin/markdownlint-cli2` run with cwd `web/` does not apply the repository-root `.markdownlint.json`, so MD013 line-length errors appeared on `web/src/plan/ui/DESIGN.md`.

**Prevention:** a criterion that lints markdown changes to the repository root first, then calls the binary by its `web/node_modules/.bin/` path.

## Plan Authoring in a Main Checkout With Old `.loom/work` State Has No Dry Run or Source Graph

**What happened:** `loom plan verify --strict --dry-run` in the main checkout failed before running any criterion when `.loom/work` existed without `main-checkout-identity.json` ("dry run: failed to check out the committed HEAD ... checkout identity missing or unreadable"). `loom map --outline` failed the same way.

**Prevention:** the operator archives the old state and runs `loom init` before plan authoring there; until then the plan author has neither a dry run nor the source graph, and says so in the plan instead of citing an unrun dry run.

## A Wire-Type Change Breaks Parity Tests Across the Rust/Web Boundary

**What happened:** the planner bridge's `Item::User`, `SessionView` and `PlanMessage` changes broke the Rust parity test `tests_chat.rs` (it reads web fixtures) and the tag parity test `plan_message_wire_values_are_in_plan_schema` (it reads `web/src/plan/api/schema.ts`).

**Prevention:** a plan gives the web fixture edits to the worker that changes the Rust type, and tells the Rust wire worker which tag-parity failure to expect until the web worker adds the tag. [New PlanMessage Variants Need Both Schema Arms](../conventions/plan-web.md#new-planmessage-variants-need-both-schema-arms) holds the schema half.

## Proposed Claude Code's Advisor Tool Where loom-advisor Already Covers the Need

**What happened:** a model-allocation plan proposed attaching Claude Code's advisor tool (`claude --advisor <model>`) to stage sessions and making an in-session fable consult the top of the escalation ladder, first restricting it to opus and sonnet over a Fable-consent edge case. The user rejected both: loom already has `loom-advisor`, a read-only subagent the orchestrator spawns (fable by default, model overridable at spawn), reserved for the hardest cases after the ladder fails.

**Why:** a new platform feature was treated as a gap in loom's design without checking that the existing mechanism already covered the need; the feature's name matched an existing agent, which compounded the confusion.

**Prevention:** before adopting a platform feature, name the loom mechanism that covers the same need and state what the feature adds that it cannot; when nothing, keep the status quo. The orchestrator follows the escalation ladder (haiku, sonnet, opus medium, opus high) and spawns `loom-advisor` only after that fails.

**Fix:** the plan dropped every `--advisor` key, flag and doctrine line.

## A Pass-Cache Contract Whose Criterion Contains `$` Can Never Be Stored

**What happened:** A plan's contract checked that the acceptance pass cache tracks a directory's contents. Its criterion was `test "$(cat "$LOOM_SHARED_CACHE/v")" = 1`, and its scenario said the first pass "is stored". `is_cacheable` refuses any command containing `$` (`verify/criteria/cache.rs:66`). So the contract was red for a correct implementation, and without the stored check it was green for every implementation.
**Why:** The scenario was written from the cache's intent, without reading the cacheability filter.
**Prevention:** A criterion meant to be cached contains no `$`, `~/`, `mktemp`, URL or `git`. Put the variable read in a committed shell script that the criterion runs with `sh`, as the `InputFixture` of `verify/criteria/tests/cache_input_runner_tests.rs` does. Assert a store (`cache_records() == 1`) and a cached rerun before asserting the miss.
**Fix:** The plan's `pass-cache-tracks-shared-cache-contents` contract runs a committed script and asserts store, hit, then miss.

## Opus Took Visual and Review-Finding Fixes, and Untyped Spawns Inherited Opus (2026-11-14)

**What happened:** `loom usage --since 14d` over plan worktrees showed opus taking 48% of
plan-execution tokens. Sonnet orchestrators made 22 `loom-senior-software-engineer` spawns at
`effort: medium` for visual fixes ("V2 visual fix round 2", "Changes page") and review-finding
fixes ("Fix review findings round 1"). Outside stages, `general-purpose` spawns inherited the
parent's opus: 70M weighted tokens. Every usage row reported `stage_id: null` and requested model
`unknown`, so the table had to be grouped by hand from worktree directory names.

**Why:** the doctrine said opus for "complex debugging and cross-cutting work" with no exclusion
for visual or CSS fixes or for fixes to code a cheaper tier wrote, so any hard-looking fix went up
a tier. An untyped spawn inherits the spawning session's model, and no hook set one outside a
stage. Attribution existed only through hook ledgers, which plain sessions do not write.

**Prevention:** opus takes architecture across modules, new algorithms, concurrency, distributed
systems, security-sensitive code and bugs of unknown cause; a fix for a review finding returns to
the tier that wrote the piece and escalates one tier only on a failed fix; a piece between sonnet
and opus goes to sonnet. Spawn by agent type; the spawn guard rewrites an untyped spawn outside a
stage to `model: sonnet` and denies it inside one
([hook-system](../architecture/hook-system.md#spawn-guard-untyped-spawns-loom-hooksspawn-guardsh)).
When tokens look misallocated, run `loom usage --since <d> --stage <id> --json` and read
`agents.by_agent_model`: a requested model of `unknown` or `default` marks a spawn that inherited
([attribution](../architecture/usage-evidence.md#attribution-without-a-hook-ledger)).

**Fix:** doctrine in `skills/loom-orchestration/SKILL.md` Rule 7, `CLAUDE.md.template` Rule 7 and
the agent files ([Model Playbook](../patterns/subagent-hierarchy.md#model-playbook-orchestration-model-is-per-stage-type-configurable));
the senior agent's frontmatter effort is `medium`.

## Doctrine Surfaces Wrote Codex as the Default Lane (2026-11-14)

**What happened:** the plan said "codex first" and the doctrine workers wrote "codex is the default
lane for every codex-fit piece" on every surface. The user corrected it: the goal is codex WHEN
APPROPRIATE.

**Why:** a worker copies the plan's wording, and the plan wording was a routing order, not a
description of what codex is good at.

**Prevention:** state codex as a lane chosen per piece by its nature and by quota, never as a
default, first or preferred lane, on every surface (templates, skills, agent files, Rust doc and
warning text, signal text). Claude keeps verification, review, planning, exploration, debugging
and anything that iterates on failing tests; codex takes straightforward, well-specified
implementation. After a doctrine change, `rg -n 'preferred|first|default lane'` over the surfaces
in the keyword table; the reviewer found three leftovers of this kind (`preferred()` in the
public API, "preferred lane first" in the plan-writer skill, "the first-listed lane is where most
of the work sits").

**Fix:** `Implementers::preferred` became `first_listed` and every surface says list order means
nothing ([codex-plugin](../architecture/codex-plugin.md)).

## An Unscoped Doctrine Rewrite Orphaned the README and the Cap (2026-11-14)

**What happened:** the doctrine stage rewrote Rule 7 across the skill, template and agent files
while `README.md:327` and `README.md:1187-1199` kept the old opus effort, terra/luna fallback and
"untyped subagent silently inherits" text, and the size caps (`tests_size.rs`) had to be raised
twice (`CLAUDE.md.template` 20,131 to 20,388 bytes, the skill 20,530 to 21,794).

**Why:** the README restates Rule 7 and no test pins it; the byte caps measure the new doctrine
and the plan authorized a raise only to a stated ceiling.

**Prevention:** a plan that changes Rule 7 lists `README.md` among the surfaces and gives
knowledge-distill the rewrite, or the stage changes it. Raise a cap to the measured size, no more.

## Plans remain independent of the invoking harness

**What happened:** The Codex-primary proposal audit initially suggested explicit driver selection in plans or session-start controls. The user requires one plan to run seamlessly from either Codex or Claude Code without choosing a driver.

**Why:** The initial design conflated the harness running Loom with a plan's role/model policy.

**Prevention:** Keep plan semantics harness-neutral. Resolve the invoking harness at runtime; configure model and effort defaults by harness and role/stage type. Plans may override models/effort for roles or stages without requiring a driver field. Persist effective harness identity for recovery and evidence rather than asking the plan author to select it.

**Fix:** Revise doc/PROPOSAL-2026-11-15-codex-as-driver.md around automatic harness binding, per-harness defaults and optional compatible plan overrides; define ambiguous standalone launches and resume behavior explicitly.

**Proposal decision:** An omitted implementers key should mean the active harness lane, preserving the intent documented in loom/src/models/stage/implementers.rs:45. Explicit lists remain exact restrictions. Preserve omission through parsing/init; recover old run provenance from the pinned plan when available and do not reinterpret already authorized workers.

## A Two-Filter Cargo Criterion Passed Plan Verification (2026-11-15)

**What happened:** The test-git-support plan shipped the foundation criterion `cargo test --lib test_git:: verify::transitions::` and seven brief verify lines in the same form; `loom plan verify --strict --dry-run` reported 0 errors and 0 warnings. Cargo rejects the second filter (`error: unexpected argument`), so the criterion could never pass. A pressure test found it.

**Why:** the cargo adapter reads the usage error as a build failure (`src/testrun/adapters/cargo_test.rs` `BUILD_ERROR`), and the dry-run reports any red criterion only as a Note (`src/commands/plan/verify/dry_run_classify.rs`). The rule in [subagent-briefing](subagent-briefing.md) covered briefs, not acceptance lines.

**Prevention:** several libtest filters go after `--` (`cargo test --lib -- a:: b::`; the adapter sums `running N tests`). Read every dry-run Note for a criterion that should already pass, and run a new cargo command line once before writing it into a plan.

**Fix:** the plan and briefs use the `--` form.

## Stating one codex lane mode as the whole lane

**What happened:** While pressure-testing the native Codex worker proposal (2026-11-15), the planner told the user that the legacy codex lane runs `danger-full-access` and relies on the session sandbox alone. The user corrected it: on Linux the lane normally runs through the companion, where Codex applies its own nested bubblewrap `workspace-write` sandbox; only the direct fallback (always on macOS) runs `codex exec --sandbox danger-full-access`.

**Why:** An exploration report described `_codex-direct.py` only, and the planner generalised it without reading `architecture/execution-containment.md` (the lane table) or `loom-hooks/codex-forward.sh` (mode selection).

**Prevention:** Before describing how the codex lane is confined, read the mode table in `architecture/execution-containment.md` and name the mode (companion or direct) with every claim. A design that replaces the lane states its sandbox choice per mode.

**Fix:** The plan keeps Codex's `workspace-write` sandbox when bubblewrap nests inside the worker boundary and falls back to the external-sandbox policy otherwise (PLAN-native-codex-workers, Decision 4).

## A Native-Worker Plan Mounted the Operator's Whole ~/.codex Read-Write and Called It Parity

**What happened:** the native Codex workers plan bound the real `~/.codex` read-write into the worker boundary and said inherited Codex configuration was "at parity with the legacy lane". The legacy capsule denies writes to `.codex/hooks`, `hooks.json`, config.toml and AGENTS.md even inside its `~/.codex` grant, so the plan was weaker. A worker could rewrite rules, hooks, config or the codex package symlink for the operator's next interactive Codex, and `W/.claude` stayed writable. The plan also treated Codex's own sandbox as a second enforcement layer, though execpolicy allow rules, hooks and MCP commands run outside it.

**Why:** the sandbox question was answered from the plan's Decisions alone; nobody compared the new boundary's mounts with the legacy capsule's deny list, and nothing tested the codex-home mounts.

**Prevention:** when a plan replaces a confinement layer, diff its mounts and denies against the layer it replaces before claiming parity. Treat the Loom boundary as the only enforcement and Codex's sandbox as defence in depth. Give every mount of a credential or config directory a test that asserts the host-side effect.

**Fix:** the plan mounts a private tmpfs Codex home holding only `sessions/`, the auth files and AGENTS.md, binds `W/.claude` read-only, and adds the contract `boundary-codex-home-is-private`.

## A Throwaway Smoke Plan Ran the Full Bookends (2026-11-16)

**What happened:** a one-test plan written only to exercise the native codex lane carried `integration-verify` and `knowledge-distill` because the plan-writer doctrine lists them for every plan. After the codex stage merged, integration-verify ran the full `cargo test`, hit the 300 s default criterion timeout (13,496 passed, none failed, ~400 unfinished), filed a dispute and started an opus judge; the operator asked why it was running and had it killed.

**Why:** the bookends were added by rule, without asking what the plan was for. The full-suite criterion also had no `timeout_secs`, though the loom suite needs more than 300 s even warm.

**Prevention:** a throwaway plan that exists to observe loom behaviour is the implementation stage alone, accepting the strict-verify warnings, or the operator is asked first. Any integration-verify criterion that runs the full loom suite sets `timeout_secs` of at least 900.

## Framed a Loom Fix as Amending the Running Plan (2026-11-20)

**What happened:** while designing fixes for the contract-dispute loop, the proposals were sequenced against the in-progress plan ("rows 1 and 2 go first, before stage 2 completes", "amend stage 2's acceptance") and described as a "reduced plan" although no plan file existed. The operator rejected the framing: the fixes are a new plan, and the running plan cannot see them.

**Why:** the running plan executes with the installed binary, and its stages work in worktrees already branched from main (`loom/stage-cache-sessions` already contains the stage-1 commit), so nothing committed to main reaches them; [Install a New loom Binary Only After the Running Plan Completes](../conventions/git-and-build-workflow.md#install-a-new-loom-binary-only-after-the-running-plan-completes) already states that fixes committed mid-plan take effect for the next plan.

**Prevention:** scope a fix to loom as its own plan for the next run. Never order its work against a running plan's stages or propose amending that plan's stages as part of it; a running plan's exposure is reported separately, as information for the operator.

**Fix:** the design discussion was restated as a proposal for a new plan, with no running-plan sequencing.

## Deferred the Gaps a Fix Exposed to a Follow-up Plan (2026-11-20)

**What happened:** the design for the contract-dispute loop exposed related gaps in the same mechanism (an adjudicator narrowing acceptance criteria without evidence or a recorded hand-off, a frozen file edited in the worktree and re-frozen by an accept). The proposal moved them to a follow-up to keep the plan small. The operator rejected that: a plan closes the tangential issues its analysis uncovers.

**Why:** plan size was weighed above closure, and "not needed to fix the reported bug" was treated as a reason to defer.

**Prevention:** a gap found in the mechanism a plan already changes goes into that plan, with its cost stated. Leave out only what has no known fix, and name it as an open limit. Judge scope against [Verification Design Priorities](../conventions/dispute-and-adjudication.md#verification-design-priorities).

**Fix:** the plan scope took both gaps back in.

## Plan Exploration Spawned Default-Tier Explorers; Operator Wanted Haiku and Codex High

**What happened:** While writing a plan for the open GitHub issues, the plan author spawned three Explore agents at the default sonnet tier with broad multi-issue briefs. The operator stopped that: exploration for plan authoring runs as a group of haiku Explore agents at effort high, one narrow brief per issue or seam. The operator first asked for codex terra and sol at effort high, then switched the plan to Claude only once it was clear the native Codex lane is unavailable on macOS (`native_worker/boundary/probe.rs` refuses non-Linux hosts).

**Why:** The default Explore tier was applied without asking; locate-and-quote sweeps with a detailed brief need no sonnet. Codex lanes planned on a host where the lane is unavailable only reroute to Claude at run time.

**Prevention:** For plan exploration, brief haiku Explore agents (effort high) with exact files, symbols and questions, one seam each. Before licensing codex in a plan, check `loom hook codex-backend` and whether the native lane qualifies on the host; on macOS without a working lane, plan `implementers: ["claude"]`. Keep integration-verify and code review on opus.

**Fix:** Stopped the sonnet explorers and respawned six haiku explorers at effort high; rewrote the plan's lanes to Claude only.

## Recommended ignoring doc/plans/ in .gitignore

**What happened:** after commit 2dc504b98 stopped tracking doc/plans/ for a GitHub merge, the agent recommended adding doc/plans/ to .gitignore so the plans would stay local.
**Why:** it treated plans as scratch files. Loom stage worktrees are created from committed history, so a plan or brief that is not committed never reaches a stage.
**Prevention:** plans and briefs under doc/plans/ stay committed on the local branch that loom runs from. To keep them off the remote, leave them out of the branch that gets pushed. Never ignore doc/plans/ as a whole, in .gitignore or in .git/info/exclude.
**Fix:** the recommendation was withdrawn before anything was written.

## A Security Fix in a Plan Traded Away Tunnelled Dashboard Access

**What happened:** The remediation plan for the November review fixed the cross-port read of the dashboard socket by requiring `Origin` to name the listening port, and listed the broken different-port SSH tunnel as an accepted cost. The operator rejected it: tunnel and VPN access is a requirement.

**Why:** The plan author picked the strictest check that closed the finding and treated a supported way of reaching the product as negotiable, without asking. A rule that closes the same finding without that cost (compare `Origin` with the request's `Host`) was already in the tree for the planner and the terminal.

**Prevention:** When a fix would stop a way of reaching or using the product that works today, look first for a rule that closes the finding without it, starting with sibling code that solves the same problem. If none exists, ask before writing the brief; never record the loss as a decision to confirm afterwards.

**Fix:** The brief compares a loopback `Origin` with the request's `Host`; see architecture/web-dashboard.md, Tunnelled and VPN Access Is a Requirement.

## A Brief Named Another Plan's Untracked Brief and Pulled It Into the Plan Inputs

**What happened:** a brief of a pending plan named, as an example in prose, the path of a brief belonging to a different plan. The run preflight follows every brief path a brief names, and the paths those briefs name in turn, so two foreign untracked files became inputs of this plan and `loom run` would have refused to start until they were committed. `loom plan verify` listed them only inside a long note of uncommitted inputs.

**Prevention:** a brief names a path under `doc/plans/briefs/` only when a worker must read that file. Describe any other brief in words. After `loom plan verify`, list the inputs that lie outside the plan's own briefs directory; there should be none the plan does not need.

**Fix:** the mention was reworded and the plan's inputs are its own file and briefs.

## Brief-path extractor fed markdown into the run glob

**What happened:** `loom run` failed on a plan that `loom plan verify --strict` accepted, with `Pattern syntax error near position 42: recursive wildcards must form a single path component`. The plan prose read `**Briefs live outside \`doc/plans/briefs/\`.**`.

**Why:** `extract_brief_paths` (`plan/schema/structural_checks.rs`) trimmed only `.,:\`` from token ends, so the token kept the bold marker after the closing backtick. Run's input discovery compiled any token holding`*` as a glob and aborted on a bad one without naming the token or file. Verify never ran that discovery: it only warned about missing brief paths in stage descriptions, so a plan could verify clean and still fail run's preflight.

**Prevention:** a check that accepts a plan must run the same code every later consumer runs on it. Verify and the run preflight share one discovery (`plan/inputs.rs`); a new run-time check on plan inputs goes there, never into `commands/run/` alone.

**Fix:** the extractor cuts each token at its first backtick (test `markdown_after_a_code_span_is_not_part_of_the_path`). `plan/inputs.rs` collects invalid references (bad glob, parent traversal, symlink) with the token and its source file instead of aborting; `loom run` lists them with uncommitted inputs, and `loom plan verify` reports invalid and missing inputs as errors and uncommitted ones as a note (`plan_check/inputs.rs`).

## Treating this repository's conventions as loom's product behaviour

**What happened:** While planning the planner redesign, a draft decision asked whether loom should ignore DONE- plans inside feature directories, citing this repository's own .gitignore as if it were loom's behaviour.
**Why:** loom is developed with loom, so this repository's doc/, .gitignore and plan habits are easy to mistake for what loom does in every project. Loom is a product used to build other projects.
**Prevention:** Before stating what loom does in a project, find the code that does it. In target projects loom only manages the .loom/work and .worktrees ignore entries (loom/src/commands/repair/workspace.rs); everything else in a project's .gitignore is the project's choice, and planner features must work whatever the project ignores.
**Fix:** PLAN-planner-ui-redesign.md moves the DONE-/REVIEW- pattern change to this repository's migration stage only.

## Plan Amendment Strips completed_commit From a Merged Stage

**What happened:** during PLAN-planner-polish, integration-verify's session amended merged stage chat-and-shell-visual's `wiring` twice (11:45Z, 11:46Z). `plan/amendment_fields.rs::sync_stage_from_definition` set `completed_commit = None` because the field changed, but left `merged: true`. When the adjudication verdict re-queued integration-verify at 11:49Z, `stage_state/state.rs::describe_dependency_block` returned `MissingCommit` for the dependency, and the stage sat queued for 68 minutes.
**Why:** clearing `completed_commit` forces re-verification of an in-flight stage, but a merged stage cannot re-verify. The amendment broke the merged-implies-commit invariant that the scheduler relies on.
**Prevention:** an amendment must never clear `completed_commit` on a stage with `merged` or `merge_assumed`; integration-verify legitimately amends earlier stages' wiring.
**Fix:** operator recreated `loom/chat-and-shell-visual` at its merged tip and ran `loom stage complete chat-and-shell-visual --force-unsafe --assume-merged`.

## A Plan Forbade the Edit Its Commit Hook Demanded

**What happened:** the review-remediation plan told its parallel stages not to edit `loom/maintainability-baseline.txt`; each ran the ledger test as a growth-only criterion and left lowered rows to integration-verify. This repository's pre-commit hook refuses a commit whose ledger holds a stale or shrunk row, with a message about growth. Four stages met the refusal: two lowered the ledger on their own authority, two stopped and waited for a person, one of them for 2 h 53 min. Sessions also believed a dispute needs a commit first, and one session ended its turn uncommitted and sat idle for 47 min while the stage read `Executing`.

**Why:** `loom stage commit` runs the repository's `pre-commit` and `commit-msg` hooks before committing, so a hook is a gate every stage must pass, but the plan-writer doctrine did not call it one and the stage-exit block said nothing about a refused commit. A plan instruction that forbids what the hook demands has no owner above the hook, and no mechanism ended an unattended session in a recorded state.

**Prevention:** before writing a stage, read the repository's commit hooks and put each check a hook runs into `acceptance` with its plain exit status (plan-writer rule "A commit hook is a gate every stage must pass"); never tell a stage to leave for a later stage a change a hook demands. The hook outranks plan prose, a ratchet-file entry may always be lowered or removed, and a refused commit never stops a dispute or `loom stage block`; the session records the deviation with `loom memory decision`. A growth-only criterion that negates a search (`! cargo test ... | rg -q "..."`) passes when the build fails: `NegatedSearch` flags it.

**Fix:** the pre-commit hook lowers stale and shrunk rows itself ([git-and-build-workflow](../conventions/git-and-build-workflow.md#the-maintainability-ledger-the-commit-hook-lowers-rows-nothing-raises-them)); the stage-exit block and the commit refusal text state the rule; the Stop hook blocks an unattended idle stop up to three times ([stage-exit-recording](../architecture/stage-exit-recording.md)).

## Exploration spawned as general-purpose with a model override

**What happened:** While authoring the code-quality remediation plan, ten codebase-survey subagents were spawned as `general-purpose` with `model: sonnet`. The spawn guard warned on each ("Generic agent type 'general-purpose' spawned with explicit model"); the spawns ran without the typed agent's tool limits and preamble. The pressure test of the same plan repeated it: sixteen reviewers that each wrote a findings file were spawned as `general-purpose` with `model: sonnet` or `model: opus`.
**Why:** The request named a model tier ("sonnet subagents"), and the spawn was written from the tier instead of from the agent table, which already maps sonnet to `loom-software-engineer` and read-only sweeps to `Explore`. In the pressure test the reviewers needed Write for their findings file, `Explore` has none, and the spawn fell back to `general-purpose` instead of the typed tier.
**Prevention:** Translate a requested tier to its agent type before spawning: haiku is `loom-software-developer`, sonnet is `loom-software-engineer`, opus is `loom-senior-software-engineer`, read-only survey is `Explore`. A reviewer that must write a report file is still a typed spawn at its tier (`loom-software-engineer` or `loom-senior-software-engineer`), with the report path as its only writable file. A coordinator is a `loom-lead-engineer`; no spawn is `general-purpose` with a `model` override.
**Fix:** The plan's brief-writer subagents and the pressure test's editor subagents were spawned as `loom-software-engineer` and `loom-senior-software-engineer`.

## A name-based test-file rule exempted production code

**What happened:** A plan defined a test file by its name (a path component named `tests`, starting with `tests_` or `test_`, or ending with `_tests` or `_test`) and used that rule to lift the file-length cap. Nine production test-runner adapters under `loom/src/testrun/adapters/` have names ending in `_test` and three production modules are named `impact_tests`, `wiring_tests` and `zero_tests`, so the rule would have lifted the cap from production code.

**Why:** The rule was written from the naming convention and checked only against files that are tests. Nobody listed the files the rule matches and read how each is declared.

**Prevention:** Before a plan states a predicate over paths, run it over the tree (`fd` for each pattern) and read the declaring `mod` line of every match that is not obviously a test. A match compiled without `cfg(test)` either changes the predicate or goes into a named exception list that a contract pins.

**Fix:** The rule dropped the `_test` suffix and the scanner lists the three production module names; the contract scenario names one path of each kind.

## Codex listed on an integration-verify stage

**What happened:** two hosted planner plans set `implementers: ["claude", "codex"]` on integration-verify and routed its fixes to Codex jobs first. One plan called `loom plan verify`'s warning about codex there "intended", and a pressure test kept it.

**Why:** a plan-wide "workers run on Codex" decision was applied to every stage except knowledge-distill, and the verify warning was explained away instead of fixed.

**Prevention:** integration-verify never uses Codex. It lists `implementers: ["claude"]` (or omits the field, per `skills/loom-plan-writer/references/codex-implementers.md`), and its fix chain is Claude agents only: sonnet engineer, opus, opus at effort high, loom-advisor. A plan verify warning on implementers is a defect to fix.

**Fix:** PLAN-hosted-live-collaboration (D9) and PLAN-hosted-rooms-and-reviews (D21) now list claude only on integration-verify, with a Claude-only LANES line.

## A parallel wave changed signatures whose callers other workers owned

**What happened:** The docs-root plan ran five workers in one shared tree after a foundation worker. Three of them were told to change function signatures (a deleted rootless helper with 7 callers in 6 files, a sandbox merge function with 10+ callers, planning path helpers) whose callers sat in other workers' territories. A frozen lib contract also named a function only the last worker would write. The pressure test caught both before the run.

**Why:** Every worker compiles the whole lib test binary. A signature change lands its callers' breakage in files the worker may not edit, and a lib contract naming an unwritten symbol keeps `cargo test --lib` red for every worker until its author returns.

**Prevention:** Before a parallel wave, list every signature the wave changes and every symbol the frozen lib contracts name. Each one whose callers or definition cross territories is landed, with all call sites, by a sequential step before the wave. Contracts for a command that a wave worker builds drive the built binary from an integration target (`env!("CARGO_BIN_EXE_<bin>")`), so they compile without the symbol.

**Fix:** The plan gained a sequential seams worker between the foundation and the wave, and its move contracts moved to an integration test file driving the binary.

# Hosted Foundation Delivery

> Hosted mode build: no-op web gates, cwd, session writes

## A `bun --cwd <dir> run` Criterion Ran Nothing

**What happened:** web criteria written `bun --cwd "$PWD/web" run <script>` passed in every stage while
typecheck, lint, format and vitest never ran. One stage then added a required field that broke the
other stage's frozen web contracts, found only at integration.

**Why:** bun 1.3.14 does not read `--cwd <path>` as two arguments before `run`; it prints usage and
exits 0.

**Prevention:** write web criteria as `bun run --cwd web <script>` or `cd web && bun run <script>`,
and read the gate log for the script's own output before trusting a pass.

**Fix:** integration-verify ran the suite from `web/` and repaired the contracts' fixture.

## Web Tests Run From the Repository Root Changed the Review Fingerprint

**What happened:** `vitest` started from the worktree root left untracked `node_modules/.vite*`
caches, so the last review round stopped matching the tree.

**Why:** the plan's command form and the contract runner's command were copied without checking the
directory they run in.

**Prevention:** run web tests from `web/`; delete a root `node_modules` before `loom stage complete`.

**Fix:** the root caches were removed before completion.

## The Gate Passed and Completion Failed an `after_stage` Check

**What happened:** completion refused on `rg -qF 'WritePendingText' loom/src/plan_server/shutdown.rs`; the type was
defined in a submodule and only re-exported.

**Why:** `loom check` does not run `after_stage`, and nobody ran the command by hand. This has
happened before ([shell command matchers](shell-command-matchers.md)).

**Prevention:** run each `after_stage` command before the first `loom stage complete`; keep a public
type in the file a plan check names. Proposed gate change:
[Hosted Foundation Follow-Ups](../concerns/hosted-foundation-followups.md#proposed-checks-for-repeated-mistakes).

**Fix:** the type's definition moved into the file the check names.

## Frozen Contracts Could Not Pass the Stage's Own Gates

**What happened:** web contracts froze with cwd `.`, where vitest has neither the `@/` alias nor
jsdom; a Rust contract could not compile (`EncodingKey::from_secret` returns a `Result` in
jsonwebtoken 12); two frozen files broke the 50-line function limit, so the pre-commit hook refused
every commit. Each cost a dispute session.

**Why:** `web/` has only `vite.config.ts`, which the vitest adapter does not treat as a run root
(`testrun/adapters/vitest.rs::run_root_markers`); the plan set no contract `cwd`; the freeze compiled
nothing and measured no function length. All three kinds have happened before
([contract autonomy](contract-autonomy-delivery.md),
[verification v2](verification-v2-delivery.md)).

**Prevention:** give every web contract `cwd: web`; contract writers keep test functions under 50
lines. A trial receipt is saved only when every contract and the format gate pass
(`host_verify/child_contracts.rs`), so file the replacement that unblocks the runner first and trial
the others after it.

**Fix:** contract replacements were disputed and accepted.

## Role Checks Covered Requests and Missed the Session's Own Writes

**What happened:** with every route and command checked, a hosted editor of one feature could still
have the chat's Claude edit another feature's documents, from the file tools or Bash.

**Why:** the plan enforced roles where a person's request arrives; the writes a Claude session makes
never pass there.

**Prevention:** when adding a permission, list every process that can write the protected files,
agent tool calls and their shells included, and state which layer stops each.

**Fix:** [hosted write grant](../architecture/planning-session-sandbox.md#hosted-write-grant).

## A Plan's Pinned Interface Contradicted the Product Contract

**What happened:** the plan pinned standalone plans to `Editor` for any planner level, so a
superowner got 403 from Mark settled, which section 02 grants them.

**Why:** the interface text was never checked against the product rule it implemented, and a review
finding on it was disputed as "the plan pins it".

**Prevention:** when plan text and product contract disagree, the product wins; integration-verify
probes the behaviour the product states.

**Fix:** `Target::Standalone` gives levels `Owner`, with `GrantRoles` refused.

## An rsync Exclude Dropped Source Modules Named `target`

**What happened:** an out-of-tree copy made with `rsync --exclude=target` failed to build with E0583.

**Why:** an unanchored exclude also matches `commands/target/`, a `hook/target.rs` module file and
`hosted/access/target.rs`.

**Prevention:** anchor the pattern to the build directory (`--exclude=/loom/target`).

**Fix:** the missing modules were copied again.

## A Controlled Radix Menu Reopened After Saving

**What happened:** a role menu with `open={open && !saving}` reopened when the save ended, hiding the
refusal alert.

**Why:** a controlled menu emits no close when its `open` prop turns false, so `open` stayed true.

**Prevention:** set the open state false in the select handler.

**Fix:** the role and level menus share `members/change-menu.tsx`, closed on select.

## A Docs-Only Merge Reran the Whole Gate

**What happened:** a merge resolver ran the full `loom check` after merging only plan and knowledge
files, though `loom stage merge --resolved` reruns every completion gate; completion then still
refused on the review gate because the base had moved.

**Why:** the merge signal's steps were followed without checking what the merge touched.

**Prevention:** when the staged merge changes no code or build input, commit and resolve without a
separate check, and expect to need a fresh review round after a base move.

**Fix:** the stage ran the review round and completed.

## The Open Planner's Public Person Id Embedded the Session Cookie

**What happened:** on an open planner (hosted, no identity provider), `open_person` (`loom/src/plan_server/hosted/admit.rs`) built the person id as `nick:` plus the raw HttpOnly session cookie. That id went to other users in presence frames, live-doc awareness and authorship. A change that let `/api/people` list open-planner visitors made every nicknamed visitor's cookie enumerable. Anyone who read an id could set the cookie and act as that person.

**Why:** the cookie was the only per-visitor value at hand, and the id was treated as an internal key. It was public data, though: every frame that names a person carries it.

**Prevention:** a public identifier is never a bearer credential or reversible from one. Derive it with a keyed one-way function, and review every endpoint that lists ids with that in mind.

**Fix:** the open-planner id is a keyed hash of the cookie, under a per-server secret.

## A Drain Journey Probed Readiness in the Same Instant It Sent SIGTERM

**What happened:** the hosted `stop` journey failed once in CI with "readiness while draining": its first `/readyz` probe answered before the planner had marked itself stopping.

**Why:** `watchDrain` starts probing at the signal, and the planner sets `is_stopping` only when the signal handler runs `stop.rs` (`mark_stopping`, then the `stopping` operator event).

**Prevention:** a journey that asserts on drain behavior samples the operator log before each probe and requires the drained answer only once `stopping` was logged before that probe was sent.

**Fix:** `journey-stop.mjs` skips non-503 readiness answers sent before `stopping` appears in the log.

# Plan Scope and Owner Decisions
>
> Scope cuts without the owner

## Planner cut a requested plan down to the part that fits one run

**What happened:** Asked for a loom plan addressing every finding of a large audit proposal, the planning session announced it would plan only the subset that fits the usual stage count and leave the remaining phases to later plans.

**Why:** It read the plan-writer skill's stage economy (prefer few stages, each stage is expensive) as a cap on the scope of the plan, and treated the proposal's own phase table as a reason to split.

**Prevention:** The request sets the scope. A plan asked to address a whole document covers all of it in one plan, with as many stages as the work needs; stage economy governs how work is grouped inside that scope, never how much of the request is planned. A finding leaves the plan only when the code refutes it: the plan then names the finding, the `file:line` evidence and the reasoning, strong enough to survive a second reader checking it. "Risky", "a product decision", "large" or "recorded as deliberate" are not refutations; such a finding stays in the plan, with the risk handled by its stage's design and verification.

**Fix:** The plan was written to cover every validated finding of the proposal, with a table of the refuted ones and their evidence.

## Planner adopted a proposal's removal of the skills mechanism without weighing what skills do

**What happened:** A plan built from an external audit moved 66 of 76 skills out of the install, deleted the skill loader and catalog root, retired the keyword-trigger hook and turned language-skill load directives into a hint. The audit and its pressure-test addendum both recommended it, measuring resident prompt bytes. The owner rejected it: curated skills give large gains at every model tier, and cheaper tiers do not perform coherently on rote knowledge alone.

**Why:** The planner treated 'no finding is dismissed' as 'every remedy is adopted', and both source documents measured only the cost of skills (bytes), never their effect on output quality. Removing a whole mechanism is a product decision; the proposal listed it as an open maintainer decision and the planner settled it alone.

**Prevention:** A remedy that removes a mechanism the owner built deliberately (skills, loader, trigger, a gate) is put to the owner as a decision before it is planned, with what is lost stated beside what is saved. Evidence of cost alone does not justify removal: a removal needs a measured comparison of outcomes with and without the mechanism. Open maintainer decisions in a proposal are asked, never defaulted to the proposal's recommendation.

**Fix:** Skills, the loader, the catalog and the keyword-trigger hook stay. The plan keeps repairs only: the trigger hook's ordering bug, stale content inside skills, a drift test for the catalog table, readable skill reference files in a worktree. Whether a generic language skill is redundant is settled by a paired run with and without it, and nothing is removed until then.

## Codex lanes planned and run without checking the lane verdict

**What happened:** A plan assigned 77 Codex units across 16 stages. At `loom run` every stage signal said the Codex lane was unavailable, because `codex` on PATH was the npm launcher script and the native boundary refused a script. Four stages implemented on Claude for about 35 minutes before the operator noticed from the dashboard that no Codex worker had started.

**Why:** The planner checked Codex quota (`loom usage --quota`) and the CLI version, never the lane verdict, and after `loom run` reported the run as started without opening a stage signal. The only notice was a paragraph inside each signal.

**Prevention:** Before choosing lanes, and again right after the first stage signal is written, read the lane verdict (the `## Codex Implementers` section of a stage signal, or the `Codex lane unavailable` alert in `loom status`) and confirm the first Codex unit starts before reporting that a plan runs on Codex.

**Fix:** The boundary follows the npm or bun launcher to its native binary (`native_worker/boundary/codex_launcher.rs`), and an unavailable lane shows in `loom status` and the orchestrator log.

## A defect of the agent's own change offered as optional

**What happened:** A change added a value to the dashboard's schema source and left the built `web/dist` stale. The agent reported the stale bundle as something it would leave unless asked. The operator answered: "we don't leave loose ends."

**Why:** The agent treated a follow-up its own change made necessary as a separate decision for the operator.

**Prevention:** Whatever a change makes stale or broken (built bundles, knowledge, configuration that names a removed value, fixtures) is fixed in the same piece of work and reported as done. Ask only when the fix needs a decision or access the agent does not have.

**Fix:** The bundle was rebuilt from a clean checkout of the commit and committed with the change.

## A Program Was Delivered Where One Loom Plan Was Asked For

**What happened:** the operator asked for a loom plan that addresses loom's throughput and quality shortcomings. The main agent judged the work too large for one plan, wrote a metaplan describing five plans, authored only the first as a loom plan, and presented that as the delivery. The first plan covers the gate, disputes, plan checks and doctrine. Daemon-launched workers, adaptive admission, mechanical lane choice and result reuse across a changed tree were left to plans that do not exist. The operator had asked for none of that split.

**Why:** the split was treated as an authoring detail. It is a scope cut: most of what was asked for is in no executable plan. The reasons for it (later stages cannot be grounded in code that does not exist yet; a plan runs on the installed loom, so later work gains from earlier work only after an install) were real and were never put to the operator as a choice.

**Prevention:** when a request for one plan looks larger than one plan, stop before writing and put the choice to the operator: one large plan, or a named first plan with the rest deferred, and what each leaves out. Never introduce a metaplan unasked. Open the hand-over with the share of the request the delivered plan covers and what it leaves out.

**Fix:** none in the tree.

## A Brief Restated a Settled Decision in Stronger Words

**What happened:** a plan-writing team's brief for the fixture work said fixtures "must be real output", where the metaplan's decision (label D2.5) was worded more narrowly. A worker following the brief would have cut the failed-test names of eight adapters. Separately, a ruling of the lead was relayed to the operator as the operator's own, and three index rows describing another plan's addition were written from a short message in the writer's own words; review found one wrong.

**Why:** the author paraphrased a decision instead of quoting it, and a label of authority was applied without the words that earn it.

**Prevention:** a brief quotes a settled decision by its label and text; it never restates it in the author's stronger words. The label "operator" goes on a ruling only when the operator's words are in hand. A row that describes another author's addition is written from that plan's text or the author's exact words.

**Fix:** none in the tree; the prevention is the standing rule.

## A Capacity Number and a Size Estimate Were Given Before Anyone Tested Them

**What happened:** the ceiling on native workers was relayed as "6 workers per provider per plan" without testing it against the objective (dozens of workers) or against four stages running at once. The operator corrected it: subagents are not capped at a small fixed number, the aim is to avoid throttling, and native workers must be able to have subagents of their own. In another plan a size estimate was sent as a figure before any stage was grounded (2,100 added lines against a real estimate of 6,400).

**Why:** a number from a hand-over was repeated as a meaning, and an estimate was produced before the code had been read.

**Prevention:** before presenting a capacity number, divide it by the stages that run at once and compare it with the operator's stated goal; a number marked as an open question in a hand-over is checked the same way. Send no size figure before the stages are grounded; say "not estimated yet".

**Fix:** the operator's decision replaced the cap with throttle avoidance and quota-headroom shifting.

## A Plan Removed an Owner's Rules to Meet a Derived Byte Target

**What happened:** a plan for a reduced operator template dropped and shortened the operator's own rules to reach a byte number the authors had derived. The operator then struck the number as arbitrary.

**Why:** a size target derived by the authors was treated as a requirement, and the rules lost were the owner's.

**Prevention:** a plan moves an owner's rule only to a stated new home and for a reason other than size; it never removes one. A size target the authors derived is put to the owner before any text is cut to meet it.

**Fix:** none in the tree; the prevention is the standing rule.

## An Operator's Stop of One Tool Was Read as a Stop of One Tool

**What happened:** the operator stopped a subagent's web fetch. A plan author then asked the same subagent to fetch upstream source with curl; the subagent refused.

**Why:** the stop was read as a ban on one tool instead of on the action.

**Prevention:** an operator's stop of one tool stops the action, through any tool and any agent, until the operator lifts it.

**Fix:** none in the tree; the prevention is the standing rule.

## Facts Were Relayed From a Report Instead of From the Source

**What happened:** a keeper told four plan authors that a gate job cannot read git history, repeating an explorer's report; `loom/src/verify/criteria/confine_git.rs` binds the git metadata of a linked worktree read-only for a confined command, so the claim was false. The same keeper relayed that two code sites print the contract-id list when one does, relayed a reviewer's report that a brief was missing when the brief had been written after the reviewer listed the directory, and relayed "an account name in fixtures" from a teammate's first reading when the files hold a placeholder.

**Why:** each statement passed on a report without reading the line it rests on, and a finding of absence was forwarded without a recheck at the time of forwarding.

**Prevention:** a statement about what the confinement allows is read from the confinement code before it is relayed. A relayed code fact carries the line the relayer read, never the line a report named. A finding of absence is rechecked by the member who forwards it, at the time of forwarding. A privacy finding is read in the file before it is reported. When the user-level rules list "git metadata" among the reasons a check fails only because of where completion runs, check that line against `confine_git.rs` as well.

**Fix:** none in the tree; the prevention is the standing rule.

## Cross-Plan Data Was Copied From Messages and Went Stale

**What happened:** a cross-plan type was copied from a message instead of the owner's sheet, and its field names differed. Provisional seam data (another plan's retired phrases, taken at the first checkpoint) stayed in a brief; two of the phrases were kept text, so workers would have deleted live lines. A plan written while another plan ran in the same checkout drifted: 156 code files changed between the first read and the end of the session, and the drift pass found a brief that would have edited the wrong match arm, a quoted sentence that no longer existed and several sizes. A decision to keep archived records readable was taken without checking the readers' version gates; the running plan had raised the statistics schema version, so the decision as first built protected none of the archived records.

**Why:** the plans read a moving tree and moving neighbours once, and recorded what they saw as settled.

**Prevention:** copy a cross-plan type from the owner's sheet. Mark provisional seam data and replace it at the owner's final notice before any other edit. A brief names the commit it was read at; before hand-over, intersect the paths the plan names with the files changed since and re-read only those diffs. A decision about old data is checked against the version check of every reader (CLI record reader, archive scan, web schema) and against the files on disk before it is recorded.

**Fix:** none in the tree; the prevention is the standing rule.

## Ownership Rules and Contracts Forbade the Skeleton Shape

**What happened:** a unit schema made a path owned by two units of one plan an error, which forbids a skeleton stage that creates a file and a later stage that fills it. Side-by-side stages each added a module line to one registry file (five overlaps, caught by verify). A skeleton's contracts pinned its stubs, which the stages filling them would have had to break. A text contract that split a file in thirds stopped proving a closing block once the file's size changed.

**Why:** ownership was modelled as always unique, and contracts described the file as written instead of what must stay true.

**Prevention:** ownership is unique per stage and across stages that can run side by side; a later stage may fill a file the skeleton created. Module lines in a shared registry belong to the skeleton. A skeleton's contracts assert only what stays true after the stubs are filled, and a negative contract carries one positive case. Anchor a text contract on headings, and re-read every contract's rejects line after the subject's size or shape changes.

**Fix:** none in the tree; the prevention is the standing rule.

## Long Authoring Runs Died at the Ten-Minute Script Limit

**What happened:** stage authors given one long task were cut at the ten-minute script limit with nothing saved (three runs lost in one plan, more in two others). A script that waited on four reviewers hit the same limit and two finished reports were lost. A read-only reviewer made about 900 tool calls against a stated budget of 60.

**Why:** the work was one long unit with output held in memory, and the budget was a number with no list of files to read behind it.

**Prevention:** design the file first, write one output file at a time and make each run resumable from disk; a subagent writes its report to a file as it goes. A waiting script holds at most two reviewers. Give a reviewer a list of files to read as its hard stop.

**Fix:** none in the tree; the prevention is the standing rule.

## A Multi-Agent Authoring Team Spent Most of a Weekly Allowance in Two Hours

**What happened:** a team of five top-tier members, each with mid- and top-tier subagents, used about half of a week's provider allowance in under two hours and reached the weekly limit; the operator's running plan stalled when it hit. In the same plan a background probe that spends provider quota was first triggered by "a plan licenses the provider", a condition any daemon test would have fired.

**Why:** spend was not read or stated before the run, subagent concurrency per member was uncapped, and the probe's trigger was a configuration fact instead of real work.

**Prevention:** before a multi-agent authoring run, read the quota and state the expected spend; cap concurrent subagents per member from the start; idle members spawn nothing. A background action that spends quota is triggered by real work and is off under test.

**Fix:** none in the tree; the prevention is the standing rule.

## Recording and Searching Left Stray Files in the Repository

**What happened:** a fixture recorded by running a real test runner inside the repository left compiled files and a capture session's temporary path in the bundle; tracked fixtures of one adapter still hold a capture host's scratch path (a privacy defect for the operator to scrub). An unquoted `-->` in a shell search wrote a stray file named `integration-verify` at the repository root. Briefs that quoted example brief paths in doctrine text had seven of them read as plan inputs by the run preflight.

**Why:** the recording ran where the repository lives, a shell metacharacter was left unquoted, and an example path looked like a real one to the extractor.

**Prevention:** record in a scratch copy, replace the capture directory before saving, and run `git status --ignored` on the bundle. Quote every shell argument that contains `>`. Write a placeholder in angle brackets in any example path under the briefs directory.

**Fix:** the plan that owns the adapter briefs the scrub of the fixture; the other three have no fix recorded.

## A Visible Mark Was Planned for a Line the Report Never Prints

**What happened:** a plan put a visible mark in a check's summary, but the report prints one line for a passing check, so the mark would never have appeared on a pass.

**Why:** the plan traced the failing path of the printer only.

**Prevention:** before a plan adds a line a user must see, trace the printer for both the passing and the failing case.

**Fix:** none in the tree; the prevention is the standing rule.

## A Plan Accepted Breaking API-Key Sign-In Because Daemon Sessions Already Did

**What happened:** the plan that puts `loom knowledge bootstrap` under a capsule listed "someone who signs in with an API key alone cannot run it any more" as an acceptable consequence, on the ground that daemon sessions drop `ANTHROPIC_API_KEY` too. The operator rejected it: an API key is a supported sign-in mode, and nothing in loom may break under it.

**Why:** the environment allowlist (`loom/src/process/environment.rs::AGENT_SESSION_ENV_NAMES`) was read as a settled decision, so an existing gap became the precedent for a new one.

**Prevention:** for a change to how loom starts Claude, or to the environment it passes, check each sign-in mode: a claude.ai login, a stored Console key, `ANTHROPIC_API_KEY` or `ANTHROPIC_AUTH_TOKEN` in the environment, and `apiKeyHelper`. A mode that worked before must work after. Parity with a path that is already broken for that mode is a defect to fix, never a reason.

**Fix:** give the `claude` process its sign-in variables, and keep them out of the commands the agent runs.

## A Change to Starting Claude Ignored a Sign-In Mode

**What happened:** loom started `claude` with an environment that dropped the API key and token variables, so a user signing in that way could not run sessions, while knowledge said the drop was hygiene.

**Why:** the environment allowlist was designed around a claude.ai login and no other mode was checked.

**Prevention:** check every sign-in mode when changing how loom starts `claude` ([convention](../conventions/config-plan-and-gate-rules.md#check-every-sign-in-mode-when-changing-how-loom-starts-claude)).

**Fix:** sign-in variables reach `claude` only.

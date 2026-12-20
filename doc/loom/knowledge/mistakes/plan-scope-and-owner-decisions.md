# Plan Scope and Owner Decisions
>
> Plan scope cuts and removals adopted without the owner's decision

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

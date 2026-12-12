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

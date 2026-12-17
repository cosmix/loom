# Feature Branches — Product Vision

Settled: 7faefa13f5cd

## Problem

A hosted planner ([planner-collaboration vision](../planner-collaboration/index.md)) works on one
checkout and one checked-out branch. Every feature's specs and plans are written, settled and
committed on that same branch ([planner-collaboration section 09](../planner-collaboration/section_09.md#commits)).
Teams planning different features at once therefore share one line of history: one team's
half-finished plans sit next to another team's finished ones, and there is no clean unit to hand
to engineers when a feature's planning is ready.

## Vision

In a hosted planner, each new feature gets its own git branch, `feature/<name>`, and its own
worktree. Teams plan their features side by side, each on its own branch. Edits, settles and
commits for a feature land only on that feature's branch.

When a team is ready, someone outside the planner, a user or an automated system we call the
**supervisor**, pushes the branch to GitHub. Engineers pull the branch, switch to it and start a
loom run on their machine, or later on a hosted environment. The planner creates and works on
branches; it never pushes them.

## Principles

- **One feature, one branch.** A new feature's documents live on its own branch from the moment
  it is written, so a feature's specs and plans travel as one unit.
- **The planner never pushes.** Pushing, pull requests and remote branches belong to the user or
  the supervisor. The planner works only with local branches.
- **Specs and plans, not code.** Feature branches carry planning documents. The planner does not
  keep them current with the base branch; merging the base branch in is the engineers' or the
  supervisor's business.
- **Solo stays as it is.** Solo `loom plan` keeps working on the checked-out branch, unchanged.

## Users

- **Feature owners and editors** (hosted): create features and plan them as today; each feature
  they create lives on its own branch.
- **Everyone signed in** (hosted): sees features from every branch in one feature list, as they see
  every feature today.
- **The supervisor**: a system, or a person, outside the planner that fetches, pushes, merges and
  deletes branches in the planner's repository. The planner does not know or control it; it only
  sees the results on disk.
- **Engineers**: pull a feature branch, switch to it and run loom on it. What they do there is
  outside this feature.
- **Operators**: provision the hosted planner and its repository as today.

## Goals

1. Several teams plan different features at the same time on one hosted planner, each feature on
   its own branch.
2. A feature's specs and plans can be handed over as one branch that engineers pull and run.
3. Every feature appears in the planner, whether it lives on the base branch or on its own
   branch, without anyone telling the planner about it.

## Non-goals

- Pushing, fetching, opening pull requests or talking to GitHub at all. The user or the supervisor
  does that.
- Keeping feature branches current with the base branch (rebasing or merging it in).
- Running loom, initialising plans or merging work back for engineers.
- Branches for standalone plans: they stay on the checked-out branch.
- Any change to solo mode.
- Finishing or deleting a feature's branch from the planner.

## Anti-goals

- A planner action that pushes or otherwise reaches a remote.
- Moving the features that already live on the base branch onto branches of their own.

## Quality requirements

- **Creation feedback**: there is no time limit on creating the branch and worktree, but from the
  moment Write the vision is pressed the person sees that the branch is being created, then the
  vision once it is ready, or an error saying what failed. The button takes one press: further
  presses while creation runs do nothing, so a feature is never created twice.
- **Discovery feedback**: there is no time limit on noticing branches created or deleted outside
  the planner. When the planner notices one, the feature list updates for everyone without a
  reload, and people with a deleted feature's documents open are told it is gone.
- **Scale**: up to 50 feature branches with worktrees on one planner without slowing the feature
  list or document opening noticeably.
- **No lost edits**: the planner never deletes a branch and never discards uncommitted edits in a
  feature's worktree.

## Specification sections

The app parses only the table below: it reads the first Markdown table under this heading and
takes the section number from the first cell of each row (`01` maps to `section_01.md`).

| Number | Section | Covers |
| --- | --- | --- |
| 01 | Feature branches and worktrees | Creating a feature's branch and worktree at Write the vision, the `feature/<name>` name, the base it starts from, and where edits, settles, commits and project knowledge land. |
| 02 | Finding and listing features | Features on the base branch beside branch features, finding local `feature/*` branches automatically, which copy wins when both exist, and branches deleted outside the planner. |
| 03 | Handing over to the supervisor and engineers | What the planner leaves to the supervisor and engineers, what it shows them about each feature's branch, and the boundary with planner-collaboration's non-goal on branching. |

## Decisions

- **Hosted mode only.** Solo mode is unchanged: it keeps planning every feature on the
  checked-out branch. (Sections 01, 02, 03.)
- **The planner never pushes or opens pull requests.** The user, or in a hosted deployment a
  separate system called the supervisor, pushes branches. (Section 03.)
- **Branch created at Write the vision.** When an owner presses Write the vision at the end of a
  feature kickoff, the planner creates the branch and its worktree and writes the vision there.
  That is the moment the feature first exists on disk. (Section 01.)
- **Base and name.** The branch starts from the branch the planner's main checkout has checked out
  at that moment, and is named `feature/<name>`, so engineers find it by the feature's name.
  (Section 01.)
- **No syncing with the base branch.** Features write only under their own `doc/product/<name>/`
  and `doc/plans/<name>/`, so branches rarely conflict on documents. Claude sessions on a feature
  read the code as it was when the branch was made; engineers or the supervisor merge the base
  branch in when they want fresher code. (Sections 01, 03.)
- **Knowledge stays on the feature's branch.** Project knowledge that a Claude session records
  while working on a feature is written on that feature's branch and reaches the base branch when
  the feature does. Conflicts between features' knowledge are rare and merged by hand.
  (Section 01.)
- **Existing features stay where they are.** Features that already live on the base branch keep
  working there and stay in the feature list. (Section 02.)
- **Automatic discovery of local branches.** Every local `feature/<name>` branch that holds
  `doc/product/<name>/` appears as a feature, whoever created it; the planner makes its worktree
  when it needs one. Remote-tracking branches such as `origin/feature/<name>` are ignored, so the
  supervisor decides what appears by managing local branches and the planner never needs the
  network. (Section 02.)
- **The branch copy wins.** When a feature exists both on the base branch and on its own branch,
  for example after the branch was merged but not deleted, the planner shows the branch's copy,
  because that is where planning continues. Once the branch is gone it shows the base branch's
  copy. (Section 02.)
- **Branches deleted outside the planner.** When a feature's local branch is deleted, the planner
  drops its worktree and either shows the feature's base-branch copy or removes the feature from
  the list. People with its documents open see that the feature is gone, as they do for a deleted
  document today. (Section 02.)
- **No finish or delete action.** Ending a feature's branch belongs to the supervisor, as pushing
  does. (Sections 02, 03.)
- **Standalone plans get no branch.** They stay on the checked-out branch. (Section 01.)
- **The branch name is shown.** Each feature's page shows its branch name, so people know which
  branch to push or pull. (Section 03.)

- **This feature overrides planner-collaboration on branching.** The hosted planner now creates
  and works on branches: that is the point of this feature. The
  [planner-collaboration vision](../planner-collaboration/index.md#non-goals) non-goal
  "Branching, pushing or opening pull requests" now covers only pushing and pull requests, and
  in hosted mode the settle and "Commit changes" commits of
  [its section 09](../planner-collaboration/section_09.md#commits) go to the feature's own branch
  instead of the checked-out branch. Those two documents still carry the old wording and are to be
  brought in line with this decision. (Sections 01, 03.)

- **Ending a branch: the supervisor removes the worktree first.** Git refuses to delete a branch
  that is checked out in a worktree, so to end a feature the supervisor first removes the
  feature's worktree, then deletes the branch. The planner notices both and treats the feature as
  described under "Branches deleted outside the planner". The planner never releases a worktree on
  its own and offers no action for it, so ending a branch stays entirely with the supervisor. The
  operator documentation describes this order. (Sections 02, 03.)

# Action plan: after plan 1 completes

Order: plan 1, install, plan 2, install, plan 3, install, plan 4, install, plan 5, install. Status and reasons: [index.md](index.md).

On 2026-12-22 the operator delegated the install, run and `loom init` of this program to the orchestrating session: run `bash dev-install.sh` after each plan and answer `y` to its prompts (proceed, delete backups). `dev-install.sh` stops every loom process of your user (daemons in all repositories, the web UI), so run it only when no plan and no `loom pressure` is running.

## Before every plan from 2 on

1. The previous plan is merged. Update the status table in [index.md](index.md).
2. Install and restart:

   ```bash
   bash dev-install.sh
   ```

   Run `loom init` with the next plan only after steps 3 to 7, since the plan changes in them.
3. Remove the plan's comment markers, where its section below names them.
4. Verify with the installed binary:

   ```bash
   loom plan verify --strict doc/plans/execution-rebuild/<plan>.md
   ```

5. Read the briefs' code maps again against the tree and correct what moved. The plan's "Before this plan runs" section is the authority for these steps.
6. From a host shell, dry run: `loom plan verify --strict --dry-run <plan>`. Then a pressure round: `loom pressure <plan>`.
7. Commit the edited plan and briefs. `loom run` refuses an uncommitted plan.
8. Check that the codex and agy lanes are available and have quota, then `loom init <plan>` and `loom run`.

## After plan 1, before plan 2 (PLAN-verification-core.md)

- Plan 1 installs changed skills, template and hooks.
- Remove `#after-plan-1# ` (with its space). `rg -c '^\s*#after-plan-1# ' <plan> || echo 0` prints 0.
- Verify must report depth 3 and width 6, a reason on every row above the floor and a `dependency_why` on every deep edge.
- Run each stage's `before_stage` commands by hand. A failure means a name from plan 1 moved: fix the brief.
- The plan asks for `loom run -p 6`.

## After plan 2, before plan 3 (PLAN-compiled-plans.md)

- Remove `#after-plan-1# `.
- Check `doc/plans/briefs/compiled-plans/units-verify/later-plan-unit-blocks.md` against the unit blocks of plans 4 and 5. Their lanes were changed on 2026-12-21, after that file was written.
- During the first stage of this run, do plan 2's operator check: PLAN-verification-core.md, "After this plan is installed".

## After plan 3, before plan 4 (PLAN-native-units-and-admission.md)

- Remove both `#after-plan-1# ` and `#after-plan-3# `. `rg -c '^\s*#after-plan-[13]# ' <plan> || echo 0` prints 0.
- Do the same for `#after-plan-3# ` in plan 5, verify it and commit it (plan 3, step 7).
- This is the first time loom checks the unit lanes of plans 4 and 5. They were set by hand from plan 3's lane rule (a unit above the floor needs a reason, and a recorded risk or an open decision). If verify objects, compare with the rule as built.

## After plan 4, before plan 5 (PLAN-rebuild-cleanup.md)

- Plan 4's operator checks ("Operator checks after the run"): the subagent probe results in `loom status`, no alert about an untied Claude worker, and the failure text of the first real throttle.
- Bring plan 5's owned paths up to the tree (its step 4).
- Read `doc/evidence/execution-rebuild/cleanup/plan4-orphans.md`. If the unread non-test code exceeds 200 lines, six files, or includes a whole hook script or record kind, add the `cleanup-code` stage (its step 6).

## After plan 5

- Install once more. The installed template becomes every session's instruction file.

## Watch during the runs

- Native units stop at 25 minutes and several are estimated near 30. Expect follow-up units on the partial tree.

# dev-install.sh and the Running Daemon
>
> Daemon

## A Daemon Started During dev-install.sh Keeps the Old Binary (2026-10-27)

**What happened:** an adjudication spawn failed with "loom hook scripts in ~/.claude/hooks/loom are missing or differ from this loom build: _common.sh, spawn-guard.sh" although the operator had restarted the daemon after reinstalling. The daemon had started at 21:57:20; `install.sh` replaced the binary at 21:57:24 and `install-assets` rewrote the hooks at 21:57:25.

**Why:** `dev-install.sh` stopped the daemon before `cargo build`, then left it stopped. A daemon started during the build or install ran the binary still installed, so its embedded hooks no longer matched the ones written seconds later.

**Prevention:** stop the daemon after the binary and hooks are both installed. When the drift refusal appears, compare the daemon's start time with the binary's install time before assuming the hook files are wrong.

**Fix:** `dev-install.sh` runs its `pkill -x loom` block after `install.sh`.

## Installer process fixture must preserve executable dispatch

**What happened:** The development-installer regression copied `sleep` to a different basename; on a multicall coreutils system, both fixture processes exited before the assertion.

**Why:** The fixture assumed the executable did not dispatch by its invoked name.

**Prevention:** Use a test-owned process with explicit runtime arguments and verify it is alive before exercising installer behavior.

**Fix:** Run the Python interpreter with a sleep program in each checkout and wait for both child processes during cleanup.

## Reinstalling the operator's binary unasked

**What happened:** While diagnosing a stale dashboard bundle during a running plan, the agent started `dev-install.sh` on its own. The operator had asked only why the dashboard failed, and replied that they reinstall themselves. The attempt failed on a missing execute bit, so the binary did not change.
**Why:** The fix was treated as implied by the complaint. Installing replaces the binary and global configuration every session on the machine uses.
**Prevention:** Report the diagnosis and the install command. Run an install only on an explicit request.
**Fix:** The operator runs the install.

## dev-install.sh Stopped Killing the Daemon on a Review Finding

**What happened:** finding INT-03 of an external review (`doc/astra-code-review-2026-10-31.md`) rated `dev-install.sh`'s `pkill -x loom` CRITICAL because it signals every same-user loom process, not only this checkout's daemon. Commit `573f4f66` replaced the kill with a printed `loom stop && loom run` hint, bundled into an unrelated hooks commit. The operator had not asked for the change.
**Why:** the review's scope argument was applied without weighing the failure the kill exists to prevent: any daemon left running keeps the old binary and refuses spawns on hook drift (see the 2026-10-27 entry above). Killing every repository's daemon is the intended behaviour for a dev install.
**Prevention:** a review finding that reverses a behaviour recorded in a mistakes entry needs the operator's decision before it is applied. Keep installer behaviour changes in their own commit.
**Fix:** the post-install `pkill -x loom` block is restored; `scripts/tests/test_dev_install.py` asserts it runs after a successful install and never after a failed build or install.

## dev-install.sh ended a running loom pressure and the plan read as untested

**What happened:** Plans pressure-tested from the terminal on 2026-11-07 (`fewer-disputes`, `autonomous-recovery`) showed as Not pressure-tested in the planner. Their `loom pressure` runs had been killed by `dev-install.sh`'s `pkill -x loom` partway through. The signal handler exited 130 before `/address` and the record step, left `codex-PLAN-*.md` behind, and the orphaned foreground Claude `/pressure` session finished on screen, so the run looked complete.
**Why:** `pkill -x loom` stops every loom process, foreground drivers included, and the handler exited silently.
**Prevention:** Do not run `dev-install.sh` during a `loom pressure` run. The terminal driver's signal handler (`commands/pressure/terminal.rs` `retire_on_signal`) prints that the plan was not recorded and where the Codex review is. A leftover `doc/plans/codex-PLAN-<slug>.md` with no `## Pressure tests` section in the plan marks an interrupted run.
**Fix:** Re-run `loom pressure <plan>`.

## Rebuild-and-commit request read as rebuild-and-install

**What happened:** the operator said "rebuild it then" about a stale `web/dist` that had been left out of a commit. The agent ran `bun run build` and then started `dev-install.sh` unasked, which stopped at install.sh's confirmation prompt; the binary and global config did not change. The operator wanted the rebuilt bundle committed.
**Why:** the agent treated the binary install as part of "rebuild", repeating the earlier mistake of reinstalling unasked.
**Prevention:** "rebuild" means `bun run build` and, when the conversation is about committing, a commit of `web/dist`. Never run `dev-install.sh` without an explicit request to install.
**Fix:** the rebuilt `web/dist` was committed; the operator installs.

## Model-rename request read as rename-and-install

**What happened:** asked to update the codex model ids "so that codex through loom/claude code uses those models", the agent announced it would run `dev-install.sh` after the tests and commit. The operator had not asked for an install and stopped it before it ran.
**Why:** the purpose clause (installed hooks and skills must use the new ids) was taken as a request to install, the same error as the earlier unasked reinstalls in this file.
**Prevention:** a change request ends at the tree and, when asked, a commit. Never plan, announce or run `dev-install.sh` without an explicit install request; mention the command once if installed copies stay stale.
**Fix:** no install ran; the operator installs.

## dev-install.sh Killed the Daemon Mid-Spawn; Recovery Left the Stage Session in Spawning (2026-11-21)

**What happened:** `bash dev-install.sh` ran while a `loom run` daemon was starting three parallel stages. Its `pkill -x loom` stopped the daemon inside `TmuxBackend::spawn` after tmux, claude and the pid file existed but before the session record was saved with its PID and `Running`. The next daemon found the session alive through the pid file and re-registered the stale record unchanged, so `loom status` showed the executing contract session with no PID or context tokens while it worked normally.

**Why:** daemon-start recovery completed a lost launch only for merge resolvers (`merge_handler/resolver_recovery.rs::publish_recovered_launch`). The stage and contract path (`recovery_sessions.rs::current_session_is_orphan` → `orphan_adoption.rs::register_live_current_session`) registered a live `Spawning` record as it was.

**Prevention:** every recovery path that keeps a live session whose record is `Spawning` must finish the launch from the pid file: PID, worktree path, `Running`, saved. Restarting the daemon mid-spawn is a normal event (dev-install, `loom update`, crashes), not an edge case.

**Fix:** stage and contract recovery share the resolver's launch completion and persist the completed record; regression test in `orchestrator/core/recovery_sync_tests.rs`.

## Plan-verify check read as a reason to install

**What happened:** after fixing a `loom plan verify` lint in the tree, the agent started `dev-install.sh` so the PATH binary would carry the fix for the plan's re-verification. The operator stopped it during the compile; nothing was installed and no loom process was stopped.
**Why:** a stale personal note said to use `dev-install.sh` for binary installs, and the agent took needing the new binary as permission to install it.
**Prevention:** the agent never runs `dev-install.sh`. It finishes the work, checks a tree change with `loom/target/debug/loom` from the build when it must, and tells the operator when to install.
**Fix:** the install was stopped and the note corrected.

# Push And Ci Watch

> Unread push results, CI watches on unpushed commits, unchecked knowledge appends

## A Failed Push Was Reported as In Progress Because the CI Watch Was Chained Behind It

**What happened:** a main session ran `git push`, then a loop polling `gh run list --commit <sha>`, as one background command, and told the user the push was under way. The pre-push hook refused the push: its markdown lint had auto-fixed knowledge files edited after the commit (`Review the fixes, commit them, then push again`). The loop then polled for runs of a commit the remote never received and stayed silent for over an hour, until `git status -sb` showed `ahead 2`.

**Why:** the push result was written to a log nobody read before the watch started, and the watch treated "no runs for this commit" as "runs not started yet". Uncommitted markdown edits made after the commit were in the tree when the hook linted it.

**Prevention:** run the push as its own command and read its exit code and last lines before starting any CI watch; a watch for a commit's runs starts only after `git status -sb` shows the branch level with its remote. Commit or finish markdown edits before pushing, since the pre-push lint reads the working tree.

**Fix:** stop the stale watch, commit the pending work and the lint fixes, push, confirm the remote has the commit, then watch.

## A Knowledge Append Without the Strict Check Failed CI's Knowledge Check

**What happened:** an entry appended to `mistakes/ci-toolchain-and-cargo.md` took the file to 409 lines. The `Hook syntax` CI job runs `loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt` and failed with `tier-2 file is 409 lines, over the 400-line limit`, the only red job on a commit about to be tagged for release.

**Why:** the append was followed by `git diff --stat`, not by the check. Earlier appends in the same session had ended with a plain `loom knowledge check`, which printed `0 issue(s)` and was read as covering the later one.

**Prevention:** after the last knowledge write of a batch, and again before committing knowledge files, run the command CI runs: `loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt`. Before appending to a tier-2 file, read its line count; near 400, the entry goes to a narrower topic.

**Fix:** the entry moved to this topic, leaving `ci-toolchain-and-cargo.md` under the limit.

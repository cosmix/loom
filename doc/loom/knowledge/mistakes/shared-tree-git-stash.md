# Shared Tree Git Stash

> No git stash on a tree a background subagent is still editing

## Stashing the tree while a background subagent edits it

**What happened:** The main agent ran git stash and git stash pop on the shared working tree to check whether a test failed before its own edits, while a background subagent was still editing files in that tree.
**Why:** It wanted a quick baseline run and forgot the tree had a second writer.
**Prevention:** Never run git stash, checkout, restore or reset on a tree a subagent is still writing. For a baseline, read the committed file with git show or git grep against HEAD, or wait for the subagent to return.
**Fix:** The pop applied cleanly; the subagent's report is checked for edits that failed or went missing in that window.

## Staging before tests finish exposes files to a concurrent commit

**What happened** A concurrent plan commit included the staged Agy fix and its knowledge entry.

**Why** The checkout shares an index and the files stayed staged while tests compiled.

**Prevention** Finish verification first. Use a path-limited commit directly for tracked changes.

**Fix** Verify the committed paths and preserve the concurrent commit. Ask before rewriting shared history.

# Shared Tree Git Stash

> No git stash on a tree a background subagent is still editing

## Stashing the tree while a background subagent edits it

**What happened:** The main agent ran git stash and git stash pop on the shared working tree to check whether a test failed before its own edits, while a background subagent was still editing files in that tree.
**Why:** It wanted a quick baseline run and forgot the tree had a second writer.
**Prevention:** Never run git stash, checkout, restore or reset on a tree a subagent is still writing. For a baseline, read the committed file with git show or git grep against HEAD, or wait for the subagent to return.
**Fix:** The pop applied cleanly; the subagent's report is checked for edits that failed or went missing in that window.

# Planner Drafts

> Planner draft delete guard: empty .git above the root, fixture traps

## Committed guard read an empty .git above the root as a repository

**What happened:** tests under `plan_server::chat` (draft delete, kickoff fix and draft command tests) failed intermittently with "Cannot tell whether <path> is committed". Another program on the host was creating and removing an empty `/tmp/.git` directory every few seconds.

**Why:** the ancestor probe in `held_by_head` (`loom/src/plan_server/chat/drafts/delete.rs`) counted any `.git` entry at or above the root. Git walks past a `.git` directory it does not accept and exits 128, which the helper reports as an error, and `refuse_committed` refuses on an error.

**Prevention:** a probe for "is there a repository above this path" must rule out only what git itself can never open, and hand everything else to git so a mismatch fails closed. A test of a "broken repository" needs a fixture git discovers and refuses (`core.repositoryformatversion 99`); a `.git` holding only `HEAD` is walked past, so such a test depends on what sits above the temp directory.

**Fix:** `names_a_repository` rules out an absent entry and a `.git` directory with no `HEAD`; a file, a symlink, a directory holding `HEAD` and any stat error other than not-found go to git.

## Full suite started while a fix worker was still compiling

**What happened:** a full `cargo test` ran in the background while a fix worker rebuilt the crate. Ten unrelated tests failed with "No such file or directory" because the rebuilt target replaced the test binary the running suite re-executes (`loom-<hash> (deleted)`).

**Why:** the main agent started the suite to save time before the review fixes were in.

**Prevention:** outside a stage as inside one, run the full suite only when no worker that compiles is out; a run that overlapped a rebuild is void, whatever it printed.

**Fix:** the suite was rerun after the last code edit and passed.

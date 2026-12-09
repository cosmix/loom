# Model Routing Delivery

> git private-index rebuild and ls-tree cwd gotchas from the index-only merge

## A Private-Index Tree Rebuild Changed More Than the Edited Entry

**What happened:** a merge-tree result rebuilt through a private `GIT_INDEX_FILE` (`read-tree`,
`update-index`, `write-tree`) differed from the input beyond the one replaced file.

**Why:** `write-tree` drops empty subtrees in every directory the edit invalidates, and with
`core.splitIndex=true` the private index writes `.git/sharedindex.<sha>` into the repository.

**Prevention:** compare trees with `git diff-tree -t` (`-r --name-only` hides the subtrees), pass
`-c core.splitIndex=false`, or edit along the path with `mktree`.

**Fix:** `loom/src/git/merge/index_conflict.rs` passes `core.splitIndex=false` and checks that only
the index changed.

## `git ls-tree` Paths Are Relative to the Working Directory

**What happened:** a repository-relative tree lookup run from a subdirectory found nothing.

**Why:** `git ls-tree` reads pathspecs and prints paths relative to the cwd.

**Prevention:** pass `--full-tree`. In a mode-change fixture, `chmod` the file on disk before
`git add`; `update-index --chmod` leaves the checkout dirty and a later checkout refuses.

**Fix:** `index_conflict.rs::ls_tree` passes `--full-tree`.

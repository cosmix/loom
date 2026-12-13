# Host Git Routing

> Which git directory every host git call is pinned to, and what stays exposed

## Routing

`git/worktree/routing.rs::host_route` classifies the checkout from the filesystem before any git starts, and every runner call (`git/runner.rs`) and `WorktreeGit::discovered` goes through it:

- A managed stage worktree among the directory and its ancestors decides first, the outermost one, and git is pinned to its registered administrative directory. A `.git` entry between the directory and that worktree is an error, so a nested repository is never discovered and the stage's index is never pinned for it (a submodule or test repository inside a stage worktree gets no host git).
- The operator checkout is pinned in place to its captured identity (`git/worktree/pinned_in_place.rs`); a planted `commondir` is refused.
- Any other directory is discovered.

A caller whose environment names `GIT_DIR` keeps it: the runner skips routing. The runner neutralises program-naming config keys on every call (`git/runner/defaults.rs`, including `GIT_ALLOW_PROTOCOL=file`, because a repository `protocol.ext.allow=always` outranks `-c protocol.allow=never`). The operator path of `loom stage commit` is pinned too (`with_user_git`) and keeps the user's hooks enabled. A source-scan guard fails a new unrouted host git call.

## What Stays Unpinned or Exposed

- A checkout with no captured identity, and `user_git` in a stage worktree (the session's own CLI).
- Operator-global filter, merge and diff drivers fire on content a session wrote when a `.gitattributes` it lands selects them; ref and object stores are not quarantined.
- The operator's own git in a tampered checkout is not protected, and a signed commit is not treated as authentic.
- A relative `core.hooksPath`, or a `.git/hooks` script calling tracked files, runs stage work-tree content unsandboxed on the operator-path commit.
- On Linux the single-file deny detaches when host git renames `config`, `packed-refs`, `HEAD` or `index`.

## Open Suggestions

- `check_worktree_support` runs `git --version` twice; `WorktreeGit::work_tree()`'s doc is wrong for `discovered(subdir)`.
- Every runner call in a stage worktree prepares a scratch administrative directory; its wall-time cost on merges is unmeasured.
- A pinned hook run uses a private `GIT_DIR` under `<repo>/.loom`, so a `core.hooksPath` set through an `includeIf` pattern naming `.git` no longer applies and hooks are skipped silently.
- An operator-path hook that creates a directory under `git rev-parse --git-dir` fails the commit with "loom publishes only files".
- `scratch_admin_files.rs::swap` reads the whole private index (up to 1 GiB) into memory.
- The graph-answer lookup thread dropped at its 1 s bound never drops its `ScratchAdmin`, leaving an index copy in `$TMPDIR` per slow identifier search.

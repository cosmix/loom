# origin-check: plan verify warns about a reachable entry that cannot pass

Read `common.md` beside this file first.

**Defect.** `loom plan verify` checks only that a `reachable` entry's fields are not blank. An origin the source graph cannot walk out of is found after the stage has finished its work, at completion, and costs a dispute.

**Owns:** `loom/src/verify/goal_backward/reachable_origins.rs` (new), `loom/src/verify/goal_backward/reachable_origins_tests.rs` (new), `loom/src/verify/goal_backward/reachable.rs`, `loom/src/verify/goal_backward/mod.rs`, `loom/src/plan_check/report.rs`.

**Design.** Call the check from `plan_check::report::verify_path` only, never `verify_text`: the planning server calls that one on every edit. Push findings to `warnings.structural`, so `--strict` fails them. Warn for an entry only when ALL hold:

1. The plan is version 2, and the stage and every one of its transitive dependencies list `files`. Their union is the write set. A dependency without `files` may write anything, so stay silent.
2. `exact_matches(from)` (in `reachable.rs`; make it `pub(super)`) is not empty, in a language with an extractor, and the write set names no file that does not exist yet and shares its file name with a match: a stage that adds a second binary brings its own `main`.
3. A forward walk from every match over `REACHABLE_KINDS` at the entry's `min_confidence`, a candidate edge counting as the checker's `Step::confidence` counts it, reaches no match of `symbol`.
4. No reached node, the origins included, lies in a file of the write set. Try each entry as written and joined to `working_dir`; a literal directory matches as a prefix.
5. No unresolved or candidate edge out of a reached node names the last segment of `symbol`, or a definition located in a file of the write set: that edge could bind once the stage has done its work.

Never warn merely because no path exists: `symbol` usually does not exist yet, and conditions 4 and 5 are what make the warning sound. Message: name the stage, the entry index, `symbol` and `from`, say no edge leads out of `from` toward the files the stage may write, and give the command `loom map --impact <a sibling already wired the same way>` to find an origin that works, or list the file of a new origin by its literal path.

Build the graph once per run with `worktree_graph.rs::build_for_worktree(repo_root)`, and only when an entry passes conditions 1 and has a `from`. A build error (a repository with no commit, for one) is a note, never an error: `loom/tests/planning_guidance_contracts.rs` verifies the plan template in such a repository. A degraded graph is used and noted.

**Tests**, on small graphs as `reachable_tests.rs` builds them: a dead-end origin with `files: [src/feature/**]` warns once; the same plan is silent when a dependency's `files` hold the origin, when `from` does not exist, when an unresolved call names the symbol, when the path already exists, when a dependency lists no `files`, and when the stage lists a new `src/bin/x/main.rs`.

**Contract file (never write):** `loom/tests/reachable_origin_contracts.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib verify::goal_backward::` and `... --lib plan_check::` pass.

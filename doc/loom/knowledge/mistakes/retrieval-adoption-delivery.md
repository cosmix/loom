# Retrieval Adoption Delivery
>
> Prior tests, contract fixtures, layering, size pins, prober scratch, guard rows

## A Prior Test Compared Scores Across Corpora of Different Sizes

**What happened:** `context/rank/tests_prior.rs` compared scores across chunk sets of different sizes and asserted a default-prior score above zero. Two tests failed deterministically at integration-verify.

**Why:** BM25 IDF depends on corpus size (3 chunks against 2), and the default `knowledge_curated_prior` of 5.0 exceeds a one-chunk fixture's whole score (about 0.29), so the score clamped to 0.

**Prevention:** calibrate a prior test against a zero-prior baseline over the SAME chunk set, and zero every prior not under test.

**Fix:** per-corpus baselines, and the curated prior zeroed in the plans-directory test.

## A Contract Passed on a Clean Tree That a Stage Session Never Has

**What happened:** the contract `quick-find-all-leaves-readonly-cache-alone` was green against code that still rebuilt the graph in memory, because `loom map` reuses the overlay quietly on a clean tree.

**Why:** a stage session's tree is always dirty and its whole `.loom` is write-denied, which is where the rebuild and its warning happen.

**Prevention:** a contract about a read-only path edits a tracked file after the build (the contract edits a tracked web source file) and locks every directory under `.loom` (0555), not only `.loom/cache`.

**Fix:** the contract was changed that way before the implementation stage.

## A "Writes Nothing" Doc Comment Hid a Write Under `.loom/work`

**What happened:** `map::quick` documented that it writes nothing, yet `working_tree()` reached `WorktreeGit::pinned_checkout`, whose `ScratchAdmin::prepare` created `.loom/work/pinned-git/.tmpXXXX` on every git call whenever the state directory was writable (confirmed with strace).

**Why:** the test checked the context cache only, and the writer sat three calls below the function.

**Prevention:** a "writes nothing" test lists every directory the process could create, `.loom/work/pinned-git` included, with the state directory writable.

**Fix:** the quick path builds its private `GIT_DIR` in the system temp dir (`WorktreeGit::with_scratch_in_system_temp`); the pin is unchanged. A lookup abandoned at its bound can leave that directory ([Knowledge Retrieval Reach](../concerns/knowledge-retrieval-reach.md)).

## `graph-answer` Read `Word.value` and Dropped Substitutions

**What happened:** pattern extraction read `Word.value`, which drops `$(..)` and backtick substitutions, so `rg "$(cmd)Name"` was treated as a search for `Name`.

**Why:** the lexer's `value` is the literal text only; `substitutions` and `expands` carry what it left out.

**Prevention:** check `word.substitutions` before trusting `value` as the literal pattern.

**Fix:** `pattern_argument` in `graph_answer/pattern.rs` stays silent when any word up to the pattern holds a substitution; one after the pattern is taken to be a path.

## A New Library Call Broke the Layering Contract

**What happened:** the integration-verify gate failed `layering_contracts::only_cli_and_commands_import_commands`: `map/quick.rs` needed the env-derived overlay scope and referenced `crate::commands`.

**Why:** `HookTarget` lived under `commands/hook`, and library code below `commands` may not import it.

**Prevention:** run the layering contract when a new module in `map`, `context` or `hooks` needs a type that lives under `commands`; move the type down instead of importing up.

**Fix:** `HookTarget` moved to `context/hook_target.rs` (it depends only on `context`, `fs` and `validation`).

## Ceilings Pinned to the Exact Size Failed When a Brief Assumed the Text Fit

**What happened:** the KNOWLEDGE-FIRST paragraph (+170 bytes) took `generate_stable_prefix` to 8,219 bytes against a ceiling of 8,192, and the stable-plus-semi-stable floor to 10,509 against 10,350 (about 11 bytes of headroom, so trimming the paragraph could not fit). The brief assumed both fit. A later trim to make room dropped rule phrases that integration-verify had to restore.

**Why:** the prefix and floor ceilings equal their current sizes; only the template and skill ceilings are budgets.

**Prevention:** measure the added bytes against the ceiling in the brief, and send an overrun back to the orchestrator as an operator decision. Same family as [A Doctrine Addition Broke a Size Pin](review-remediation-stage-practice.md).

**Fix:** the ceilings moved by exactly the overrun and the trimmed rule phrases were restored ([Doctrine Blocks](../patterns/doctrine-cross-surface.md)).

## A Prober Wrote a Build Log to the Scratch Root

**What happened:** `loom-logic-prober` wrote a cargo build log to `$LOOM_SCRATCH_DIR` instead of its `probe/` subdirectory and had to delete it.

**Why:** it reused Rule 14's log-path template, which targets the scratch root.

**Prevention:** in a probe run every redirect goes to `$LOOM_SCRATCH_DIR/probe/`; the scratch root holds relay tickets only.

## `loom check` Started While the Fix Worker Still Had Background Work

**What happened:** the orchestrator started `loom check --criterion 0` after the fix worker's `SubagentHandback` and a `loom subagents watch` exit 0, while the harness reported the worker still waiting on its own background work.

**Why:** handback plus watch exit 0 was taken as proof the worker was done.

**Prevention:** when the task notification says a worker is waiting on its own background work, `TaskStop` it and confirm it stopped before any `loom check`.

## Formatting Named Files With `cargo fmt --manifest-path` Is Blocked for a Subagent

**What happened:** `subagent-verify-guard` blocked `cargo fmt --manifest-path loom/Cargo.toml -- <files>` as project-wide verification.

**Prevention:** format named files with `rustfmt --edition 2021 <paths>` (the edition is in `loom/Cargo.toml`).

## Adding a Guard Row Breaks the Drift Test's Row Count

**What happened:** `fs::permissions::drift::tests::a_changed_guard_binary_path_is_reported_as_drift` pins the number of Loom guard rows in `PRE_TOOL_HOOKS`; registering `graph-answer` for Bash and for Grep raised it from 9 to 11.

**Prevention:** a brief that adds a `PRE_TOOL_HOOKS` row names that test (`fs/permissions/drift/tests.rs`) as a file to update, and a new field on a `pub(crate)` struct such as `PackRequest` names every construction site (`rg -n 'PackRequest \{'`) in some worker's territory; the `changed_paths` field broke literals in files no worker owned ([macOS Boundary Delivery](native-macos-delivery.md) records the same shape).

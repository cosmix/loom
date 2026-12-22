Read doc/plans/briefs/compiled-plans/common.md in full first, then this brief.

# w3-claims: the claim-check signatures with stub bodies

Lane: agy neon (gemini-4-neon), effort high; common.md rule 13 binds you. About 18 minutes. Wave 2: start after w1-types returns, because `UnitSpec` and `WaivedPath` must compile.

## What you build and why

Decision U4 and rule 11 of common.md. Stage `plan-claims` fills the bodies of two checks (D3.3 path and symbol claims resolve, D3.4 consumers of a changed symbol are owned); stage `stage-start-claims` calls the same signatures from the daemon against one stage's units in a stage worktree, with a fake `TreeView` in its tests; `loom plan verify` calls them for a whole plan. You write the types, the trait, the signatures and stub bodies that fail loudly. Nothing a plan without units does reaches them: no caller exists in this stage.

## Files you own (exhaustive)

- loom/src/plan/claims/mod.rs
- loom/src/plan/claims/tests.rs (new; declared in mod.rs as `#[cfg(test)] mod tests;`)
- loom/src/plan/mod.rs (the main agent's two foundation lines only; edit nothing else in it)

`pub mod claims;` in `plan/mod.rs` and the `//!` first line of `mod.rs` were added by the main agent.

## Code map (read at d1f0d20c6; read again at the stage base; report a name that moved)

| File | Symbol | Note |
| --- | --- | --- |
| plan/schema/validation/base_tree.rs | `HeadTree` (`pub(crate)`; `new`, `files`, `content`) | the existing tracked-tree reader; `content` spawns one git process per file, so plan-claims will not scan with it. Not used here |
| plan/schema/mod.rs | `UnitSpec`, `WaivedPath` | re-exported by w1 |
| context/lexical.rs | `whole_term_ranges`, `contains_whole_term` | ASCII word boundaries; plan-claims decides about reuse |

## Pinned signatures (copy exactly; plan-claims, stage-start-claims and the contract session compile against them)

```rust
// loom/src/plan/claims/mod.rs
use std::path::{Path, PathBuf};
use anyhow::Result;
use crate::plan::schema::{UnitSpec, WaivedPath};

/// Text of a tree the claim checks read: tracked files at one commit.
pub trait TreeView {
    /// Every tracked file, repository-relative, `/` separated, sorted.
    fn tracked_files(&self) -> Result<Vec<String>>;
    /// Tracked files holding `word` as a whole word (ASCII word boundaries, case sensitive), sorted, each once.
    fn files_holding_word(&self, word: &str) -> Result<Vec<String>>;
    /// Whether `path` is a tracked file or a directory holding a tracked file.
    fn exists(&self, path: &str) -> Result<bool>;
}

/// The tree view over a repository root at HEAD: the plan's checks use it, and so does the daemon
/// with the root of a stage worktree (its HEAD is the stage branch tip).
pub struct GitTree { root: PathBuf }
impl GitTree {
    pub fn at_head(root: &Path) -> Result<GitTree>;        // real: stores the root, runs nothing
}
impl TreeView for GitTree { /* the three methods are stubs */ }

/// One stage's units as the checks read them.
#[derive(Debug, Clone, Copy)]
pub struct StageUnits<'a> { pub stage_id: &'a str, pub units: &'a [UnitSpec], pub waive: &'a [WaivedPath], pub exempt_paths: &'a [String] }   // units: their owns entries already mapped to the repository root by the caller; exempt_paths: paths that something other than a unit writes, so a path claim under one resolves: the stage's contract files and harness globs (the contract writer) and the plan's regenerated globs (a command)

/// Text a path claim is read from: the plan file or a brief.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimText { pub source: String, pub text: String }   // source: the repository-relative path of the file

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimKind { Path, Brief, ChangesSymbol, CreatesSymbol, Consumer }

/// A claim that does not resolve (D3.3); an error in `loom plan verify`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimFailure { pub kind: ClaimKind, pub stage_id: String, pub unit_id: String, pub claim: String, pub reason: String }

/// A changed symbol's consumer no unit owns and no `waive` lists (D3.4); a warning of its own bucket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimWarning { pub kind: ClaimKind, pub stage_id: String, pub unit_id: String, pub claim: String, pub reason: String }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConsumerReport { pub warnings: Vec<ClaimWarning>, pub notes: Vec<String> }

/// D3.3 (P2, P3): `plan` is every stage of the plan with units, the claims of
/// `only_stage` are checked (`None`: every stage). The `source` of every text is left out of the symbol hits, so the
/// caller passes the plan file and all its inputs. `unit_id` is empty for a path claim read from the plan file.
pub fn resolve_claims(tree: &dyn TreeView, plan: &[StageUnits<'_>], only_stage: Option<&str>, texts: &[ClaimText]) -> Result<Vec<ClaimFailure>>;

/// D3.4 (P4, P5): for each `changes` symbol of the checked stages, the tracked files that hold it and are
/// owned by no unit of `plan` and waived by no `waive`; `excluded` lists files that are never consumers
/// (the plan file and its briefs). `notes` holds the P5 "ask for the qualified form" lines.
pub fn unowned_consumers(tree: &dyn TreeView, plan: &[StageUnits<'_>], only_stage: Option<&str>, excluded: &[String]) -> Result<ConsumerReport>;
```

Visibility: every item `pub`. `GitTree` and its field stay as written (the field is read by the stub messages, so the lint stays quiet). Derive nothing else.

## Steps

1. Replace the `//!` line of `mod.rs` with a module doc: claim checks of a plan's units; signatures pinned by stage `compiled-skeleton`; stage `plan-claims` replaces the stub bodies.
2. Write the items above. One private `const STUB: &str = "replaced by stage plan-claims";` and one private `fn stub(what: &str) -> anyhow::Error { anyhow::anyhow!("{what} is not built yet: {STUB}") }`. Each stub body returns `Err(stub("<function>"))`; the three `GitTree` methods use `stub("GitTree::tracked_files")` and so on, and read `self.root` in the message: `anyhow::anyhow!("{what} at {}: {STUB}", self.root.display())` through a second small private function so the field is read. Entry points name their parameters with a leading underscore.
3. `GitTree::at_head` is real: `Ok(GitTree { root: root.to_path_buf() })`.

## Tests to write (`claims/tests.rs`)

- `both_entry_points_fail_loudly_until_plan_claims_fills_them`: a `FakeTree` (a struct holding a file list, implementing `TreeView` for real) is passed as `&dyn TreeView` to both functions with one Python-flavoured unit (`owns: ["src/store/load.py"]`, `changes: ["load_store"]`, lane `Haiku`); each result is `Err` and its text holds `replaced by stage plan-claims` and the function name. Rejects a stub that returns `Ok(vec![])`, which would let a plan with unresolved claims verify clean.
- `the_git_tree_view_fails_loudly_too`: `GitTree::at_head` of a temporary directory is `Ok`; each of the three methods is `Err` holding `replaced by stage plan-claims`.
- `findings_carry_the_unit_the_stage_the_claim_and_the_reason`: build a `ClaimFailure` and a `ClaimWarning`, clone and compare them; `ConsumerReport::default()` is empty.
- `the_trait_is_object_safe_and_takes_a_fake`: a function taking `&dyn TreeView` accepts `FakeTree`; `tracked_files` and `exists` of the fake answer as written. Rejects a generic method on the trait.

Mark in a comment above the two loud tests: stage `plan-claims` deletes both when it fills the bodies.

## Checks

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/plan/claims/mod.rs loom/src/plan/claims/tests.rs
cargo test --manifest-path loom/Cargo.toml --lib plan::claims
```

## Traps

- Rule 11: a stub holds the text `replaced by stage plan-claims` and fails; no `unimplemented!`, `todo!` or `panic!` (a panic is not an error a caller can report).
- `loom/tests/maintainability.rs` counts functions over 50 lines; the file stays far below.
- `TreeView` returns `anyhow::Result` so the daemon can report a failed git call as "unchecked" (decision C1) without a panic.
- No language, extension or layout assumption in any name or comment.

## Report

Files changed, compile and test tails, any name that moved. Left for plan-claims: delete the two loud tests and the same-named contract `claim_stubs_fail_loudly` in `loom/tests/compiled_skeleton_contracts.rs`.

Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `contract-freeze`, worker `w2-base`, lane opus. Builds decisions F1 (red proved at the stage's base, in a kept checkout of the base), D1 (directory), D2 (provisioning), D3 (overlay), D4 (restore and reuse), D5 and D6 (no new code; stated for the worker's reading). Why opus: writer-authored code runs on the host in a kept checkout. The overlay must never carry implementer bytes, and the checkout must never be the one `loom check --at-base` keeps. Wave 2: you start with `w3-binding`, `w4-rule` and `w5-request`, after `w1-extract` has returned. `w3-binding` calls the signatures below while you fill them; do not change them.

## Files you own

- `loom/src/host_verify/freeze_base.rs` (new, or the stub file the stage's main agent declared with `unimplemented!` bodies; replace the bodies)
- `loom/src/host_verify/tests_freeze_base.rs` (new)
- `loom/src/host_verify/freeze_base_lay.rs` (the one-line file the main agent declared: the overlay apply goes here when it would push `freeze_base.rs` past 400 lines; otherwise it keeps its one doc line)
- `loom/src/host_verify/child_base.rs` (one visibility change)
- `loom/src/stage_cache/base_checkout.rs` and `loom/src/stage_cache/base_checkout_tests.rs`
- `loom/src/stage_cache/cleanup.rs` and `loom/src/stage_cache/cleanup_tests.rs`
- `loom/src/verify/criteria/confine_seatbelt.rs` and `loom/src/verify/criteria/confine_seatbelt_network_tests.rs` (the stage-run deny of the new directory)

Read only: `loom/src/host_verify/mod.rs` (the stage's main agent declares `mod freeze_base;`, `mod freeze_base_lay;` and the test module `tests_freeze_base` there before any worker starts; you do not edit it), `loom/src/verify/impact_tests/base.rs` (`BaseCheckout`), `loom/src/verify/impact_tests/base/prepare.rs` (`provision_base`), `loom/src/verify/contracts/collection/mod.rs` (`ScaffoldEdit`, `ScaffoldModule`, `stage_scaffold`), `loom/src/fs/safe_read.rs`, `loom/src/host_verify/tests_child_base.rs` and `loom/src/stage_cache/base_checkout_tests.rs` (git fixtures to reuse), `loom/src/verify/contracts/frozen_set.rs` (the size bound its reads use).

## Code map (read at 3d7d3271f)

- `stage_cache/base_checkout.rs` (273 lines): `BASE_CHECKOUT_PARENTS = ["loom", "stage-base"]`; `BaseDirs { checkout: PathBuf, cache: StageCache }`; `ensure_base_dirs(cache, base)` validates `base`, makes `cache.ensure_below(&BASE_CHECKOUT_PARENTS)`, **removes every entry of that directory except `base` and `cache-<base prefix>`**, then makes the base's `StageCache` with `parents = BASE_CHECKOUT_PARENTS + stage name`; `keep(dir, common, commit) -> Result<bool>` reuses a clean checkout or deletes and refills; private `fill`, `is_clean_at`, `plumbing`, `checked` run git with `GIT_DIR` = common dir, `GIT_WORK_TREE` = checkout, `GIT_INDEX_FILE` = a private index; `write_git_file`, `present`, `remove`. The module doc states the threat model; extend it with the new parent.
- `stage_cache/cleanup.rs`: `remove_stage_cache(cache)` runs `remove_below(cache, &PARENTS, "stage cache")` and `remove_below(cache, &BASE_CHECKOUT_PARENTS, "stage base checkouts")`, then returns the first error.
- `verify/criteria/confine_seatbelt.rs`: `process_cache_bases()` returns `[<cache base>/loom/stage-cache, <cache base>/loom/stage-base]` (the second through `BASE_CHECKOUT_PARENTS[1]`); `provision_network_rules` denies Unix sockets below each.
- `host_verify/child_base.rs`: `run` (the `--at-base` job); `provision_kept_checkout(work_dir, short, checkout: &BaseCheckout, cache: &StageCache) -> Result<()>` is private (reads the provision snapshot, calls `provision_base`); `base_dirs(work_dir, stage_id, base)` calls `ensure_base_dirs(&stage_cache_for(work_dir, stage_id)?, base)`; `SHORT_COMMIT = 12`.
- `verify/impact_tests/base.rs`: `BaseCheckout::kept(dir, worktree, commit)` (kept on drop, `reused()`), `root()`; `BaseCheckout::common_dir` is private there.
- `verify/contracts/collection/mod.rs`: `pub enum ScaffoldEdit { Declare { path, module: ScaffoldModule }, CreateRoot { paths, modules } }`, `ScaffoldModule { name, test_only }`; `stage_scaffold(repo, worktree_root, working_dir, base, contracts)` derives the edits, paths relative to `working_dir`. No function applies an edit to a file today; you write the one the freeze needs.
- `fs/safe_read.rs`: `read_bounded_no_follow(path, max_bytes) -> Result<Vec<u8>>`.

Read this map again at the stage base before the first edit. Anchor by symbol, never by line number, and report a name that moved. If plan 2 changed `provision_kept_checkout` or `BaseCheckout::kept`, call the symbol as it stands.

## Pinned signatures

```rust
// loom/src/stage_cache/base_checkout.rs
pub const FREEZE_CHECKOUT_PARENTS: [&str; 2] = ["loom", "stage-freeze"];
pub fn ensure_freeze_dirs(cache: &StageCache, base: &str) -> Result<BaseDirs>;

// loom/src/host_verify/freeze_base.rs
pub(super) struct Overlay { pub path: String, pub bytes: Vec<u8>, pub sha256: String }
pub(super) struct FreezeCheckout { checkout: BaseCheckout, cache: StageCache, overlaid: Vec<String> }
impl FreezeCheckout {
    pub(super) fn prepare(work_dir: &Path, stage: &Stage, base: &str) -> Result<FreezeCheckout>;
    pub(super) fn lay(&mut self, files: &[Overlay], scaffold: &[ScaffoldEdit]) -> Result<()>;
    pub(super) fn run_root(&self, working_dir: &str) -> PathBuf;
    pub(super) fn cache(&self) -> &StageCache;                                   // the freeze's own build cache, BaseDirs.cache
    pub(super) fn moved(&self, files: &[Overlay]) -> Result<Vec<String>>;       // overlaid files whose bytes a run changed
    pub(super) fn restore_base(self) -> Result<()>;
}
pub(super) fn read_overlays(worktree: &Path, paths: &[String]) -> Result<Vec<Overlay>>;
```

You may add private fields to `FreezeCheckout` (the common git directory, the commit). Nothing else about the signatures changes. `Overlay.path` is relative to the repository root, '/'-separated. `scaffold` edits carry paths relative to the stage's working directory, as `stage_scaffold` returns them; `lay` takes the working directory from nowhere, so `prepare` stores `stage.working_dir` in the struct and `lay` joins it.

## Steps

1. `base_checkout.rs`: add `FREEZE_CHECKOUT_PARENTS`. Turn the body of `ensure_base_dirs` into a private `ensure_dirs_below(cache, parents: &[&str], base)`, replacing both uses of `BASE_CHECKOUT_PARENTS` in it by `parents`. `ensure_base_dirs` calls it with `&BASE_CHECKOUT_PARENTS`; `ensure_freeze_dirs` with `&FREEZE_CHECKOUT_PARENTS`. Same validation, same removal of other bases, same 0700 no-follow creation. Extend the module doc: the freeze checkout lives at `<cache base>/loom/stage-freeze/<name>/<base>` with its cache at `<name>/cache-<base prefix>`, a third parent, because `ensure_base_dirs` deletes every sibling of the current base and the `--at-base` checkout must carry nothing of the stage.
2. `cleanup.rs`: in `remove_stage_cache` run a third `remove_below(cache, &FREEZE_CHECKOUT_PARENTS, "stage freeze checkouts")` beside the base one, all three run even when one fails, first error returned. Update the doc comment.
3. `confine_seatbelt.rs`: `process_cache_bases` returns a third path, `stage_caches.with_file_name(FREEZE_CHECKOUT_PARENTS[1])`; update its doc comment and the `provision_network_rules` doc if it lists the directories. Import `FREEZE_CHECKOUT_PARENTS` beside `BASE_CHECKOUT_PARENTS`. In `confine_seatbelt_network_tests.rs`, where the test at the `stage-base` join asserts the deny, assert `stage-freeze` likewise.
4. `child_base.rs`: `provision_kept_checkout` becomes `pub(super)`. Nothing else changes; the failure text stays.
5. `freeze_base.rs`:
   - `read_overlays(worktree, paths)`: for each path refuse an empty path, an absolute path, any `..` or `.` component and a NUL; read it with `read_bounded_no_follow(&worktree.join(path), MAX)` (MAX is the bound `frozen_set.rs` uses for a frozen file; share its constant if it is nameable, else copy its value with a comment naming the source); hash with `crate::utils::sha256_hex`. Missing file is an error naming the path. One read per file; the same `bytes` are what `lay` writes and what `sha256` hashes.
   - `prepare(work_dir, stage, base)`: `locate(work_dir, stage)` (`crate::stage_service::contracts::locate`) for the worktree root; `ensure_freeze_dirs(&stage_cache_for(work_dir, &stage.id)?, base)`; `BaseCheckout::kept(&dirs.checkout, &site.worktree_root, base)`; then `provision_kept_checkout(work_dir, &base[..12], &checkout, &dirs.cache)` through `super::child_base` (take the short form as `child_base::run` does, guarding a base shorter than 12). A provision failure is returned as `Err` with the existing text, and a checkout that cannot be made as `the stage's base <short> could not be checked out: <cause>`: both start with `BASE_UNAVAILABLE_MARK` (`verify/contracts/freeze.rs`), by which `freeze_refuse.rs` (w4-rule) returns the run to the writer. Add no context in front of them. Keep `common_dir` and `base` in the struct for restore (call `git rev-parse --path-format=absolute --git-common-dir` as `BaseCheckout` does, through `crate::git::runner`; if a shared helper is cheaper, make `common_dir` in `verify/impact_tests/base.rs` `pub(crate)` and report the edit).
   - `lay(files, scaffold)`: write each overlay's `bytes` to `<checkout>/<path>`. Walk the path component by component from the checkout root: a component that exists must be a real directory (`symlink_metadata`, no link followed), a missing one is created with `create_dir` (0700-style default is fine; loom makes it); the file is opened with `O_NOFOLLOW | O_CREAT | O_TRUNC` and written; a link at the file or any parent is an error. Push each path to `overlaid` before writing it. Then apply each scaffold edit to the checkout's base copy: `Declare` appends one line `mod <name>;` (preceded by a line `#[cfg(test)]` when `test_only`) to `<working_dir>/<path>`, ending the file with a newline first if it lacks one; `CreateRoot` creates `paths[0]` (parents made as above) holding the declarations of its `modules`, one per line in the same form. Scaffold paths are pushed to `overlaid` too. The worktree copy of a scaffold target is never read. An edit whose target is itself among `files` (a harness glob that covers `src/lib.rs`, say) is skipped, a `CreateRoot` when any of its `paths` is: the bound bytes already hold the writer's declaration, and a second `mod` line would not compile.
   - `run_root(working_dir)`: the checkout root joined with `working_dir` (the root itself when empty).
   - `cache()`: the cache `prepare` made. The contracts run with it and never with the stage's cache, which the implementers write.
   - `moved(files)`: re-read each overlay's path in the checkout, no-follow and bounded as `read_overlays` reads, and return the paths whose sha256 differs or that are gone. The caller asks after the contracts ran and before `restore_base`: a contract that rewrites a harness file would otherwise change what the next contract runs on.
   - `restore_base(self)` (keep the name: a call through a value is found in the source graph by its name alone, and more than eight functions are called `restore`): always attempts every path, returns the first error. For each `overlaid` path: tracked at the base (`git cat-file -e <base>:<path>`, run with `GIT_DIR` and `GIT_WORK_TREE` as `base_checkout.rs` does) is rewritten from the base blob: `read-tree <base>` into a private index in a scratch directory, then `checkout-index --force -- <path>`; an untracked one is removed with `remove_file` after the same no-follow walk (a link at a parent is an error). Empty directories left behind stay. Put the git helpers in `base_checkout.rs` as one `pub(crate) fn restore_paths(dir: &Path, common: &str, commit: &str, paths: &[String]) -> Result<()>` beside `keep`, so they reuse `plumbing` and `checked`; `FreezeCheckout::restore_base` calls it.
   - File size: keep `freeze_base.rs` under 400 lines and each function under 50; split the overlay apply into `freeze_base_lay.rs`, which the main agent already declared in `host_verify/mod.rs`, if it grows past that, and report it.
6. Module docs of `freeze_base.rs`: the threat model in four sentences (what is read, what is run, where, what restore keeps).

## Tests

`loom/src/host_verify/tests_freeze_base.rs`. Every test runs over two fixtures built in a temporary git repository with one base commit: a Python project (`pkg/__init__.py`, `tests/test_new.py` as the contract path) and a Rust crate (`Cargo.toml`, `src/lib.rs`, `tests/new.rs` as the contract path, and `src/lib.rs` as a scaffold `Declare` target). Reuse the repository fixture helpers of `tests_child_base.rs` and `base_checkout_tests.rs`. A test that needs confinement skips with the helper `tests_freeze.rs` uses (`confinement_unavailable`) only if it runs a confined command; these tests run none.

- `freeze_dirs_survive_an_at_base_run`: make the freeze dirs for a base, write a marker in the checkout, call `ensure_base_dirs` for the same stage and base; the marker is still there. Rejects: placing the freeze checkout under `stage-base`.
- `overlay_writes_the_bytes_read`: `read_overlays`, then change the worktree file, then `lay`; the checkout file holds the bytes read and `Overlay.sha256` is their hash. Rejects: a second read of the worktree at lay time.
- `scaffold_edit_touches_only_the_base_copy`: the worktree's `src/lib.rs` holds an extra implementer line; after `lay` with a `Declare` edit the checkout's `src/lib.rs` is the base text plus the declaration only. Rejects: copying a scaffold target from the worktree.
- `restore_leaves_a_clean_checkout`: `lay` then `restore_base`; `BaseCheckout::kept` on the same directory reports `reused()`, the tracked file equals the base blob and the untracked contract file is gone. Rejects: a restore that skips the tracked or the untracked half.
- `overlay_refuses_a_link`: a symlink as the contract path in the worktree makes `read_overlays` fail; a symlinked directory inside the checkout on the overlay path makes `lay` fail and writes nothing through it. Rejects: following a link.
- `overlay_refuses_an_escaping_path`: `../x` and `/etc/x` fail in `read_overlays`.
- `a_scaffold_edit_of_an_overlaid_file_is_skipped`: the overlay holds `src/lib.rs` with the line `mod contract_tests;`, and the edits hold a `Declare` of that module in it: after `lay` the checkout's file equals the overlay's bytes. Rejects a second declaration.
- `moved_names_a_file_the_run_changed`: after `lay`, append a line to one overlaid file in the checkout and delete another: `moved` returns both and no third. Rejects a check of the worktree copies.

In `base_checkout_tests.rs`: `ensure_freeze_dirs` makes `stage-freeze` as a sibling of `stage-base`, 0700, refuses a link at it. In `cleanup_tests.rs`: `remove_stage_cache` removes the freeze directory of the stage and leaves another stage's.

## Checks to run

```bash
cd loom && cargo build 2>&1 | tail -30
cd loom && cargo test --lib host_verify::tests_freeze_base 2>&1 | tail -20
cd loom && cargo test --lib stage_cache 2>&1 | tail -20
cd loom && cargo test --lib host_verify::tests_child_base 2>&1 | tail -20
cd loom && cargo test --lib verify::criteria::confine::host::seatbelt::network 2>&1 | tail -10
```

Format each touched file with `rustfmt --edition 2021 <file>`.

## Traps

- `ensure_base_dirs` removes every sibling of the current base (module doc and the loop in its body). A freeze directory under `stage-base/<name>/` is deleted by the next `--at-base` run. Source: stage design D1.
- The checkout's `.git` is writable by the confined contract run. Loom's git never discovers it: always `GIT_DIR` and `GIT_WORK_TREE` and a private index, as `plumbing` does. Source: `base_checkout.rs` module doc.
- Contract and harness paths are the only files read from the worktree; the overlay takes exactly the paths the caller passes. Do not expand a glob here.
- A scaffold target is shared with implementers; its worktree copy is not read. Source: stage design Traps.
- Do not call `ensure_base_dirs` or `base_dirs` from the freeze path. The checkout is never the `--at-base` one.
- A restore after a failed run must still run: `w3-binding` calls it on every exit. Make it idempotent (a path already restored or already absent is not an error).
- `child_base.rs` and `freeze_base.rs` are siblings under `host_verify`, so `pub(super)` is enough; do not use `pub(crate)`.

## Report back

Files changed; any private-field addition; whether `common_dir` was widened; whether `freeze_base_lay.rs` was needed; tests run with pass counts; anything for plan 5 (none expected); anything unresolved, including whether provision has network access on the fixtures (design open point).

## Test names added by the plan author

Name the tests so the stage's acceptance finds them: in `base_checkout_tests.rs` `ensure_freeze_dirs_makes_a_sibling_of_stage_base`; in `cleanup_tests.rs` `remove_stage_cache_removes_the_freeze_directory`; in `confine_seatbelt_network_tests.rs` `stage_runs_are_denied_the_freeze_checkout`. `loom/src/host_verify/freeze_base_lay.rs` is yours when the overlay apply needs it; the stage lists it as an owned path.

## Frozen files (read-only)

Never edit `loom/tests/contract_freeze_contracts.rs` or anything under `loom/tests/fixtures/contract_freeze/`. Stubs that panic with `replaced by stage contract-freeze` in files you do not own belong to other workers running beside you: a test that fails only on one is reported as not run. Run no git command that writes.

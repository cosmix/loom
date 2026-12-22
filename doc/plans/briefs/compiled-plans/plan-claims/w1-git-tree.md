Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w1-git-tree: GitTree over git plumbing at HEAD

Stage `plan-claims`, worker `w1-git-tree`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you (about 20 minutes). Builds decision G1 (the stage's tree view; P5 reads it). Runs beside w2-paths, w3-symbols and w4-verify-wiring; none of them edits your files.

## Files you own

- `loom/src/plan/claims/git_tree.rs` (new; the main agent created it holding the `//!` line and the three stub methods moved out of `mod.rs`)
- `loom/src/plan/claims/git_tree_tests.rs` (new; the main agent declared it in `mod.rs` as `#[cfg(test)] mod git_tree_tests;`)

## Files you read only

- `loom/src/plan/claims/mod.rs`: the `TreeView` trait, the `GitTree` struct with private fields `root: PathBuf` and `files: std::sync::OnceLock<Vec<String>>`, and `GitTree::at_head`. Fields are private to `claims`; your module is its child and reads them.
- `loom/src/git/runner.rs`, `loom/src/test_git.rs`, `loom/src/plan/schema/tests/base_tree_tests.rs` (the model of a temporary repository test).

## Code map (read at 62beb743c; read it again at the stage base before the first edit, anchor by symbol and never by line number, and report a name that moved)

| File | Symbol | Today |
| --- | --- | --- |
| loom/src/git/runner.rs | `run_git(args: &[&str], repo_root: &Path) -> Result<std::process::Output>` | runs git with `LC_ALL=C`; returns the output whatever the exit status; `Err` only when git cannot be run or times out |
| loom/src/git/runner.rs | `run_git_checked(args, repo_root) -> Result<String>` | `run_git` then bails on a non-zero status. Do not use it for `git grep`: exit 1 means no match |
| loom/src/git/mod.rs | `pub use runner::{run_git, run_git_bool, run_git_checked}` | import as `crate::git::run_git` |
| loom/src/plan/schema/validation/base_tree.rs | `HeadTree` | existing reader of plan base files; uses `crate::git::runner::{run_git, run_git_checked}`. Proof that code under `plan/` may call git |
| loom/tests/layering_contracts.rs | `models_fs_git_do_not_import_verify`, `testrun_does_not_import_plan`, `only_cli_and_commands_import_commands` | the layering rules at 62beb743c; none forbids `plan` importing `crate::git`. Do not import `crate::commands`, `crate::verify` or anything under `testrun` |
| loom/src/test_git.rs | `git(dir, &[...])`, `TestRepo::builder().no_seed().init_in(dir)` | test helpers; `git` runs a checked git command in `dir` |

## Pinned signatures

```rust
// loom/src/plan/claims/mod.rs (main agent's foundation; do not edit)
pub struct GitTree { root: PathBuf, files: std::sync::OnceLock<Vec<String>> }   // OnceLock, not OnceCell: stage stage-start-claims moves the tree to a thread as Arc<dyn TreeView + Send + Sync>, so GitTree must stay Send + Sync
pub trait TreeView {
    fn tracked_files(&self) -> Result<Vec<String>>;
    fn files_holding_word(&self, word: &str) -> Result<Vec<String>>;
    fn exists(&self, path: &str) -> Result<bool>;
}
// loom/src/plan/claims/git_tree.rs (you)
pub(super) const MAX_GIT_OUTPUT: usize = 16 * 1024 * 1024;
impl TreeView for GitTree { /* the three methods */ }
```

## Steps

1. In `git_tree.rs` add `use std::process::Output;`, `use anyhow::{bail, Result};`, `use crate::git::run_git;`, `use super::{GitTree, TreeView};`.
2. Add a private helper in `impl GitTree` (a second `impl` block in this file):

```rust
/// Runs git at the root; fails when git cannot run or prints over MAX_GIT_OUTPUT bytes.
fn run(&self, args: &[&str]) -> Result<Output> {
    let output = run_git(args, &self.root)?;
    if output.stdout.len() > MAX_GIT_OUTPUT {
        bail!("git output over 16 MiB");
    }
    Ok(output)
}

fn listed(&self) -> Result<&Vec<String>> {
    if let Some(files) = self.files.get() {
        return Ok(files);
    }
    let output = self.run(&["ls-tree", "-r", "-z", "--full-tree", "--name-only", "HEAD"])?;
    if !output.status.success() {
        bail!("git ls-tree failed: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    let mut files = nul_split(&output.stdout);
    files.sort();
    Ok(self.files.get_or_init(|| files))
}
```

   `nul_split(bytes: &[u8]) -> Vec<String>`: split on `0`, drop empty parts, `String::from_utf8_lossy(part).into_owned()`.
3. `tracked_files`: `Ok(self.listed()?.clone())`.
4. `exists(path)`: let `files = self.listed()?`; trim one trailing `/` from `path`; `true` when `files.binary_search(&path.to_string()).is_ok()`; otherwise let `prefix = format!("{path}/")`, find `i = files.partition_point(|f| f.as_str() < prefix.as_str())` and return `files.get(i).is_some_and(|f| f.starts_with(&prefix))`. An empty `path` is `false`.
5. `files_holding_word(word)`:
   - Refuse before git runs: `word` empty, or any char that is whitespace or `char::is_control`: `bail!("symbol holds whitespace or a control character")` (an empty word: `bail!("symbol is empty")`).
   - Run exactly `self.run(&["grep", "-l", "-z", "-w", "-F", "--full-name", "--no-color", "-e", word, "HEAD", "--"])?`. The word goes through argv as one element; `-e` makes a word starting with a dash a pattern; `-F` makes regex characters literal. Build no shell string and no pattern from the word.
   - Status handling: `output.status.code()`: `Some(0)` parse; `Some(1)` with empty stdout return `Ok(vec![])`; anything else `bail!("git grep failed: {}", stderr trimmed)`.
   - Parse: `nul_split(&output.stdout)`, strip the leading `HEAD:` from each (skip a line without it), sort, `dedup`.
6. Never call `status`, `diff`, `ls-files`, `cat-file` per file, `checkout`, or read the working tree. HEAD only.

## Tests (`git_tree_tests.rs`)

Helper `fn repo() -> TempDir`: `TestRepo::builder().no_seed().init_in(root)`, write and commit three files: `src/store/load.py` holding `def load_store(path):\n    return path\n`, `internal/store/load.go` holding `package store\n\nfunc LoadStore() {}\n`, `src/lib.rs` holding `pub fn load_store() {}\n`; plus `notes/odd.txt` holding the lines `-v` and `a.b*`. Then `GitTree::at_head(root).unwrap()` per test (a fresh tree per test; the cache is per value).

- `tracked_files_lists_head_only`: after the commit, write an uncommitted `src/extra.py` (not added) and also `git add` a second file `src/staged.py` without committing; `tracked_files()` equals the four committed paths sorted and holds neither new file. Rejects `ls-files` and any working-tree or index read.
- `a_word_in_the_working_tree_only_is_not_held`: overwrite `src/store/load.py` in the working tree with text holding `brand_new_symbol` and do not commit; `files_holding_word("brand_new_symbol")` is empty, and `files_holding_word("load_store")` still lists `src/lib.rs` and `src/store/load.py` sorted. Rejects a grep without `HEAD`.
- `a_word_matches_whole_words_in_every_language`: `LoadStore` is held by `internal/store/load.go` only; `load` is held by no file (`load_store` contains it, not as a whole word). Rejects a grep without `-w`.
- `a_dash_word_and_regex_chars_are_literal`: `files_holding_word("-v")` is `["notes/odd.txt"]`; `files_holding_word("a.b*")` is `["notes/odd.txt"]`; a file holding only `axb` is not matched by `a.b*` (add `notes/other.txt` holding `axb`). Rejects a missing `-e` (the dash word becomes an option) and a missing `-F`.
- `an_unsafe_word_is_refused_before_git_runs`: `""`, `"two words"` and `"line\nbreak"` each give `Err`; the error text of the second holds `whitespace or a control character`.
- `exists_answers_files_and_directories`: `exists("src/store/load.py")`, `exists("src/store")`, `exists("src/store/")` and `exists("internal")` are true; `exists("src/stor")`, `exists("src/store/load")` and `exists("")` are false; `exists("src/extra.py")` after writing it uncommitted is false.
- `a_directory_that_is_not_a_repository_is_an_error`: `GitTree::at_head` of an empty `TempDir` (no `git init`) then `tracked_files()` is `Err` (no HEAD). Run it only when the temporary directory is outside any repository; the helper `TempDir::new()` is under the system temporary directory, so it is.

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/plan/claims/git_tree.rs loom/src/plan/claims/git_tree_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib plan::claims::git_tree_tests
```

## Traps

- `git grep` exits 1 on no match: `run_git_checked` would turn it into `Err` (design G1).
- `OnceLock::get_or_try_init` is unstable: use `get` then `get_or_init` as in step 2.
- `git grep -l -z` prints `HEAD:<path>`; `ls-tree -z` prints bare paths. Both are NUL separated; a path with a newline or a quote stays intact.
- git's `-w` uses its own word characters (letters, digits, underscore); the trait says ASCII word boundaries. A symbol with non-ASCII letters may differ: no code for it.
- The three bodies currently return `Err` holding `replaced by stage plan-claims`: leave no copy of that text in `git_tree.rs`.
- Production file stays under 400 lines; each function under 50.
- Other workers compile against your struct; do not rename `GitTree`, its fields or `MAX_GIT_OUTPUT`.

## Report back

Files changed, the compile and test tails, any name that moved, anything unresolved. Nothing for plan 5.

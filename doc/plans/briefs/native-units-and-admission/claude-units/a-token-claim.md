# claude-units / a-token-claim

Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `claude-units/skeleton-surface.md` first. Statements about the tree were read at 3d7d3271f; the stage base holds the skeleton and plans 1 to 3. Read every file named below again at the stage base and anchor edits by symbol name or by a sentinel for `rg -F`, never by line number.

Lane: opus (agent loom-senior-software-engineer). About 22 minutes. Wave 1, beside b-guard-shell and g-worker-ends. Workers d, e and f start when you return, c-bind when g-worker-ends has returned too.

## Goal

Items CU2 (the claim by rename: two spawns never take one unit), CU3 (the claim time the 120-second give-back reads) and CU5 (the one line format the guard, the watch and the Stop rule print). You replace five stubs of `units::token`.

## Files owned

- `loom/src/units/token.rs` (created by the skeleton; you replace the stubs of `claim`, `give_back`, `claimed_at`, `spawn_line`, `admitted_lines`)
- `loom/src/units/token_claim_tests.rs` (new; declare it at the end of `token.rs` as `#[cfg(test)] #[path = "token_claim_tests.rs"] mod claim_tests;`)

## Read first

- `loom/src/units/token.rs` at the stage base: `ClaimToken`, `admitted_dir`, `claimed_dir`, `write`, `admitted`, `claimed`, and the private reader the skeleton uses for one token file. `write` removes `claimed/<unit-id>.json` before it writes the admitted file, so a new attempt's token never stands beside the last one's. Reuse that reader for the read-back in `claim`; name it in your report.
- `loom/src/units/queue.rs`: the unit id validator (`is_unit_id` in skeleton-surface.md section 1; it returns a bool) and `stage_dir`.
- `loom/src/fs/safe_fs.rs` (read at 3d7d3271f): `safe_open_dirfd(work_dir)` opens the root with `O_NOFOLLOW`; `safe_rename_in_workdir(dirfd, from, to)` in `fs/safe_fs/write.rs` renames two relative paths beneath that dirfd and refuses a symlink in any component; `safe_create_dir_all_in_workdir(dirfd, relpath, mode)`.
- `loom/src/fs/safe_read.rs`: `open_regular_no_follow(root, relpath, flags) -> Result<Option<File>>` (`Ok(None)` when absent; refuses a symlink, a hard link or a FIFO), `is_not_found(&anyhow::Error)`.

## The change

1. A private helper `fn relative(work_dir: &Path, dir: PathBuf, unit_id: &str) -> Result<PathBuf>`: `dir.strip_prefix(work_dir)?.join(format!("{unit_id}.json"))`. `admitted_dir` and `claimed_dir` stay the one owner of the layout.

2. `claim(work_dir, stage_id, unit_id) -> Result<Option<ClaimToken>>`:
   - validate `unit_id` with the queue's validator before any path is built (an invalid id is an `Err`);
   - `let root = safe_open_dirfd(work_dir)?`; create the claimed directory with `safe_create_dir_all_in_workdir(root, <claimed rel dir>, 0o700)`;
   - `safe_rename_in_workdir(root, admitted rel, claimed rel)`: an error whose chain `is_not_found` is `Ok(None)` (no admitted token, or another spawn renamed it first); any other error is `Err`;
   - set the claimed file's modification time to now: open it with `open_regular_no_follow(work_dir, <claimed rel as str>, libc::O_WRONLY)` and call `File::set_modified(SystemTime::now())` (the open does not truncate);
   - read the token back with the skeleton's reader; on a read or parse error rename it back (`give_back`) and return the error;
   - `Ok(Some(token))`.
   The rename is the only step that decides who wins: of any number of concurrent callers for one unit, exactly one sees its rename succeed.

3. `give_back(work_dir, stage_id, unit_id) -> Result<bool>`: validate; `safe_rename_in_workdir(root, claimed rel, admitted rel)`; not-found is `Ok(false)`, success `Ok(true)`. The rename replaces an admitted file of the same name.

4. `claimed_at(work_dir, stage_id, unit_id) -> Result<Option<DateTime<Utc>>>`: validate; `open_regular_no_follow(work_dir, claimed rel, libc::O_RDONLY)`; `None` when absent; else the file's `metadata()?.modified()?` as `DateTime<Utc>`.

5. `spawn_line(token, reviewer) -> String`, exactly (Rust `format!` with `{:?}` is wrong: it escapes; write the quotes yourself):
   ```text
   - <unit_id>: subagent_type "<agent_type>", model "<model>", effort "<effort>", description "<unit_id>: <a few words>", prompt first line "<prompt_head>"
   ```
   The model and effort come from the token. For a token of kind `Review`: with `reviewer = Some((m, e))` they are `m` and `e`; with `None` the two fields become one: `model and effort: run \`loom stage review status\` for the reviewer pair`. A non-review token whose model or effort is `None` prints `model "none"` or `effort "none"` (the daemon writes both for a Claude implement, fix or lead token; this only keeps the line total).

6. `admitted_lines(work_dir, stage_id, reviewer) -> Result<Vec<String>>`: `admitted(work_dir, stage_id)?`, sorted by `unit_id`, mapped through `spawn_line`.

Keep every function under 50 lines and `token.rs` under 400 (`wc -l`). No `commands` import (`loom/tests/layering_contracts.rs`).

## Tests (`token_claim_tests.rs`)

Build tokens with `write` in a `tempfile::TempDir` work dir.

- `a_claim_moves_the_token_and_returns_it`: write u1; `claim` returns the token equal to the written one; `admitted` is empty, `claimed` holds u1. Rejects a claim that copies and leaves the admitted file.
- `two_concurrent_claims_take_one_token`: eight threads behind a `std::sync::Barrier` claim u1; exactly one `Some`, seven `None`. Rejects a check-then-rename claim.
- `a_claim_of_an_absent_unit_is_none`: `Ok(None)`, nothing created but the claimed directory.
- `an_invalid_unit_id_never_reaches_a_path`: `claim(.., "../x")`, `claim(.., "A")`, `give_back(.., "x/y")` are `Err`; no file outside `units/` is created.
- `a_symlinked_admitted_token_is_not_claimed`: replace `admitted/u1.json` by a symlink to a token file elsewhere; `claim` is `Err` or `None` and the target is unchanged and not renamed. Rejects a claim that follows a link.
- `a_symlinked_units_directory_is_refused`: make `<work_dir>/units` a symlink to another directory holding a token; `claim` is `Err`.
- `give_back_returns_a_claimed_token`: claim, give back: `Ok(true)`, `admitted` holds it again; a second give back is `Ok(false)`.
- `claimed_at_is_the_claim_time`: write a token, set its mtime one hour back (`File::set_modified`), claim; `claimed_at` is within 5 s of now. Rejects reading the admission time.
- `claimed_at_is_none_without_a_claim`.
- `the_spawn_line_names_every_value`: an implement token `w2-store`, `loom-software-developer`, `haiku`, `high`, its prompt head from `prompt_head("orders-api", "w2-store", 1, "doc/b.md")`: the line equals the literal of step 5 byte for byte.
- `a_review_line_carries_the_reviewer_pair`: with `Some(("opus","medium"))` and with `None`, both literals.
- `admitted_lines_are_sorted_by_unit_id`.

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::token
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/units/token.rs loom/src/units/token_claim_tests.rs
wc -l loom/src/units/token.rs
```

## Traps

- `std::fs::rename` on a joined path follows symlinks in every component; use the dirfd rename only.
- Never read the token before the rename to decide the winner; read after.
- `set_modified` needs a handle the owner opened; `O_WRONLY` without `O_TRUNC` keeps the bytes.
- Do not add a field to `ClaimToken` (shared-types.md): the claim time lives in the file's modification time.

## Report

Files changed with line counts, the token reader you reused, each check and its result, any statement of this brief the tree contradicted, lines added and deleted outside tests.

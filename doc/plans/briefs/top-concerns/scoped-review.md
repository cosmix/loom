# scoped-review: keep the findings when a review scope names an unchanged file

Read `common.md` beside this file first.

**Defect.** `validate` in `loom/src/commands/hook/review_harvest_scope.rs` turns the whole round into a malformed one when its scope lists one file the stage did not change. Every finding is lost and the review is paid for again.

**Owns:** `loom/src/commands/hook/review_harvest_scope.rs`, `loom/src/commands/hook/review_harvest_scope_tests.rs`, `loom/src/commands/hook/review_harvest.rs`, `loom/src/commands/hook/reviewer_model.rs`, `loom/src/verify/review/report.rs`, `loom/src/verify/review/store.rs`, `loom/src/commands/stage/review_status.rs`, `agents/loom-code-reviewer.md`, and, for one added line each, every other file that builds a `ReviewRound` literal (list them with `rg -n "suggestion_memory_ids: " loom/src loom/tests`; the stage's unit entry lists the same files).

1. `ParsedReview` (`report.rs`) and `ReviewRound` (`store.rs`) gain `pub dropped_scope: Vec<String>`; on the record `#[serde(default, skip_serializing_if = "Vec::is_empty")]`, so earlier records still parse.
2. `validate` moves each scope path missing from `reviewed.files` to `dropped_scope` and returns `Ok`. A path that leaves the worktree is still refused by the parser, as today.
3. When nothing remains, the scope is `Some(vec![])`, never `None`: `None` means the whole change was reviewed. With an empty scope the round covers no file, resolves nothing and is not an unscoped round; `coverage.rs`, `churn.rs` and `store_scope.rs` already behave so, and their code does not change.
4. `build_round` copies the field. `review_status.rs::scope_label` appends the dropped paths, and prints `scoped to no changed file` for an empty scope. The harvest's log line is not shown to anyone, so the record and the status output are where this must appear.
5. `agents/loom-code-reviewer.md`: where it says what a scope may list, say that a path the stage did not change gives no coverage and its findings are kept. Do not make the file longer than it is now.
6. `review_harvest.rs` is 382 lines and `store.rs` 378: keep additions minimal.

**Test to replace.** `a_scope_naming_an_unchanged_file_makes_the_round_malformed` pins the defect. New tests: a scope of one changed and one unchanged file keeps the finding, covers the first and records the second; a scope of only an unchanged file gives `Some([])`, keeps the finding, and `has_unscoped_round` is false; an old record without the field parses.

**Contract file (never write):** `loom/src/commands/hook/dropped_scope_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib commands::hook::`, `... --lib verify::review::` pass, and every test target that builds the literal compiles.

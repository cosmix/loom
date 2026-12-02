# file-shape: shared rules for the three jobs

Read after `common.md`. Every unit of this stage does up to three jobs inside its own territory: retire ledger rows, merge single-caller fragments, replace `#[allow(clippy::too_many_arguments)]`. Your brief lists what to do today; the tree changed in earlier stages (stage persistence moved to `src/fs/stage_store`, the orchestrator traits became inherent methods, `SessionBackend` is gone, `os_confine` exists, the shell lexer is `src/parser/shell_lex.rs`, shims are deleted), so re-derive each list with the commands in your brief before you start and work the tree you find. A row, fragment or allow your commands no longer show is done.

## The wave

Fourteen units run in one wave, six at a time, with no ordering. No brief depends on another unit's output. Where a function that gets a parameter struct is called from another unit's territory, both briefs pin the new signature; each unit edits only the files its own brief lists, and a brief lists every file outside its row that it edits. No two briefs list the same file. When your brief says another unit edits a call in a file of your territory, leave those lines as they are. You never edit `maintainability-baseline.txt`; the orchestrator lowers the ledger after the wave. A file that two units edit (a call site in another unit's row) is formatted by the unit whose row holds it only; the other unit writes its lines already formatted and does not run `rustfmt` on that file.

Two frozen contract files name items that units create: `src/plan/schema/validation/order_contract_tests.rs` names `stage_rules::push_stage_errors` (T1) and `src/orchestrator/signals/format/sections_contract_tests.rs` names `sections::semi_stable::STAGE_MEMORY_TABLE` (T2). Until T1 and T2 have both returned, those files do not compile, so `cargo check --all-targets`, `cargo build --all-targets` and `cargo test --lib` fail for every unit, whatever it edited. While the tree is red:

- Compile with `cargo check --lib` (it builds no test code) and read the `cargo check --all-targets` output only for errors whose path lies in your territory or in a file your brief lists as an out-of-row edit. Ignore errors in the two contract files and in files other units are editing. If `--all-targets` stops at the contract files before it reaches yours, name every test file you edited and could not compile in your report; the main agent compiles them after the wave.
- This replaces the `cargo check --all-targets`, `cargo build --all-targets` and test-filter lines of your brief's Steps and Proof. Run a filter only when the main agent has said the tree compiles; otherwise the main agent runs it after the wave. Run `cargo check` after each finished group of steps, not after every file: six units share one target directory and cargo serializes on its lock.
- Never edit the two contract files, and never add a stub item to make one compile.

## Rules that hold for every change

- Visibility stays as narrow as before. Public paths do not change unless your brief says so; a moved item has one path and no `pub use` stays behind, except a re-export your brief names because it keeps a path other code imports.
- Output bytes, message text and message order stay identical. Move text and string literals by copying them; never retype one.
- Test bodies do not change. A test moves verbatim with its name and attributes. The edits allowed in a test file are a call expression your parameter struct forces and a `use` line a move or a new struct forces. The two ledgered test functions inside production files are the only test bodies that change shape (see below).
- A new file opens with a `//!` comment naming its one responsibility. A new file holds at least about 100 lines of one responsibility; never create a file only to pass the line cap.
- A fragment whose merge would push its parent past 400 lines stays where it is unless your brief names the file that takes it.

## Job (a): retire a ledger row

The ledger `loom/maintainability-baseline.txt` has two row kinds: `file <path> <lines>` and `function <path> <name> <lines>`. A file is measured with `str::lines().count()`, tests included. A function is measured from the line holding `fn` to its closing brace, signature included. Two functions with one name in a file are keyed `name#1`, `name#2` in file order, so adding or removing a same-named function renumbers them. The scanner is `loom/tests/maintainability/scanner.rs` and `baseline.rs`: a row must equal the measured value, a row that no longer violates is stale, and an unlisted violation fails.

A test path is one where some path component, with a file extension removed, is `tests`, or starts with `tests_` or `test_`, or ends with `_tests`. A component ending in `_test` does not count: the `src/testrun/adapters/*_test.rs` files are production adapters. Three production modules whose names end in `_tests` (`impact_tests`, `wiring_tests`, `zero_tests`) are listed in the scanner's `PRODUCTION_MODULES_NAMED_LIKE_TESTS`: a component equal to one of them does not make a path a test path, while another component of the same path still can (`src/verify/impact_tests/failure_tests.rs` is a test path, `src/verify/impact_tests/failure.rs` is not). A test file has no length cap; its functions keep the 50-line cap. A production path is any other path. List the production rows with:

```bash
rg '^(file|function) ' maintainability-baseline.txt | rg -v -P '^(file|function) (\S*/)?(?!(?:impact|wiring|zero)_tests(?:\.|/|\s))(tests|tests_[^/\s.]*|test_[^/\s.]*|[^/\s.]*_tests)(\.\S*)?(/|\s)'
```

The lookahead keeps a component named `impact_tests`, `wiring_tests` or `zero_tests` from counting; a row whose path holds a real test component as well (`src/verify/impact_tests/failure_tests.rs`) is still dropped. `cargo test --test maintainability` is the authority: a row it reports as a violation that your list lacks, or the reverse, means the pattern is out of date.

- File row over 400 whose bulk is an inline `#[cfg(test)] mod tests { .. }`: move the module body verbatim to a test file and leave `#[cfg(test)] mod tests;`. Where a directory `foo/` already sits beside `foo.rs`, write `foo/tests.rs` (as `src/fs/work_dir.rs` does); otherwise write `foo_tests.rs` beside the file and declare it with `#[cfg(test)] #[path = "foo_tests.rs"] mod tests;` (as `src/models/stage/methods.rs` does); beside a `mod.rs` write `tests.rs`. The body keeps `use super::*;`; drop the wrapper braces and let `rustfmt` dedent.
- File row whose production code is over 400, or a file the brief says to split: split at the responsibility seam the brief names into a directory module. `foo.rs` stays and declares `mod child;` for each `foo/child.rs`. Items keep their visibility; where the old path was `pub(super)`, write `pub(in <that module's path>)` in the child so the reach is unchanged.
- Function row over 50: extract named helpers, one per phase or branch the function already separates by comment or blank line, named for what each computes. Keep the order of side effects and of pushes to any output buffer. Do not cut at an arbitrary line, do not add a struct whose only job is to carry arguments, and do not give two functions of one file the same name. Aim for 40 lines so `rustfmt` reflow cannot push a function back over 50.
- A ledgered test function inside a production file cannot move to a test file at its current length, because the ledger never gains a row and is keyed by path. Two exist: `test_classify_failure` in `src/orchestrator/retry.rs` and `test_parse_plan_with_all_fields` in `src/plan/parser/mod.rs`. Their briefs say how each drops under 50 lines with every assertion statement as written; only then does the inline module move.
- Check: `cargo test --test maintainability` must list your rows as `stale` or `shrank` and no `new violation` in your files. Rows of other units show too; ignore them. Before you move or rename any file, run `rg -n '<its path>' maintainability-baseline.txt`; a function row at that path must end under 50 lines at the new path.

## Job (b): merge a single-caller fragment

A fragment is a private `#[path = "x.rs"] mod x;` child (or a child declared in a `mod.rs`) under 60 lines whose only user is one parent. Merge it into the module that calls it:

1. Append its items to the parent after the parent's own items and before the `#[cfg(test)]` declarations. Merge its `use` lines into the parent's import block without duplicates or globs.
2. Delete the `#[path]` declaration, the `use` of the child and the file. Rewrite `child::item` and `super::child::item` paths to the parent's own name for the item.
3. An item stays private unless code outside the parent calls it; then keep its old visibility. A `//!` doc of the child becomes `///` on its first item, or is dropped when the item doc says the same.
4. A `#[cfg(test)]` module the child declared moves with it: declare it in the parent with `#[path = "<its file name>"]`, because a file loaded through a `#[path]` attribute looks up nested modules next to itself.
5. Code under `#[cfg(target_os = "macos")]` keeps its attribute. Move it without other edits and list the file in your report.
6. A glob `use super::*;` in a test file of the parent resolves names the parent imports. When a merge or move leaves an import unused in the parent and a sibling test file relied on it, add that name to the test file's own `use` lines (the one non-call edit a test file may take) instead of keeping an unused import.

## Job (c): replace a too_many_arguments allow

Clippy fires above 7 parameters, `self` counted. Re-derive the list with `rg -n 'clippy::too_many_arguments' src`, then count each signature. An allow on a function with 7 or fewer parameters is deleted and nothing else changes. For 8 or more, introduce a parameter struct:

- Name it for the bundle (`WrapperSpec`, `CapsuleLaunch`, `Observed`), matching existing structs such as `CapsuleRequest`, `HungReport` and `CheckOptions`. Reuse a struct the brief names instead of adding one.
- Borrow: `&'a str`, `&'a Path`, `&'a [T]` fields with a lifetime, owned fields only where the function consumes them. Take it as `&Struct<'_>` unless the function moves a field out.
- It lives in the function's file when the file stays under 360 lines; otherwise in the file the brief names. Its visibility and field visibility equal the function's.
- Every caller changes, including callers in other territories and in tests. The brief of the unit that owns the function lists every caller file it edits outside its row; change only the call expression, never an assertion. The brief of the unit that holds such a file says to leave those lines alone.
- The contract `no-too-many-arguments-allow` walks all of `src/`, including modules earlier stages added that no brief lists (`src/hooks`, `src/os_confine`, `src/stage_state`, `src/plan_check`). An allow you find in a module outside your row is not yours to fix: name its path in the report. The main agent assigns it to the unit whose row owns the nearest parent directory, or to the single follow-up worker that runs after the wave.

## Margins, proof and report

- Leave a margin: finish production files at or under 360 lines and functions at or under 46, because `cargo fmt` reflows string literals and struct literals. A file that already stands above 360 only has to stay at or under 400.
- Format only your files with `rustfmt --edition 2021 <files>`, compile as "The wave" says while the contract files are red (then with `cargo check --all-targets`), and run the test filter your brief names once the tree compiles. `cargo test --test maintainability` scans every file in the crate; read only the lines that name your paths.
- Add to the report of `common.md`: the ledger rows you expect to disappear, each file you edited outside your territory (path and the call you changed), each file you deleted, and each file under `cfg(target_os = "macos")` you touched.
- If a split, merge or struct the brief names cannot be done as written because the tree differs, stop that item, say why in the report, and finish the rest. Do not invent a replacement design.

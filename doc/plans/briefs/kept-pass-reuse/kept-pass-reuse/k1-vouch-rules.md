# k1-vouch-rules: which changed files a test run can vouch for

Lane: codex, `gpt-6.2-astra`, effort high. Unit id `k1-vouch-rules`. You write code and unit
tests. You run at most the two compile checks under Done; the orchestrator runs the tests
after you return. No git command, no path under `.loom/`.

## Goal

The impact-selected tests gate (`loom/src/verify/impact_tests.rs`) runs the tests that reach a
stage's changed files through the source graph. Completion will accept an earlier pass of a
test-runner criterion without running it when every file changed since that pass is one this
gate vouches for. You write the function that says which changed files can be vouched for at
all. A file wrongly vouched lets a broken stage complete, so every rule fails closed.

Unit k2 (after you) calls your function from the gate and applies the run results.

## Files you own

- `loom/src/verify/impact_tests/reach.rs` (declare your module here: `pub(super) mod vouch;`)
- `loom/src/verify/impact_tests/reach/vouch.rs` (new)
- `loom/src/verify/impact_tests/reach/vouch_tests.rs` (new; declare it from `vouch.rs` with
  `#[cfg(test)] #[path = "vouch_tests.rs"] mod tests;`)
- `loom/src/verify/impact_tests/reach_tests.rs`
- `loom/src/context/resolve/impact.rs` (349 lines) and its test file
  `loom/src/context/resolve/tests_impact_from.rs`: one new method, below

Do not edit `loom/src/verify/impact_tests.rs`: k2 owns it and adds
`pub use reach::vouch::vouchable;` there. Until then `vouchable` has no caller, and the
`dead_code` warning from `cargo check` is expected.

Read only: `loom/tests/impact_vouch_contracts.rs` (frozen contract test that calls
`loom::verify::impact_tests::vouchable`: never edit; your code must make it pass) and
`loom/src/testrun/languages.rs`.

## Entry points

- `reached_test_nodes` and `walk_tests` in `loom/src/verify/impact_tests/reach.rs`: a test node
  is selected only through bound edges (`min_confidence: UNIQUE_NAME_CONFIDENCE`,
  `follow_candidates: false`, `max_depth: usize::MAX`, `kinds: REACHABLE_KINDS`). Every node of
  a changed file under a test-file glob is inserted as reached, whether or not it is a test,
  and a hit can be a file or module node: an `Imports` edge runs from the importing file node.
  Only nodes in files matching `testrun::languages::for_path` count as tests, so tests declared
  inline in a source file are never selected.
- `ImpactOptions::impact_from` in `loom/src/context/resolve/impact.rs`: one reverse walk from
  many start nodes over one graph index (`index`, private, counted by
  `ImpactOptions::index_builds` in tests). A hit (`ImpactHit { id, kind, path, .. }`) does not
  say which start it came from, and a start is never a hit.
- `WorktreeGraph` in `loom/src/context/worktree_graph.rs` (`graph: ResolvedGraph`,
  `degraded`). A file's entry is `graph.graph.files.get(&file_node_id(path))`: `coverage`
  (`FileCoverage`, in `loom/src/context/source_graph/node.rs`) and `nodes` (each `SourceNode`
  has `kind: SourceNodeKind` and `language: NodeLanguage`).
- `LanguageProfile { name, test_file_globs, test_declaration, assertion, .. }` in
  `loom/src/testrun/languages.rs`, with `for_path` (a profile only for a path under a test-file
  glob) and `by_name`. `loom/src/verify/integrity/count.rs` compiles `test_declaration` as a
  regex.
- `crate::fs::safe_read::read_bounded(root, relative, max_bytes)` reads a file inside `root`.

`loom map --outline <file>`, `loom map --find-all <symbol>` and `loom map --impact <symbol>`
answer from the base layer.

## The interface (pinned)

```rust
/// The subset of `changed` (checkout-relative paths) that a conclusive run of the
/// impact-selected tests vouches for. `root` is the checkout root the paths are relative to;
/// `contracts` holds the stage's contract files as `file_node_id` strings.
pub fn vouchable(
    graph: &WorktreeGraph,
    root: &Path,
    changed: &[PathBuf],
    contracts: &BTreeSet<String>,
) -> Witnesses

/// Changed path (`file_node_id` form) to the ids of the test-file function nodes whose run
/// would witness it.
pub type Witnesses = BTreeMap<String, BTreeSet<String>>;
```

The keys are the `file_node_id` form of the vouchable paths. The value of a test file (rule 1)
is the ids of its own `SourceNodeKind::Function` nodes; the value of any other file (rule 2) is
the ids of the test-file function nodes that reach it. No value is empty. k2 keeps a rule 2
path only when the runner reports that one of its witnesses ran and passed, so return every
witness, never a sample. `vouchable` reads the graph and the files under `root`; it ignores
`graph.degraded` (k2 vouches for nothing on a degraded graph). Define `Witnesses` in `vouch.rs`;
k2 re-exports it beside `vouchable`.

```rust
// loom/src/context/resolve/impact.rs
impl ImpactOptions {
    /// `impact_from` once per group of start ids, over one graph index.
    pub fn impact_from_each(&self, graph: &ResolvedGraph, groups: &[Vec<&str>]) -> Vec<ImpactResult>;
}
```

Result `n` equals `self.impact_from(graph, &groups[n])`, and the index is built once for all
groups. Share the walk with `impact_from`; do not copy it.

## Rules

Two definitions first.

- A **test file** is a path for which `languages::for_path` returns a profile, whose graph
  coverage is `FileCoverage::Full`, that is not in `contracts`, whose graph entry holds at
  least one `SourceNodeKind::Function` node, and whose content (read from `root` with
  `read_bounded`, valid UTF-8) matches that profile's `test_declaration` at least once.
- The **profile of any other file** is `languages::by_name` of the language of its graph
  nodes (`NodeLanguage::as_str`, with `typescript` and `tsx` read as `javascript`). A file with
  no node, or whose language has no profile (`c`, an unknown extension), has none.

A changed path is in the result when one of these holds:

1. It is a test file: the gate selects its own functions.
2. It is not a test file, its coverage is `FileCoverage::Full`, it has a profile, its content
   matches neither that profile's `test_declaration` nor its `assertion` pattern, and the
   bound-edge walk from its nodes (the options listed under Entry points) has at least one hit
   that is a `SourceNodeKind::Function` node of a test file other than the path itself, and
   no hit in an inline-test holder. The test file may be changed or unchanged.

An **inline-test holder** is a hit's file that is not a test file and is not the changed path
itself, and whose content matches its profile's `test_declaration` or `assertion` pattern, or
that has no profile, or that cannot be read as bounded UTF-8. Its inline tests reach the
changed file and the gate never runs them (`reach.rs:70` selects by file glob), while the kept
criterion would. A contract file among the hits is no holder and no witness.

Everything else is out: markdown and any other prose, a deleted or unreadable file, one that is
not valid UTF-8 or exceeds the read cap, a file absent from the graph, `Partial`,
`LexicalOnly`, `Oversized` and `ParseError` coverage, a manifest, lockfile, configuration or
fixture file, a build script no test reaches, a file reached only by file or module nodes (an
import with no call), a file reached only through an ambiguous call's candidates, a file under
a test-file glob that declares no test and holds an assertion, a contract file, a file that an
unchanged source file with inline tests calls into.

## Constraints the graph cannot show you

- Rule 2 excludes source files with inline tests on purpose: the gate never runs inline tests,
  so a kept `cargo test --lib module::` pass would hide a broken inline test. The assertion
  pattern is part of the check because `test_declaration` misses common forms (the Rust one
  is `#\[(?:tokio::)?test\]`, which matches neither `#[tokio::test(flavor = ..)]` nor
  `#[rstest]` nor a doctest). Never treat a missing profile as "no inline tests".
- Rule 2 needs, per changed file, the hits of a walk from that file's nodes alone. Use
  `impact_from_each` with one group per candidate file, so the index is built once however
  many files changed. `reach_tests.rs` has
  `selection_builds_one_graph_index_per_walk_not_per_changed_node`; keep it valid and add the
  equivalent test for `vouchable` (one index build for several changed files).
- Read each file's content at most once per call (a test file can be the reaching file of
  several changed files).
- Do not depend on calls written inside Rust macro invocations in fixtures: another worker is
  changing how the extractor treats them. Write fixture calls outside macros. A fixture is not
  compiled and package names are not indexed, so a test under `tests/` binds to a function
  under `src/` only through a bare call (no `use`, no path) of a name defined once in the
  fixture; `loom/src/verify/impact_tests_tests.rs` (`LIB`, `LIB_TESTS`, `ADD_TEST`) shows
  spellings that bind inside one crate.
- Files under 400 lines and functions under 50, with a 10% margin because `cargo fmt` runs
  after you. Literal braces inside `format!` are doubled. A placeholder such as `<n>` in a doc
  comment goes in backticks. `cargo clippy --all-targets -- -D warnings` must stay clean: no
  `unwrap` outside tests, no unused items.

## Unit tests to write

`vouch_tests.rs`, one per rule and per exclusion, built the way
`loom/src/verify/impact_tests/reach_tests.rs` and `loom/src/verify/impact_tests_tests.rs` build
a graph: a test file that declares a test; a file under a test-file glob with a declaration
and no function node; a test-support file no test reaches; a source file a test function in
another file reaches; a source file reached only by a test file's import (no call); a source
file reached only through an ambiguous call's candidates; a source file nothing reaches; a
source file with an inline test; a source file with an assertion and no test declaration; a
source file a test function reaches and that an unchanged source file holding a `#[test]` also
calls (out), and the same with the caller holding only an assertion (out); the witness ids of
a rule 2 path are exactly its reaching test-file functions, a helper function included; the
witness ids of a test file are its own function nodes; a
file whose language has no profile; a file with `LexicalOnly` coverage and one with `Partial`;
a file absent from the graph; a deleted file; a markdown file; a manifest; a contract file,
both as the changed path and as the only reaching test file; several changed files with one
index build.

`tests_impact_from.rs`: each result of `impact_from_each` equals `impact_from` of its group,
and `ImpactOptions::index_builds` grows by one for three groups.

## Done

`cargo check --manifest-path loom/Cargo.toml --lib` and
`cargo check --manifest-path loom/Cargo.toml --lib --profile test` pass with no error (an
unused warning for `vouchable` is expected). Never add `--tests` or `--all-targets`: the frozen
integration tests `loom/tests/impact_vouch_contracts.rs` and `loom/tests/kept_ledger_contracts.rs`
import items that k2 and k3 have not exported yet, so those targets do not compile until both
have returned. The orchestrator proves the unit after k2 with
`cargo test --manifest-path loom/Cargo.toml --lib verify::impact_tests`,
`cargo test --manifest-path loom/Cargo.toml --lib context::resolve` and
`cargo test --manifest-path loom/Cargo.toml --test impact_vouch_contracts`. Report: files
changed, the compile result, any rule you could not implement as written.

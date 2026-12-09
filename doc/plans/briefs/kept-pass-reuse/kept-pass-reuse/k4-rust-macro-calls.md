# k4-rust-macro-calls: record calls written inside Rust macro invocations

Agent: `loom-software-engineer`. Wave 1, beside k1, k2 and k5.

## Goal

The Rust extractor records no call that sits inside a macro invocation, so a test whose only
use of a function is `assert_eq!(compute(2), 4)` has no edge to `compute`. The impact-selected
tests gate then never selects that test, and this plan makes completion rely on that gate to
decide which earlier test passes still hold. Record those calls, and record nothing else: a
false bound edge lets the gate vouch for a file through a test that never runs its code.

## Files you own

- `loom/src/context/extract/rust.rs` (222 lines)
- `loom/src/context/extract/rust/tests.rs`, `rust/tests_macros.rs` (new; declare it in
  `rust.rs` beside the other test modules, with `#[cfg(test)] #[path = "rust/tests_macros.rs"]
  mod tests_macros;`)
- `loom/src/context/extract/treesitter/mod.rs` (245 lines), `treesitter/collect.rs` (392
  lines), `treesitter/collect_text.rs` (58 lines), `treesitter/tests.rs`: one hook on the
  shared walk, below
- `loom/src/verify/impact_tests/rust_import_tests.rs` (add one selection test)

Read only: `loom/tests/macro_call_contracts.rs` (frozen contract, an integration test that
calls `RustExtractor::new().extract(..)`), the other files under
`loom/src/context/extract/treesitter/`, every other dialect's extractor.

## Ground truth

- `rust.rs:21-22`: "It deliberately does not model closures, macros, cross-file resolution, or
  the semantic relationships implied by traits and implementations".
- `rust.rs:38-136` `QUERY`: call edges come from `call_expression` patterns only (plain
  identifier, `field_expression`, `Self::name`, `scoped_identifier`, and the turbofish variant
  of each). A `scoped_identifier` call captures the whole path as `@call.name`.
- tree-sitter-rust 0.24.2 (`grammar.js` in the cargo registry) parses a macro's arguments as a
  `token_tree` of raw tokens, so no `call_expression` exists inside `assert_eq!(...)`. Named
  children of a `token_tree` are `identifier`, `self`, `super`, `crate`, `primitive_type`,
  literals and nested `token_tree`; punctuation (`.`, `::`, `,`, `!`, `<`, `>`) and keywords
  (`fn`, `if`, ...) are anonymous tokens. A macro nested in another macro's arguments is the
  three tokens `identifier`, `!`, `token_tree`, not a `macro_invocation`. An attribute's
  arguments (`#[cfg(not(test))]`) and a `macro_rules!` body are `token_tree` nodes too.
  Confirm the shapes with a scratch test that prints the tree for
  `assert_eq!(compute(2), 4)` and for `assert!(matches!(a.b(c), Ok(_)))` before writing
  patterns.
- A query anchor (`.`) skips anonymous tokens, and a query has no "not followed by" and no
  "any depth" operator. So `(token_tree (identifier) @call.name . (token_tree))` also matches
  `matches ! (..)`, `pair , (1, 2)`, `a && (b)` and `not (test)` in an attribute. The query
  alone cannot tell these from a call; the decision needs the neighbouring tokens.
- `treesitter/collect.rs::gather` reads a match's captures: `call.name` becomes
  `normalize_call(node_text(..))` with its span, `call.receiver` the receiver text.
  `QueryHarness` (`treesitter/mod.rs`) has no hook that sees a call capture. The edge attaches
  to the enclosing function by the capture's span (`binding.rs::call_edges`, `enclosing` in
  `collect.rs`), and a call outside every definition attaches to the file.
- `rust.rs` `identity`: `query_digest` hashes `QUERY`, so a query change alters the parser
  version and stale entries are re-extracted (`context/worktree_graph.rs::stale_paths`).
  `extractor_version: 6` covers walking code the digest does not see.
- `rust/tests.rs:111-231`: `EXPECTED_EDGES` pins every edge of a fixture that contains no macro.
- A method call on a receiver other than `self` or `Self` never binds; it yields candidates
  only (`binding.rs::call_edges`). A bare or path call binds by scope, import or unique name.

## What to build

### The hook (pinned)

```rust
// loom/src/context/extract/treesitter/mod.rs, a provided method of `QueryHarness`
/// The symbol a `@call.name` capture stands for, or `None` to drop the match's call.
/// `receiver` is the match's `@call.receiver` node, when it has one.
fn call_symbol(&self, name: Node<'_>, receiver: Option<Node<'_>>, bytes: &[u8]) -> Option<String>;
```

The default returns exactly the text `gather` reads for the capture today, so the eleven other
dialects and the test harness extract as before with no edit. `collect.rs` calls it once per
match that has a `call.name`, after all captures of the match are read (the receiver capture
can come after the name), and applies `normalize_call` to the returned text as it does today.
`collect.rs` is at 392 lines: move helpers into `collect_text.rs` before adding.

### The Rust rule

Add two patterns to `QUERY`:

```text
(token_tree (identifier) @call.name . (token_tree))
(token_tree (_) @call.receiver . (identifier) @call.name . (token_tree))
```

`RustExtractor::call_symbol` returns the default when the name's parent is not a `token_tree`
(every call outside a macro is unchanged). Inside a `token_tree` it returns `Some` only when
ALL of these hold, read with `Node::next_sibling` and `Node::prev_sibling`, which include
anonymous tokens:

1. Climbing parents while the kind is `token_tree`, the first other ancestor is a
   `macro_invocation`. An attribute's arguments and a `macro_rules!` definition yield nothing.
   Every macro on the way up evaluates its arguments: the `macro_invocation`'s own name, and
   the name of each nested macro (a `token_tree` whose two previous siblings are `!` and an
   `identifier`), compared by last path segment, is one of `assert`, `assert_eq`, `assert_ne`,
   `debug_assert`, `debug_assert_eq`, `debug_assert_ne`, `assert_matches`, `matches`, `vec`,
   `dbg`, `format`, `print`, `println`, `eprint`, `eprintln`, `write`, `writeln`, `panic`,
   `unreachable`, `todo`, `unimplemented`. Any other macro on the path yields nothing:
   `stringify!(compute())`, `quote!`, `concat!`, `cfg!` and a project's own macro take tokens
   without calling them, and `assert!(!stringify!(compute()).is_empty())` passes without ever
   running `compute`. Keep the list as one sorted constant with a comment giving this reason.
2. The next sibling of the name is a `token_tree` whose first byte is `(`.
3. The previous sibling is not the keyword `fn` (a function defined inside a macro's
   arguments is no call).
4. Without a receiver: the previous sibling is not `.`. When it is `::`, the symbol is the
   whole path: walk back over `segment ::` pairs whose segment is an `identifier`, `self`,
   `super` or `crate` node and return the source text from the first segment to the name
   with whitespace removed, the text a `scoped_identifier` capture has outside a macro. A
   path that starts with anything else (`<T as Trait>::f`, a turbofish) yields nothing.
5. With a receiver: the previous sibling of the name is `.` and the sibling before it is the
   receiver node.

Results: `name(..)`, `path::to::name(..)` and `receiver.name(..)` inside a macro's arguments,
at any nesting depth of the listed macros, give the edge the same expression gives outside a
macro, attached to the enclosing function. A call inside any other macro gives no edge, as
today. A macro's own name (`assert_eq`, `vec`, and `matches` nested in another
macro) is no edge. A turbofish call (`parse::<u32>(s)`) inside a macro is not recorded. A
tuple pattern such as `Ok(_)` inside `matches!` yields an unresolved `Ok` edge; that is
accepted.

Bump `extractor_version` to 7: the rule is walking code the query digest does not cover.
`rg -n 'extractor_version|\+v6' loom/src loom/tests` lists anything that pins the old value.

## Tests

`rust/tests_macros.rs`, each extracting a source string with
`RustExtractor::new().extract(Path::new("src/m.rs"), source.as_bytes())` as
`rust/tests_impls.rs` does:

- a call inside `assert_eq!`, inside `assert!`, inside `vec![compute(1)]` and inside the nested
  `assert!(matches!(run(x), Ok(_)))` each yields a calls edge naming the function, from the
  enclosing function; the nested case has no edge naming `matches`;
- `assert_eq!(shapes::area(2), 4)`: the edge's symbol equals the symbol of `shapes::area(2)`
  written outside a macro in the same fixture;
- `assert_eq!(widget.label(), "x")` and, inside an `impl` method, `assert!(self.ready())`:
  each edge equals the edge of the same call outside a macro in symbol, receiver, provenance
  and confidence;
- no calls edge at all from: `vec![1, 2]`, `println!("{}", x)`, `assert_eq!(pair, (1, 2))`,
  `assert!(a && (b))`, `assert_eq!(items.iter().collect::<Vec<Thing>>().len(), 1)` beyond the
  `iter` and `len` method edges (none named `Thing` or `Vec`), `#[cfg(not(test))]` and
  `#[cfg_attr(test, derive(Debug))]` on an item, a `macro_rules!` body that calls a function,
  `make! { fn made(x: u32) {} }`, `stringify!(compute())`,
  `assert!(!stringify!(compute()).is_empty())` (no edge named `compute`; the nesting is an
  allowed macro around one that is not), `my_macro!(compute())` and
  `assert_eq!(concat!("a", compute()), "a")`.

`rust/tests.rs`: `EXPECTED_EDGES` must not change, because its fixture has no macro. If it does,
your rule fires outside macros: fix the rule.

`treesitter/tests.rs`: a harness whose `call_symbol` returns `None` for one name drops that
call and keeps the others; the default leaves the existing expectations unchanged.

`impact_tests/rust_import_tests.rs`: one test that a test function calling a changed function
only inside `assert_eq!` is in the selected set of `reached_test_nodes`, and one that a test
function naming it only inside `assert!(!stringify!(..).is_empty())` is not.

## Traps

- More edges reach more code: `loom map --impact`, the `reachable` checks, unwired-file and
  duplicate detection all read this graph. Run the graph's own tests as well as the
  extractor's. `loom/tests/edge_quality_contracts.rs` scores the labelled Rust corpus under
  `loom/tests/fixtures/source/labeled/rust/`, which has calls inside macros, against published
  thresholds (`false_high_confidence: 0` among them). If it fails, the rule made a false
  bound edge: fix the rule, never the thresholds or the labels.
- A published base layer is re-extracted for every `.rs` file on each worktree build until the
  layer is republished, and the persisted base view is dropped with it. Record that with
  `loom memory note` so knowledge-distill writes it down.
- Rewrite the module doc at `rust.rs:21-22` to current truth.
- Files under 400 lines, functions under 50.

## Verify before you return

```bash
cargo test --manifest-path loom/Cargo.toml --lib context::extract
cargo test --manifest-path loom/Cargo.toml --lib impact_tests::tests::rust_import_tests
cargo test --manifest-path loom/Cargo.toml --test macro_call_contracts
cargo test --manifest-path loom/Cargo.toml --test edge_quality_contracts
```

The second filter is the module path: `rust_import_tests.rs` is mounted from
`verify/impact_tests_tests.rs`, and a filter that selects no test passes without proving
anything, so read the test count in the output. The third is the frozen contract. If the crate
does not compile only because other workers are mid-change in `loom/src/host_verify/` or
`loom/src/verify/`, say so and name the errors. Report: files changed, the four results with
their test counts, the node shapes you found.

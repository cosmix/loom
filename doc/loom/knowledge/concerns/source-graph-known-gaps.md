# Source Graph Known Gaps

> Limits

What the source graph cannot see, by design or by deferral. Each gap is a place where the honesty
contract ([Source Graph](../architecture/source-graph.md#the-honesty-contract)) makes the graph say
"unresolved" or "ambiguous" instead of guessing; none is a bug to paper over with a bind.
Reviewer suggestions that are small, local fixes live in [Review Backlog](source-graph-review-backlog.md).

## Language Limits the Graph Does Not Model

- **C and C++ macros and templates.** The graph reads the syntax tree, not the preprocessed translation
  unit: a macro-generated definition has no node, a template instantiation is not a call target, and overloads
  and typed receivers are design limits (a call through a typed receiver stays ambiguous). The standard
  `#ifdef __cplusplus` / `extern "C" {` header guard becomes a whole-file `ParseError` for every `.h` (the table
  maps `.h` to `cpp`), so a common C header loses all its symbols: honest, but a recall loss to track.
- **Reflection and dynamic dispatch.** A receiver that is not a self receiver or an import is never bound:
  `obj.m()` records same-family candidates (at most 8) and nothing more. Virtual dispatch, duck typing,
  `method_missing`, `getattr` and dependency-injected receivers are invisible. A labelled corpus marks such a
  call `ambiguous` on purpose (the TSX corpus's `panel.header()` is defensible as virtual dispatch).
- **JavaScript `#private` members** are not modelled as a distinct member kind, so a `this.#m()` call is not
  bound by the receiver rule.
- **Ruby bare calls.** `bare_calls_reach_members` is true for Ruby, so a bare call may name a member of the
  enclosing type, but `method_missing` and `define_method` are unseen. Only a top-level `self` is modelled
  (`top_level_self`).
- **Inherited members** stay unbound: rule 3 looks only in `T`'s own scope (plus Rust crate `impl` blocks, C#
  `partial` classes, Ruby reopened classes, C++ out-of-line definitions). `self.source()` on a derived
  `a::Error` can bind `b::Error::source` when both crates define a type of that name.
- **Go** methods are not reachable by bare name and `import` paths are matched by directory suffix, so a slashed
  stdlib path such as `net/http` can still suffix-match a local `x/net/http` directory (accepted design behaviour,
  pinned by `tests_paths.rs`). `last_segment` splits on `.`, so `gopkg.in/yaml.v3` has local name `v3`.
- **One-segment specs match anywhere** in Python, Ruby and Go: for example, a local file named
  os.py under a utils directory can capture `import os`.
  The same suffix match applies to Java `a.b.C`.
- **Kotlin and Swift** have no grammar under `github.com/tree-sitter` and are not supported; shell and
  configuration languages (proposal wave D) are out of scope. A build without a wave pack reports its
  dialects as named gaps ([Stack](../stack.md#tree-sitter-source-extraction)).

## Measurement and Storage Decisions Still Open

- **The storage engine.** Canonical JSON is the only layer and view format. The view persists no name or adjacency
  index, so every query parses the whole graph. A cold `loom map` on this repository measured 20.5 s (debug build:
  snapshot 18.0 s, resolve 2.3 s, query 19 ms, render 45 ms, peak RSS 372 MiB) over 29,835 nodes and 150,964 edges,
  and every process is cold inside a stage sandbox because nothing persists. The decision between a persisted index
  and another engine waits on warm `--timings` numbers from a host run or a `TempDir` test, never from a stage.
- **The agent-task comparison has not been run.** The evaluation protocol (no document in the tree) defines four modes
  (`rg`-first, graph alone, graph plus `rg`, current loom guidance); it needs consenting projects and live agent
  runs. No dialect or resolver capability is promoted into agent guidance until fixtures and holdouts pass.
- **`scripts/retrieval-ab` has not been run.** It needs a pre-plan baseline binary built from another revision in a
  second worktree plus a release build, which the stage sandbox and worktree isolation rule out. It stays a
  post-merge operator check.
- **Pre-plan base layers** in a shared cache are parsed and discarded (`unknown variant 'inferred'`, a WARN each,
  twice per process) until rebuilt; `loom clean` or `loom init --clean` removes them.

## The Labelled Corpora Enter Loom's Own Graph

`EXCLUDED_ROOTS` (`.loom`, `.worktrees`, `target`, `node_modules`, `.git`) matches only the FIRST path
segment, so the twelve corpora under `loom/tests/fixtures/source/labeled/` (and any nested `node_modules`)
enter loom's own graph: their symbols appear in `loom map --find-all`, in census counts for the loom subproject
(the go and rust corpora count as their own subprojects), and as retrieval candidates. The test-path factor
(0.4) dampens ranking but does not exclude. Fixing it means excluding by path component anywhere in the path,
which changes `excluded` for every consumer (enumeration, census, evaluator).

## Typed Receivers, Overloads and Test Selection

- **Typed receivers and overloads are never bound.** `w.run()` with `w: Widget` (C++, Rust `widget.label()`, Go
  `stock.Add()`, Python `cart.add()`, TypeScript `store.add()`) is resolved by a compiler through the receiver's static type;
  the graph treats it as a dynamic receiver and lists the single candidate without binding, so the labelled corpora count
  these as `target_recall` misses on purpose. Overload-by-arity or by argument type (Java `this.step(1)`, C# `Step(1)`, C++
  `step(1)`) stays ambiguous with both overloads as candidates, and Ruby's lexical constant lookup (`Pricing.tax`) is
  treated as dynamic.
- **Warm cost.** A debug build on this repository measured a warm `loom map` at 3.5 s against a 1.66 s release baseline:
  `ensure_base` parses the ~97 MB base layer only to check `layer_is_current`, then `GraphStore::view` parses the ~122 MB
  view. Re-measure with a release build; a follow-up could check base currency without parsing the layer (from the view
  identity or `state.json`).
- **The labelled corpora still reach the selector's graph.** Project detection skips `fixtures` directories
  (`skills/project/scan.rs::SKIP_DIRS`), so `labeled/rust` and `labeled/go` are no runner packages, and the selection set
  is the stage's diff since its merge base, so unchanged `web/` files are not picked. A JS package without `node_modules`
  gives a note, not a failure (see [verification-v2-gates](../architecture/verification-v2-gates.md)). The graph-side root
  cause, the `EXCLUDED_ROOTS` first-segment gap above, is unchanged.

## Reachable Checks From `main` Cannot Pass Through the Loom Library Crate

A `reachable` goal-backward entry with `from: main` for a symbol of the `loom` library crate fails with every acceptance criterion green. `src/main.rs` imports the library as `loom::cli::{dispatch, Cli}`. The resolver has no package-name rule: an unanchored path is internal only when its first segment names a module under the citing file's crate root or module directory, and Cargo package names are not indexed (`context/resolve/paths/rust.rs`), so every `loom::` path from `main.rs` is external. `dispatch(..)` also has nine callable namesakes over `MAX_CANDIDATES = 8`, so not even a candidate edge exists; `append_record` from `main` passes only through 0.20 candidate edges into `build.rs#main`. A module-qualified call (`plan::serve::execute`) binds only when written `crate::commands::plan::serve::execute`. A file that declares `pub mod X;` and defines `pub fn X()` makes every qualified call `module::X()` ambiguous (`plan_server/mod.rs` `run`, `plan_server/run/mod.rs`, `pressure/mod.rs`), and a tuple-struct constructor `T(x)` in the file holding `impl .. for T` is a same-file candidate pair that never binds, so `AppDriver` is reachable only by call-style construction. A `super::<module>::install(ctx)` chain does not bind either: `open_question_counts` reaches `plan_server/review/routes.rs#install` but never `plan_server/routes.rs#install_all`, so `from: install_all` fails for anything installed through `super::`. `loom map --impact` default kinds omit `contains` and `imports`; `REACHABLE_KINDS` (`verify/goal_backward/reachable.rs`) includes both, so a file-level `from:` (a file name such as `view_route.rs`) reaches every symbol its functions call.

Choose a `from:` inside the library (a route handler such as `trace_route`, `cli::dispatch`'s callee `dispatch_plan` with a `crate::`-qualified arm, or the file that holds the caller). `loom stage dispute-criteria` has no `reachable` field, so an entry whose only origin is `main` cannot be disputed: the stage blocks and an operator amends the entry. Recovery and the two unimplemented fixes are in [unpassable-reachable-entries](unpassable-reachable-entries.md). A call inside a closure body binds to the enclosing function (`follow_counts` calls `open_question_counts` from its batch-hook closure), but a handler stored as a fn pointer in a route table has no caller edge.

## Two Outlines in One Call Abort in a Stage Sandbox

`loom map --outline` on two files in one shell call printed `corrupted double-linked list` after the first outline when the worktree sandbox left the context cache read-only. Query one file per call, or read line ranges with the Read tool.

## A Call Through a `#[path]` Module Has No Graph Edge

`loom map --callees 'loom/src/verify/criteria/confine.rs#function:prepare'` lists no edge to `confine_host.rs#wrap`, although `prepare` calls `host::wrap(...)` (`confine.rs:298`). The module `host` is declared `#[path = "confine_host.rs"] mod host;` (`confine.rs:16-17`), and the only caller the graph attributes to `wrap` is a test. A `reachable` check from `run_acceptance_with_config` to anything below `wrap` (`platform_command`, `bubblewrap`, a device-grant helper) therefore fails for a correct implementation, because `verify/goal_backward/reachable.rs` walks the same edges. Before writing such a check, run `loom map --impact <symbol>` and confirm the `from` function appears. Otherwise prove the path with a contract or test.

Importing the name and calling it bare (`use writer::decide_writer;`) gives a via-candidates edge. A function passed by value (`find_map(handback_message)`), a method call on a local enum, and a name defined many times (`refusal`, 38 definitions) bind no edge either, and `loom map --impact` defaults to depth 3 (`--depth 10` before concluding a path is missing). A sandboxed `loom check --static` can report reachable gaps through re-export and struct-type edges that the host completion run does not list.

## TSX Generic Calls Log a Syntax Error

The static-check source analysis logs `syntax error at line N: >()` for TSX test files that call a generic such as `vi.fn<...>()`. The code compiles; the analyzer cannot parse it. Revisit if a check starts depending on symbols from those files.

# Brief: statement-scanner

Plan: PLAN-loom-priority-fixes, stage `brittle-checks` (item 9). Codex unit `statement-scanner`, tier
`gpt-6.3-astra`, marked algorithmically hard (effort xhigh). Started after `lexer-engine` returned and its
`cargo check` passed. `stub-check` and `lexer-tests` run beside you and share no file with you. The unit
`statement-tests` starts after you and owns the test files.

## Purpose of the scanner (keep it)

`assertion_statements` (`loom/src/verify/integrity/statements.rs`) turns a test file into assertion
statements. The test-integrity gate compares base and head statement multisets; a statement the head lacks
raises `TI-edit`. Required behaviour after your change: an assertion lost, commented out or weakened raises;
a comment edit, or a literal or comment edit outside any assertion, raises nothing; a test added between
existing tests raises nothing.

## Rules you must follow (quoted; you open no skill file and no CLAUDE.md)

- Touch only the two files under "Files you own". No git commands, no `.loom/` paths.
- Production files stay under 400 lines, functions under 50 lines, `impl` blocks under 300 lines. `cargo fmt`
  can grow a file: aim for at most 340 lines per file. `statements.rs` is 372 lines today and must shrink.
- Write complete code: no stubs, no empty bodies, no unfinished-work markers.
- Rustdoc `-D warnings`: no broken intra-doc links, no bare `<` or `>` in doc comments (backticks around code).
  In `format!` strings a literal brace is doubled.
- Add no dependency. Comments explain non-obvious constraints in plain declarative prose.
- Do not edit `statements_tests.rs` or `tests_statements.rs` (the `statement-tests` unit owns them).

## What is wrong today (each case was traced through the current code)

| # | Language | Input | Today |
| --- | --- | --- | --- |
| 1 | rust | `assert_eq!(a, /* why */ b);` then the comment text edited | comment is code, key differs: false `TI-edit` |
| 2 | rust | `assert_eq!(` newline `compute(1, 2), /* case 1) */` newline `3,` newline `);` with `3` changed to `4` | the `)` inside the comment closes depth 0, the newline ends the statement before `3`: the edit raises nothing |
| 3 | rust | `assert!(x /* ( */);` | depth stays 1, the statement runs to the end of the enclosing block: later additions raise |
| 4 | javascript | `expect(f(a /* don't */)).toBe(1);` | the apostrophe opens a string to the line end, `))` and `;` vanish, depth stays 2 |
| 5 | javascript | `expect(s).toMatch(/\(/);` and `/"/` | regex literal brackets and quotes counted as code: the statement runs on |
| 6 | python | a docstring `"""We assert that x holds."""` | the word `assert` matches inside the string; the scan starts mid-string, the closing `"""` opens a new string and swallows the following code |
| 7 | rust, python, go, javascript | `// assert!(x);`, `# assert x == 1`, `/* assert!(x); */` | included as statements. Deleting a dead commented assertion raises (false positive). Commenting out a live `assert_eq!(a, b);` as `// assert_eq!(a, b);` yields the same statement text, so it cancels in the multiset: raises nothing (false negative) |
| 8 | kotlin | `assertEquals("""5" (""", s)` | triple quotes known to python only; the odd interior quote leaves `(` in code and inverts string parity |
| 9 | cpp | `EXPECT_EQ(n, 1'000);` | `'000);` opens a string to the line end; depth stays 1 |
| 10 | scala | `assert(s == 'sym)` | symbol opens a string to the line end |
| 11 | csharp | `Assert.Equal(@"C:\dir\", p);` | `\"` escapes the closer; the string runs on |
| 12 | go | a backtick string holding `C:\` inside `t.Errorf(...)` | backslash escapes the closing backtick of a raw string |
| 13 | ruby | `=begin` ... `assert x` ... `=end` | block comment is code, `assert` matches inside it |

Handled correctly today, keep it: brackets inside ordinary single-line strings (`assert!(s, "(");`, python
`assert s == '('`, a rust `'('` char), line comments, python triple-quoted strings. Chain today:
`Quote::opening` -> `Scanner::string_char` -> `Quote::consume`.

## Files you own (write)

- `loom/src/verify/integrity/statements.rs`
- `loom/src/verify/integrity/edits.rs` (only `normalize` and its doc comment; its inline tests stay unchanged)

## Read-only

`loom/src/verify/lexical/**` (the lexer you consume; never edit), `loom/src/verify/integrity/moves.rs` (calls
`edits::normalize` at one site; its tests must stay green), `loom/src/verify/integrity/lost.rs`,
`loom/src/verify/integrity/count.rs` (line-level `TI-assert` and `TI-decl` counts stay lexical on purpose; a
commented-out assertion is now caught by `TI-edit`; do not touch), frozen contract files
`loom/tests/assertion_scan_contracts.rs` and `loom/tests/stub_marker_contracts.rs`, and the two test files above.
Start from `loom map --outline loom/src/verify/integrity/statements.rs` and
`loom map --outline loom/src/verify/lexical/mod.rs`.

## Interfaces pinned

Unchanged: `pub(super) fn assertion_statements(content: &str, assertion: &Regex, profile: &str) -> Vec<Statement>`,
`Statement { text, key, start, end }`, `edits::normalize(text: &str, profile: &str) -> String`,
`statements_of`, `unmatched`, `lost_statements`.
Consumed from `lexer-engine` (import as `crate::verify::lexical`): `Syntax::for_id`, `lex_spans`, `span_at`,
`Span`, `SpanKind`.

## Steps

1. `assertion_statements`: `let syntax = Syntax::for_id(profile)`; `spans = syntax.map(lex_spans).unwrap_or_default()`
   once per file. For each regex match: if `span_at(&spans, found.start())` is `Some`, the match is in a
   comment or literal: skip it (`cursor = found.end()`, at least one char forward) and continue. Otherwise
   compute the start, scan, push, as today. Update the module doc and the doc of `assertion_statements`
   (it says matches in strings and comments are included).
2. `Scanner` takes `&[Span]` and keeps a span cursor. At each position: a `LineComment` span is skipped to its
   end and contributes nothing; a `BlockComment` span is skipped and contributes one space; a `Literal` span is
   copied verbatim and contributes nothing to depth, to the statement end or to the `;` and newline rules. All
   other chars go through the existing `code_char` rules unchanged (depth, `;`, newline at depth 0, closer at
   depth 0, backslash continuation). Delete `Quote`, `raw_string_hashes`, `rust_char_literal`, `line_comment`
   from this file (they live in `lexical`). Remove the comment "Block comments deliberately remain code".
3. `display_text(code, syntax)`: lex the comment-free `code` with `lex_spans`; `Literal` spans verbatim,
   whitespace elsewhere collapsed exactly as now (`flush_whitespace`).
4. `statement_start` and `prefix_boundary` (kotlin and scala infix): rewrite over the spans. A char that lies
   in a span never counts as `;`, opener or closer. The first non-blank char of the line moves to the end of
   the span that holds it, then past blanks (a line such as `/* c */ x shouldBe 1` starts at `x`).
5. `edits::normalize`: replace its hand-written quote tracking with `lex_spans(text, syntax)`: `Literal`
   spans verbatim; everywhere else (code and comment text alike, which keeps the `moves.rs` behaviour) drop
   whitespace; trailing-comma rule unchanged (`)`, `]`, `}` after `,` outside python). `syntax` from
   `Syntax::for_id(profile)`; `None` means no spans. Fix its doc comment (it claims raw strings and comments
   are not handled).

Expected after your change: case 1 key equals the key of `assert_eq!(a, b);`; case 2 key is
`assert_eq!(compute(1,2),3);` and the statement ends at the final `;`.

## Patterns

- The span cursor has no model in the tree; the shape is: `spans` sorted, one index that only moves forward,
  `span_at` only for random access (match filter, `prefix_boundary`).
- Do not copy: re-lexing from the statement start with a fresh quote state (the old `Scanner`); a separate
  quote tracker inside `normalize`.

## Traps

- `moves.rs::identity` feeds a whole function text (with comments) to `normalize`; keep comment text as code
  there. `moves_tests` and `tests_moves` (feature `source-graph`, on by default) must stay green.
- `Statement.start` and `Statement.end` stay byte offsets into the original `content`; `moves.rs` indexes with
  `start`.
- Python keeps trailing commas in keys (`(1,)` is a tuple).
- A match whose first byte is code but whose statement meets an unterminated literal: it ends at end of file as
  today; do not loop.
- `statements.rs` ends with `#[path = "statements_tests.rs"] mod tests;`; keep it.
- After your change exactly one existing test fails, `lexical_matches_inside_comments_and_strings_are_included`
  (it pins the old rule; `statement-tests` inverts it). Any other failing test is yours: fix the code.

## Check commands (they need no fixtures)

```text
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib -- verify::integrity::
cargo test --manifest-path loom/Cargo.toml --test integrity_noise_contracts
rustfmt --edition 2021 --check loom/src/verify/integrity/statements.rs loom/src/verify/integrity/edits.rs
```

If the sandbox cannot run `cargo test`, report the `cargo check` result and say so.

## Report

Files changed, check results, the one expected failing test, line counts of both files, anything unresolved.

# Brief: statement-tests

Plan: PLAN-loom-priority-fixes, stage `brittle-checks` (item 9). Codex unit `statement-tests`, tier
`gpt-6.2-sol`, started after `statement-scanner` returned. You write the tests of the rebuilt statement
scanner and invert the one pinned test.

## Rules you must follow (quoted; you open no skill file and no CLAUDE.md)

- Touch only the two files under "Files you own". No git commands, no `.loom/` paths.
- Test functions stay under 50 lines each. Test files have no length cap; keep each under 600 lines.
- Write complete tests: no empty bodies, no ignored tests, no unfinished-work markers.
- Do not edit production code. A test that fails against the scanner is reported (case, input, expected,
  actual); the orchestrator sends it to a fix worker.
- In `format!` strings a literal brace is doubled. No personal data, no machine paths.

## Files you own (write)

- `loom/src/verify/integrity/statements_tests.rs` (statement-level tests; it is a `#[path]` child of `statements.rs`)
- `loom/src/verify/integrity/tests_statements.rs` (event-level tests through `events_after`; declared by
  `integrity/mod.rs` as `mod tests_statements;`)

## Read-only

`loom/src/verify/integrity/{statements,edits,moves,lost,count,mod}.rs`, `loom/src/verify/lexical/**`, frozen
contracts `loom/tests/assertion_scan_contracts.rs` and `loom/tests/stub_marker_contracts.rs`. Start from
`loom map --outline loom/src/verify/integrity/statements_tests.rs` and
`loom map --outline loom/src/verify/integrity/tests_statements.rs`; copy the existing helper style in each file.

## Behaviour under test

`assertion_statements` skips a regex match whose first byte is inside a comment or literal; a block comment
inside a statement becomes one space and never changes depth, end or key; a literal is copied verbatim and
invisible to depth and statement end. Statement `text` is the display text, `key` the normalized text
(`edits::normalize`: whitespace dropped outside literals, trailing comma before a closer dropped outside python).

## Steps

1. In `statements_tests.rs` invert `lexical_matches_inside_comments_and_strings_are_included` to
   `matches_inside_comments_and_strings_are_not_statements`: `// assert!(x);`, `/* assert!(x); */` and
   `"assert!(x);"` each give no statements.
2. Add one test per row of this table (assert the statement count; assert `text` where there is no
   padding-whitespace question; assert `key` equality for the comment-edit cases):

| # | Language | Input | Expected |
| --- | --- | --- | --- |
| 1 | rust | `assert_eq!(a, /* why */ b);` and the same with the comment text changed | one statement each; keys equal, and equal to the key of `assert_eq!(a, b);` |
| 2 | rust | `assert_eq!(` newline `    compute(1, 2), /* case 1) */` newline `    3,` newline `);` | one statement; key `assert_eq!(compute(1,2),3);`; `end` just past the final `;`; the same text with `3` changed to `4` has a different key |
| 3 | rust | `assert!(x /* ( */);` then a second `assert!(y);` | two statements |
| 4 | javascript | `expect(f(a /* don't */)).toBe(1);` | one statement ending at the `;` |
| 5 | javascript | `expect(s).toMatch(/\(/);` and `expect(s).toMatch(/"/);` | two statements |
| 6 | python | a docstring `"""We assert that x holds."""` then `assert x == 1` | one statement `assert x == 1` |
| 7 | rust, python, go, javascript | `// assert!(x);`, `# assert x == 1`, `// t.Errorf("bad")`, `/* assert!(x); */` | no statements |
| 8 | kotlin | `assertEquals("""5" (""", s)` then another assertion | two statements; text keeps the triple-quoted string verbatim |
| 9 | cpp | `EXPECT_EQ(n, 1'000);` then another `EXPECT_EQ` | two statements |
| 10 | scala | `assert(s == 'sym)` then another `assert` | two statements |
| 11 | csharp | `Assert.Equal(@"C:\dir\", p);` then another assertion | two statements |
| 12 | go | a backtick string holding `C:\` inside `t.Errorf(...)` then another `t.Errorf` | two statements |
| 13 | ruby | `=begin` ... `assert x` ... `=end` then a live assertion | one statement |
| 14 | rust | `assert!(s, "(");` newline `assert!(t);` | two statements (ordinary strings stay handled) |
| 15 | kotlin | `/* c */ x shouldBe 1` | one statement whose text is `x shouldBe 1` |

   Use the real assertion regex of each language through the existing helper in the file (the first helper there
   builds it from the language profile); confirm in the file which languages the helper supports and use the
   profile names the testrun module defines.
3. In `tests_statements.rs` add event-level tests through `events_after` in at least three ecosystems, following
   the existing tests there: a rust commented-out assertion (line comment, then a separate test with a block
   comment) raises `TI-edit` with the statement in `detail`; the same in python (`tests/test_calc.py`,
   `# assert x == 1`), typescript (`web/calc.test.ts`, `// expect(a).toBe(1);`) and go (`pkg/calc_test.go`,
   `// t.Errorf("bad")`); a block comment text edit inside an assertion raises nothing; a new test added after
   an `expect(s).toMatch(/\(/);` line raises nothing.

## Traps

- No other existing test may change. If one fails against the new scanner, report it with its name.
- `moves_tests` and `tests_moves` are not yours; run them (below) to confirm they pass.
- `GapType`-style enums without `PartialEq` are compared with `matches!`; check the event types the same way.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib -- verify::integrity::
rustfmt --edition 2021 --check loom/src/verify/integrity/statements_tests.rs loom/src/verify/integrity/tests_statements.rs
```

If the sandbox cannot run `cargo test`, report the `cargo check` result and say so; the orchestrator runs the tests.

## Report

Files changed, check results, which table rows you tested, each failing case (input, expected, actual),
anything unresolved.

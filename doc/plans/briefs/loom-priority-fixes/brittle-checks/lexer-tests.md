# Brief: lexer-tests

Plan: PLAN-loom-priority-fixes, stage `brittle-checks` (item 9). Codex unit `lexer-tests`, tier `gpt-6.2-sol`,
started after `lexer-engine` returned. You write the unit tests of the shared lexer in `loom/src/verify/lexical/`.
Sibling units `statement-scanner` and `stub-check` run beside you and share no file with you.

## Rules you must follow (quoted; you open no skill file and no CLAUDE.md)

- Touch only the two files under "Files you own". No git commands, no `.loom/` paths.
- Test functions stay under 50 lines each; a test file has no length cap but keep each file under 600 lines.
- Write complete tests: no empty bodies, no ignored tests, no unfinished-work markers. The two test files may
  contain marker words as test data.
- Do not edit the lexer to make a test pass. A test that fails against the lexer is reported (case, input,
  expected, actual); the orchestrator sends it to a fix worker.
- In `format!` strings a literal brace is doubled. Rustdoc `-D warnings`: backticks around code in doc comments.
- No personal data, no machine paths; read repository files relative to `env!("CARGO_MANIFEST_DIR")`.

## Files you own (write)

- `loom/src/verify/lexical/tests.rs` (engine cases)
- `loom/src/verify/lexical/tests_languages.rs` (one test per language row, for_path, bound and real-file tests)

`loom/src/verify/lexical/mod.rs` already declares `#[cfg(test)] mod tests;` and
`#[cfg(test)] mod tests_languages;`. Do not edit it.

## Read-only

`loom/src/verify/lexical/{mod,literals,syntaxes}.rs` (the lexer; read the pinned interface in `mod.rs` first:
`Span`, `SpanKind`, `Syntax::{for_id, for_path, id}`, `lex_spans`, `span_at`). Start from
`loom map --outline loom/src/verify/lexical/mod.rs`. Behaviour rules: the table in
`doc/plans/briefs/loom-priority-fixes/brittle-checks/lexer-engine.md`.

## Helper

Write one small helper in `tests.rs`, `pub(super) fn render(content: &str, id: &str) -> Vec<String>`, that
lexes with `Syntax::for_id(id)` and returns one `"<kind>:<text>"` string per span (`line`, `block`, `lit`; the
span's text between its offsets). `tests_languages.rs` imports it with `use super::tests::render;` (declare the
helper `pub(super)` and keep `mod tests;` private).

## Required cases (assert exact spans through `render`)

| Language | Input | Expected |
| --- | --- | --- |
| rust | `assert!(x /* ) */);` | one block span `/* ) */`; no other span |
| rust | `/* a /* b */ c */ d` | one block span covering through the last `*/` |
| rust | `r#"a"b"#`, `fn f<'a>(x: &'a str)`, `'"'`, `b'('` | raw string one literal; lifetimes none; `'"'` and `b'('` one literal each |
| rust | `// x ( ` newline ` y` | line span `// x (` without the newline |
| go | a backtick string holding `C:\` then `/* c */` | backtick literal closes at the second backtick; one block span |
| python | `"""We assert it."""`, then `# c`, then a line with an unterminated `'it` | triple literal; line span; the lone `'` literal ends before the newline |
| javascript | `expect(s).toMatch(/\(/);` | literal `/\(/` |
| javascript | `expect(s).toMatch(/"/);` and `a / b / c` | literal `/"/`; no span for the division |
| javascript | `f(a /* don't */)` | one block span; no literal |
| javascript | `const r = a / b; // x` | line span only |
| kotlin | `assertEquals("""5" (""", s)` | one literal `"""5" ("""` |
| scala | `s == 'sym` and `'a'` | `'sym` none; `'a'` literal |
| csharp | `@"C:\dir\"` | one literal `@"C:\dir\"` |
| cpp | `1'000` and `'a'` and `0xFF'FF` | separators none; `'a'` literal |
| ruby | `=begin` and `=end` lines around text, `x = 1 # c` | one block span covering both marker lines; line span |
| php | `# c`, `// c`, `/* c */` | three comment spans |
| hash | `echo don't # note` and `a#b` | no literal for `don't`; line span `# note`; `a#b` none |
| toml | `k = """a` newline `#b"""` | one literal; no comment |
| markup | `<p>TODO</p> <!-- FIXME -->` | one block span |
| sql | `select 'a--b' -- c` | literal `'a--b'`; line span |
| any | unterminated `"` on a single-line syntax, then a second line | literal ends before the first newline; the second line is code |
| any | unterminated `/*` | block span to end of file |
| `for_path` | `a.ts`, `a.pyi`, `Dockerfile`, `Makefile`, `a.md`, `a.json`, `a.txt`, `noext` | ids javascript, python, hash, hash, then `None` four times |
| `for_id` | `typescript` and `javascript` | the same syntax (equal `id()`) |
| bound | one line of 200000 repetitions of `(/[` in javascript | lexes in under 2 seconds (assert with `Instant`) |
| `span_at` | spans of a mixed input, offsets at start, last byte, end, and in code | `Some` for `start <= offset < end`, `None` otherwise |
| real files | every `*.rs` under `loom/src/verify` and `loom/src/hooks`, every `*.ts` and `*.tsx` under `web/src`, every `*.sh` in `loom-hooks`, every `*.py` in `scripts` (skip a directory that does not exist), read from `env!("CARGO_MANIFEST_DIR")` joined with `..` where needed | no span reaches the end of the file without its own closer: for each file, the last span, if it ends at `content.len()`, must end with its own closer (`*/`, a quote or backtick, or it is a line comment). A rust or ts file that fails is a lexer bug: report it. A shell file that fails because of a heredoc (documented limit) is dropped from the sample by name, with a comment saying why |

Walk files with `std::fs` recursion (no new dependency). Engine cases (nesting, unterminated forms,
comment-before-literal order, the bound, `span_at`) go in `tests.rs`; every per-language row, `for_path`,
`for_id` and the real-file test go in `tests_languages.rs`.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib -- verify::lexical::
rustfmt --edition 2021 --check loom/src/verify/lexical/tests.rs loom/src/verify/lexical/tests_languages.rs
```

Neither test command needs fixtures. If the sandbox cannot run `cargo test`, report the `cargo check` result
and say so; the orchestrator runs the tests.

## Report

Files changed, check results, each failing case (input, expected, actual), the files dropped from the real-file
sample and why, anything unresolved.

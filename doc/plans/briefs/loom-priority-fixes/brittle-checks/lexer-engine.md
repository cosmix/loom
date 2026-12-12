# Brief: lexer-engine

Plan: PLAN-loom-priority-fixes, stage `brittle-checks` (item 9). Codex unit `lexer-engine`, tier `gpt-6.3-astra`,
marked algorithmically hard (effort xhigh). You write the shared lexer. Sibling units start after you return
and call only the interface pinned below. Nothing else is edited while you work, except the doctrine unit,
which touches only Markdown files.

## Why this exists

Two checks read source text by raw substring or by a private partial lexer:

- the artifact stub check searches whole files for words such as `TODO` (a string, an identifier or a doc line
  holding one fails a real implementation);
- the test-integrity statement scanner (`loom/src/verify/integrity/statements.rs`) knows line comments and
  strings only, so `/* ... */` counts as code, and literal forms it does not know leave a bracket open across
  later tests.

Both need to know, for every byte, whether it is code, a comment or a literal. You build that once, for every
language loom has an adapter for plus the common config formats.

## Rules you must follow (quoted; you open no skill file and no CLAUDE.md)

- Touch only the files listed under "Files you own". No git commands, no `.loom/` paths, no other file.
- Production files stay under 400 lines, functions under 50 lines, `impl` blocks under 300 lines. `cargo fmt` can
  grow a file: aim for at most 340 lines per file.
- Write complete code: no stubs, no empty bodies, no unfinished-work markers.
- The three production files you write (`lexical/mod.rs`, `lexical/literals.rs`, `lexical/syntaxes.rs`) must not
  contain the words `TODO`, `FIXME`, `todo!`, `unimplemented!` or `NotImplementedError` anywhere, comments
  included: the plan's artifact check runs the OLD substring detector on them.
- Rustdoc runs with `-D warnings`: no broken intra-doc links, no bare `<` or `>` in doc comments (put code in
  backticks). In `format!` strings a literal brace is doubled.
- Add no dependency; the lexer needs none (`regex` is not needed).
- Comments explain a non-obvious constraint in plain declarative prose. No personal data, no machine paths.

## Files you own (write)

- `loom/src/verify/mod.rs` (add ONE line, `pub(crate) mod lexical;`, in alphabetical position; nothing else)
- `loom/src/verify/lexical/mod.rs`
- `loom/src/verify/lexical/literals.rs`
- `loom/src/verify/lexical/syntaxes.rs`

`mod.rs` also declares `#[cfg(test)] mod tests;` and `#[cfg(test)] mod tests_languages;`. The unit `lexer-tests`
creates those two files after you; do not create them and do not run `cargo test` (it cannot compile without
them). `cargo check --lib` ignores them.

## Read-only

Everything else. Frozen contract files, never edited: `loom/tests/stub_marker_contracts.rs`,
`loom/tests/assertion_scan_contracts.rs`. Source of the behaviour you replace and must absorb:
`loom/src/verify/integrity/statements.rs` (`Quote`, `raw_string_hashes`, `rust_char_literal`, `line_comment`;
the `statement-scanner` unit deletes them later: do not edit that file). Language ids and extensions:
`loom/src/language/registry.rs` (`LANGUAGES`, `by_extension`, a case-insensitive lookup). Start from
`loom map --outline loom/src/verify/integrity/statements.rs` and `loom map --find-all by_extension`.

## Interfaces pinned (siblings call exactly these)

```rust
// loom/src/verify/lexical/mod.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpanKind { LineComment, BlockComment, Literal }

/// Half-open byte range of `content`; spans are ascending and never overlap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span { pub kind: SpanKind, pub start: usize, pub end: usize }

pub(crate) struct Syntax { /* private fields */ }
impl Syntax {
    pub(crate) fn for_id(id: &str) -> Option<&'static Syntax>;
    pub(crate) fn for_path(path: &std::path::Path) -> Option<&'static Syntax>;
    pub(crate) fn id(&self) -> &'static str;
}

pub(crate) fn lex_spans(content: &str, syntax: &Syntax) -> Vec<Span>;
/// The span holding `offset` (`start <= offset < end`), by binary search; `None` means code.
pub(crate) fn span_at(spans: &[Span], offset: usize) -> Option<&Span>;
```

Bytes outside every span are code. Span extents:

- `LineComment`: from the leader through the last byte before the line break (the `\n` is code).
- `BlockComment`: opener through closer inclusive; unterminated runs to end of file.
- `Literal`: opener through closer inclusive. A single-line literal that meets a line break unclosed ends
  before the `\n`. A multi-line literal unclosed at end of file runs to end of file. Prefix letters (`b`, `f`;
  `@` excepted, see C#) stay code; a Rust raw string starts at its `r`.

`for_id` accepts the registry language ids (`rust typescript javascript python go java kotlin scala csharp
ruby php swift elixir c cpp dart`; `typescript` returns the same syntax as `javascript`, so `id()` of both is
`javascript`) and the config ids `hash`, `toml`, `css`, `scss`, `markup`, `sql`. `for_path` maps by
`crate::language::registry::by_extension` first, then by this table, else `None`; exact file names are
matched case-sensitively:

| Syntax id | Extensions or exact file names |
| --- | --- |
| `hash` | `sh bash zsh yaml yml mk`, names `Dockerfile Makefile GNUmakefile` |
| `toml` | `toml` |
| `css` | `css` |
| `scss` | `scss less` |
| `markup` | `html htm xhtml xml svg vue svelte` |
| `sql` | `sql` |

Anything else (`md mdx markdown json txt csv lock`, binaries, no extension) returns `None`: no scanner.
A `.pyi` file maps to python through the registry; check the registry rows before assuming an extension.

## Rules per syntax (data in `syntaxes.rs`; mechanism in `mod.rs` and `literals.rs`)

Terms: `esc` = a backslash skips the next char (a skipped line break continues the literal); `ml` =
multi-line; `sl` = single-line (ends before a line break). Openers are tried in the order listed, longest
first. `//` = line comment `//`; `/* */` = block comment, non-nested unless marked nested.

| Id | Comments | Literals (opener, esc, extent) |
| --- | --- | --- |
| rust | `//`; `/* */` nested | raw `r"`, `r#"`, `br#"` family (no esc, ml, closes at `"` plus the same number of `#`; `r` must not follow an identifier char); `"` esc ml; `'` only when a char literal (rule below), esc |
| go | `//`; `/* */` | backtick no esc ml; `"` esc sl; `'` esc sl |
| python | `#` | `"""` esc ml; `'''` esc ml; `"` esc sl; `'` esc sl |
| javascript, typescript | `//`; `/* */` | backtick esc ml; `"` esc sl; `'` esc sl; regex literals (rule below) |
| java | `//`; `/* */` | `"""` esc ml; `"` esc sl; `'` esc sl |
| kotlin | `//`; `/* */` nested | `"""` no esc ml; `"` esc sl; `'` esc sl |
| scala | `//`; `/* */` nested | `"""` no esc ml; `"` esc sl; `'` char-literal rule |
| csharp | `//`; `/* */` | `"""` no esc ml; `@"` no esc ml (the span starts at the `@`); `"` esc sl; `'` esc sl |
| ruby | `#`; `=begin` to `=end`, both only at the start of a line | `"` esc ml; `'` esc ml; backtick esc ml |
| php | `//` and `#`; `/* */` | `"` esc ml; `'` esc ml; backtick esc ml |
| swift | `//`; `/* */` nested | `"""` esc ml; `"` esc sl |
| elixir | `#` | `"""` esc ml; `'''` esc ml; `"` esc ml; `'` esc ml |
| c, cpp | `//`; `/* */` | `"` esc sl; `'` esc sl, but not when it is a digit separator (rule below) |
| dart | `//`; `/* */` nested | `'''` esc ml; `"""` esc ml; `"` esc sl; `'` esc sl |
| hash | `#` only at line start or after whitespace | `"` esc ml; `'` no esc ml; an opener counts only at line start or after whitespace or one of `= : , ( [ { \| & ; < > !` (write plain `|` in code) |
| toml | as `hash` | as `hash` plus `"""` esc ml and `'''` no esc ml (tried first) |
| css | `/* */` | `"` esc sl; `'` esc sl |
| scss | `//`; `/* */` | as `css` |
| markup | `<!--` to `-->` | none |
| sql | `--`; `/* */` | `'` no esc ml; `"` no esc sl |

Rules:

- Comment openers are tested before literal openers at every code position, so `//` inside code starts a
  comment and a quote inside a comment opens nothing.
- Char-literal rule (rust and scala `'`): the quote opens a literal only when the text after it is `x'`
  (one char, then `'`), or `\` followed within 10 chars on the same line by a closing `'`. Otherwise it is code
  (a Rust lifetime or label, a Scala symbol). This is the existing `rust_char_literal` logic: move it, do not
  keep a copy.
- Digit separator (c, cpp): a `'` is code when the char before it is an ASCII hex digit, the char after it is
  an ASCII hex digit, and the identifier-character run ending before it starts with an ASCII digit
  (`1'000`, `0xFF'FF`). `u8'a'` and `'a'` stay literals.
- Regex literal (javascript, typescript): at a `/` that does not begin `//` or `/*`, when the previous
  significant (non-whitespace, non-comment) char is absent or one of `( , = : [ ! & | ? { } ; + - * % < > ~ ^`,
  or the previous word is one of `return typeof case do else in of void delete throw new yield await`, scan
  to the closing `/`: a `\` skips one char, a `[` ... `]` class ignores `/`, a line break or reaching
  `MAX_REGEX_LITERAL_BYTES` (1024, a private `const`, with a comment: raise only if a real regex exceeds it) means
  it was not a regex and the `/` is code. On success the span ends at the closing `/` (flags stay code).
  After `)`, `]`, an identifier or a number a `/` is division.
- Nested block comments count `/*` against `*/`.
- Each syntax lexes in one forward pass, O(n); no backtracking over earlier bytes. The only bounded look-ahead
  is the regex scan (1024), the char-literal rule (10) and the raw-string closer search, which consumes what it
  scans. A line of 200000 repetitions of `(/[` in javascript must lex in well under a second: the regex scan
  gives up at the bound and the cursor then advances by one char, so make the failed-candidate cost bounded
  per position and not quadratic in line length (a candidate that fails at a bracket class must not rescan
  from the same start; once a scan has hit the bound or a line break, no later `/` on that line may rescan
  further than the bound).
- Do not support heredocs (ruby, php, shell), Swift `#"` raw strings, C++ `R"d(` raw strings, JavaScript
  template-literal interpolation nesting, Ruby `%q()` and Elixir sigils. Put one comment line above the table
  in `syntaxes.rs` that lists these limits and says to add a rule when a report names one.

## Steps

1. `mod.rs`: types, `Syntax` (private fields: id, line comment leaders, block comment rules, literal rules,
   `regex_literals: bool`, `comment_needs_space_before: bool`, `quote_needs_boundary: bool`), `lex_spans`,
   `span_at`. The main loop is one `while` over byte positions that advances on char boundaries; keep each
   function under 50 lines. Acceptance: `cargo check --manifest-path loom/Cargo.toml --lib`.
2. `literals.rs`: opener matching (plain, raw Rust, char-literal lookahead, digit-separator aware) and
   `scan_literal(content, pos, rule) -> usize` returning the end offset. Move the existing `Quote` behaviour
   here.
3. `syntaxes.rs`: the table above as `static` data, `for_id`, `for_path`. Match extensions with the
   registry's case-insensitive lookup; file names exactly.
4. `loom/src/verify/mod.rs`: the one registration line.

## Patterns

- Copy from `loom/src/verify/integrity/statements.rs`: `Quote::opening` and `Quote::consume` mechanics,
  `raw_string_hashes`, `rust_char_literal`.
- Do not copy: opener choice keyed on a profile name string; `'` ending only at a line break for every
  syntax; triple quotes for python only.

## Check commands (run these; they need no fixtures)

```text
cargo check --manifest-path loom/Cargo.toml --lib
rustfmt --edition 2021 --check loom/src/verify/lexical/mod.rs loom/src/verify/lexical/literals.rs loom/src/verify/lexical/syntaxes.rs
```

If `rustfmt --check` reports differences, run `rustfmt --edition 2021` on those three files. Do not run
`cargo test` or clippy.

## Report

Report: files changed, the check results, any rule in the table you could not implement as written (name it), the final line counts of the three
production files, anything unresolved.

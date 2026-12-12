# Brief: stub-check

Plan: PLAN-loom-priority-fixes, stage `brittle-checks` (item 9). Codex unit `stub-check`, tier `gpt-6.2-sol`,
started after `lexer-engine` returned and its `cargo check` passed. `statement-scanner` and `lexer-tests` run
beside you and share no file with you.

## What the check is for

`verify_artifacts` (`loom/src/verify/goal_backward/artifacts.rs`) proves each stage artifact exists, is not
empty and holds a real implementation. Today `check_artifact_file` searches the whole file text for eight
substrings (`TODO`, `FIXME`, `unimplemented!`, `todo!`, `panic!("not implemented`, `pass  # TODO`,
`raise NotImplementedError`, `throw new Error("Not implemented`) in every file except Markdown. A string
literal, an identifier such as `TODO_LIST`, a doc line or a fixture that holds one fails a finished file.
A stub marker means a stub only in two places: a comment that is a marker, and a placeholder body in code.

## Rules you must follow (quoted; you open no skill file and no CLAUDE.md)

- Touch only the three files under "Files you own". No git commands, no `.loom/` paths.
- Production files stay under 400 lines, functions under 50 lines. `cargo fmt` can grow a file: aim for at most
  340 lines. Test files have no length cap; test functions stay under 50 lines.
- Write complete code: no stubs, no empty bodies. `stubs.rs` necessarily holds the marker words in its regexes;
  the doc comments of `artifacts.rs` must not hold them.
- Rustdoc `-D warnings`: no broken intra-doc links, no bare `<` or `>` in doc comments; a CLI or code
  placeholder in a doc comment goes in backticks. In `format!` strings a literal brace is doubled.
- Add no dependency (`regex` is already a dependency). No personal data, no machine paths.
- `GapType` has no `PartialEq`: compare with `matches!`.

## Files you own (write)

- `loom/src/verify/goal_backward/artifacts.rs`
- `loom/src/verify/goal_backward/artifacts/stubs.rs` (new)
- `loom/src/verify/goal_backward/artifacts/stubs/tests.rs` (new)

## Read-only

`loom/src/verify/lexical/**` (the lexer; finished before you start), `loom/src/verify/goal_backward/result.rs`
(`GapType::ArtifactStub`, `VerificationGap`), `loom/src/verify/goal_backward/mod.rs` (do not edit: you add your
module from `artifacts.rs`, where `mod stubs;` resolves to `artifacts/stubs.rs`), frozen contracts
`loom/tests/stub_marker_contracts.rs` and `loom/tests/assertion_scan_contracts.rs`. Start from
`loom map --outline loom/src/verify/goal_backward/artifacts.rs` and
`loom map --outline loom/src/verify/lexical/mod.rs`.

## Interfaces pinned

Unchanged public surface: `verify_artifacts(&[String], &Path) -> Result<Vec<VerificationGap>>`; a stub gap has
`gap_type == GapType::ArtifactStub`; its `description` names the file path.
New, in `stubs.rs`: `pub(super) struct StubMarker { pub text: String, pub line: usize }` and
`pub(super) fn find_stub_marker(path: &Path, content: &str) -> Option<StubMarker>`. `line` is 1-based.
Consumed: `crate::verify::lexical::{Syntax, SpanKind, lex_spans, span_at}`.

New description text: `Artifact contains stub '<text>' at line <n>: <path>`; suggestion
`Replace '<text>' with actual implementation`.

## Behaviour (settled)

1. Syntax: `Syntax::for_path(path)`. `None` (Markdown, JSON, text, lock files, anything with no scanner): no
   stub check at all. The existence and emptiness checks still apply. This keeps the old Markdown exemption and
   extends it to every format with no comment syntax loom can read. Do not fall back to a raw substring search
   for such files. State this in the doc comment of `verify_artifacts`.
2. Lex once: `lex_spans(content, syntax)`.
3. Comment marker: in each `LineComment` or `BlockComment` span's text, case-sensitive `TODO` or `FIXME` as a
   whole word counts when it is the first word of a line of the comment (after the leader and decoration
   chars) or is followed by `:` or `(`. One compiled `regex::Regex` in a `std::sync::LazyLock`:
   `(?m)^[\s/*#!;%<>=\-]*(?:TODO|FIXME)\b|\b(?:TODO|FIXME)\s*[:(]`. A word inside a longer identifier
   (`TODO_LIST`, `TODOS`) never counts (`\b`). Apply it to the span text and add the span's start offset to the
   match offset.
4. Placeholder body: a regex from the table below counts only when the first byte of its match is code
   (`span_at(&spans, m.start()).is_none()`). The same text inside a string, a comment or a doc line does not
   count. `Syntax::id()` selects the list; `typescript` shares `javascript`.

| Syntax id | Placeholder regexes (Rust `regex` syntax; write plain `\|` as `|` in code) |
| --- | --- |
| rust | `\b(?:todo\|unimplemented)!\s*[(\[{]` ; `(?i)\bpanic!\s*\(\s*"not implemented` |
| python, ruby | `\braise\s+NotImplementedError\b` |
| javascript | `(?i)\bthrow\s+new\s+Error\s*\(\s*["'`]not implemented` |
| go | `(?i)\bpanic\s*\(\s*"not implemented` |
| java | `(?i)\bthrow\s+new\s+[\w.]*(?:Exception\|Error)\s*\(\s*"not implemented` |
| kotlin | `\bTODO\s*\(` ; `\bNotImplementedError\s*\(` |
| scala | `\?\?\?` ; `\bthrow\s+new\s+NotImplementedError\b` |
| csharp | `\bthrow\s+new\s+(?:System\.)?NotImplementedException\b` |
| php | `(?i)\bthrow\s+new\s+\\?\w+\s*\(\s*["']not implemented` |
| swift | `(?i)\bfatalError\s*\(\s*"(?:not implemented\|unimplemented)` |
| dart | `\bthrow\s+UnimplementedError\b` |
| elixir | `(?i)\braise\s+"not implemented` |
| c, cpp | `(?i)\bthrow\s+[\w:]+\s*\(\s*"not implemented` |
| hash, toml, css, scss, markup, sql | none (comment markers only) |

   The old `pass  # TODO` pattern is covered by the comment marker. `raise NotImplementedError` keeps counting
   everywhere in python and ruby, abstract methods included (existing behaviour, unchanged).
5. Result: the match with the smallest byte offset over both kinds; one marker per file. `line` = 1 + count of
   `\n` before that offset. `text` is the matched text trimmed, cut to 40 chars.
6. Keep `ArtifactEmpty` first, `safe_read::read_bounded` and `MAX_VERIFICATION_FILE_BYTES` as they are. Remove
   `STUB_PATTERNS`, the `is_markdown` code and its comment from `artifacts.rs`; update the doc comment of
   `verify_artifacts` (item 3) to describe comment and placeholder markers and the no-scanner rule.

## Steps

1. `artifacts.rs`: add `mod stubs;`; replace the substring loop in `check_artifact_file` with
   `find_stub_marker`. Acceptance: `cargo check` passes and the existing inline tests stay green.
2. `stubs.rs`: `find_stub_marker`, the two `LazyLock`s (comment regex, per-id placeholder table), and
   `#[cfg(test)] mod tests;`. Each function under 50 lines.
3. `stubs/tests.rs`: through `find_stub_marker` and through `verify_artifacts` with `TempDir` files. One test per
   row:

| File | Content | Expected |
| --- | --- | --- |
| `a.rs` | `const L: &str = "TODO: x";` | none |
| `a.rs` | `fn TODO_LIST() {}` and `//! mentions unimplemented! and todo!()` | none |
| `a.rs` | `// TODO: wire` | marker `TODO`, line as written |
| `a.rs` | `/// helper` newline `fn f() { todo!() }` | marker `todo!(`, line 2 |
| `a.rs` | `panic!("not implemented yet")` | marker |
| `a.ts` | `const m = "throw new Error(\"Not implemented\")";` | none |
| `a.ts` | `/* FIXME: later */` and, separately, `throw new Error("Not implemented")` | marker each |
| `a.py` | `MSG = "raise NotImplementedError"` plus `# explains the TODO app` | none |
| `a.py` | `def f():` newline `    raise NotImplementedError` | marker, line 2 |
| `a.go` | `var s = "panic(\"not implemented\")"` | none; `panic("not implemented")` marker |
| `a.kt` | `fun f() = TODO("later")` | marker; `// TODO(bob): x` marker |
| `a.html` | `<p>TODO list</p>` and, separately, `<!-- TODO: markup -->` | none; marker |
| `a.yaml` | `title: "TODO"` and, separately, `# FIXME: set` | none; marker |
| `data.json`, `notes.txt`, `README.md` | any marker word | none (no scanner) |
| `a.rs` | `// see the TODO list` | none (not first word, no `:`) |
| `a.rs` | file whose first marker is a placeholder at line 9 and a comment marker at line 3 | line 3 |

   Keep the existing inline tests of `artifacts.rs` unchanged; copy the `TempDir` test style of
   `trailing_globstar_...` there.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib -- verify::goal_backward::artifacts::
rustfmt --edition 2021 --check loom/src/verify/goal_backward/artifacts.rs loom/src/verify/goal_backward/artifacts/stubs.rs loom/src/verify/goal_backward/artifacts/stubs/tests.rs
```

Neither command needs fixtures. If the sandbox cannot run `cargo test`, report the `cargo check` result and say
so; the orchestrator runs the tests.

## Report

Files changed, check results, any table row you changed and why, doc mismatches you saw, anything unresolved.
Do not edit README or skill files: the `doctrine-sync` unit owns them.

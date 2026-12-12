# Brief: doctrine-sync

> README hand-over: `README.md` is not in this stage's `files:`. Do not edit it. Where this brief names a README sentence, put the old and new text in your report instead; the plan's `knowledge-distill` stage applies every README sentence once all stages have merged.

Plan: PLAN-loom-priority-fixes, stage `brittle-checks` (item 9). Codex unit `doctrine-sync`, tier
`gpt-6.1-terra`, effort medium. You rewrite the sentences that the new stub and statement rules make false.
You edit Markdown only and run no build.

## The new rules (what the sentences must say)

Artifact stub check (`verify_artifacts`): a file is a stub gap when it holds a stub marker of one of two kinds.
(1) A comment marker: `TODO` or `FIXME`, whole word, case sensitive, inside a comment, when it is the first
word of a comment line or is followed by `:` or `(`. (2) A placeholder body in code, per language:
`todo!()`, `unimplemented!()` or `panic!("not implemented ...")` in Rust; `raise NotImplementedError` in Python
and Ruby; `throw new Error("not implemented ...")` in JavaScript and TypeScript; `panic("not implemented ...")`
in Go; `TODO("...")` in Kotlin; `???` in Scala; `NotImplementedException` in C#; a throw with a not-implemented
message in Java, PHP, C and C++; `fatalError("not implemented")` in Swift; `UnimplementedError` in Dart; a
`raise` with a not-implemented message in Elixir. A marker word inside a string literal, an identifier
(`TODO_LIST`) or a sentence in a comment that merely mentions it does not count. A file type loom has no
scanner for (Markdown, JSON, text, lock files, anything unknown) gets no stub check; the existence and
emptiness checks still apply. A bare `pass` was never rejected. The gap text names the marker, its line and
the path.

Assertion statements (test integrity, `TI-edit`): a statement starts at a match of the language's assertion
pattern and ends at the first `;` or line break at bracket depth zero. A match inside a comment or a string
literal starts no statement, so commenting an assertion out removes the statement and raises `TI-edit`. Line
comments, block comments and string, raw-string and regex literal forms of the language never change depth or
end; comments, whitespace and trailing commas outside strings do not change the statement's identity.

## Rules you must follow (quoted; you open no skill file and no CLAUDE.md)

- Touch only the three files under "Files you own". No git commands, no `.loom/` paths, no source files.
- Plain declarative prose. No emojis added. Every fenced block carries a language. No personal data, no
  machine paths. Do not mention AI assistants.
- Change only the sentences listed below; keep headings, tables and every other line as they are.
- Keep the markdown table alignment of any table you touch.

## Files you own (write)

- `README.md`
- `skills/loom-wiring-test/SKILL.md`
- `skills/loom-plan-writer/references/v2-contracts.md`

## Edits

1. `README.md`, section "Verification that outlives the agent's opinion", the `artifacts` bullet: replace the
   parenthesis "(stub detection rejects `TODO`, `FIXME`, `unimplemented!`, `todo!`, `pass`, `NotImplementedError`)"
   with a short parenthesis that names the two kinds and holds the exact phrase `placeholder body`, for example
   "(stub detection rejects a `TODO` or `FIXME` comment marker and a placeholder body such as `todo!()` or
   `raise NotImplementedError`; a marker word in a string or identifier does not count)".
2. `README.md`, section "Verification Is Enforced, Not Self-Reported", the sentence beginning "Artifact
   verification treats a stub as a failure": rewrite it to the same rule, without "a bare `pass`": a file that
   exists but carries a `TODO` or `FIXME` comment marker or a placeholder body does not count as delivered.
3. `skills/loom-wiring-test/SKILL.md`, section "artifacts" (`rg -n 'contains a stub pattern'`): the sentence
   "A file is a gap if it is missing, empty after trimming whitespace, or contains a stub pattern" keeps its
   first two parts; replace the fenced eight-marker block and the two warning bullets ("Markdown files ... skip
   stub detection" and "Stub matching is a plain substring scan ...") with: the two marker kinds and the
   per-language placeholder list from "The new rules"; a bullet that a file type with no scanner (Markdown,
   JSON, text, lock files) gets no stub check, written with the exact phrase `no scanner`; a bullet that a
   marker word in a string, an identifier or prose inside a comment is fine, and that `TODO:` or `FIXME(name)`
   at the start of a comment is a stub. Keep the "no minimum byte size" bullet and the "Point at
   implementation files" bullet. The fenced block, if you keep one, uses the language tag `text`.
4. `skills/loom-wiring-test/SKILL.md`, the checklist line "`artifacts` are specific implementation files that
   contain no stub text and aren't markdown-exempt where you needed stub detection": rewrite to say the
   artifacts are specific implementation files in a language loom scans, and that a file type with no scanner
   gets no stub check.
5. `skills/loom-plan-writer/references/v2-contracts.md`, section "5. What completion enforces in v2", bullet
   `TI-edit-<path>`: rewrite the second sentence to the statement rule above. It must hold the exact phrase
   `starts no statement` and must keep the words `assertion statement` in the bullet; the rest of the bullet
   (a reflow, a rewrap beside a real edit and a statement moved within its file raise nothing; a changed or
   deleted statement does; the JS chain split before `.toBe`) stays. Section 5 must still contain the words
   `loosens` and `loom hook reviewer-brief` (a test pins all three; do not touch the lines that hold the last
   two).

## Check commands

```text
rg -n 'placeholder body' README.md
rg -n 'no scanner' skills/loom-wiring-test/SKILL.md
rg -n 'starts no statement' skills/loom-plan-writer/references/v2-contracts.md
rg -n 'bare .pass.' README.md skills/loom-wiring-test/SKILL.md
```

The first three each print at least one line; the last prints nothing. No build, no test, no formatter.

## Report

Files changed, the check output, any sentence you could not find as described (name it), anything unresolved.

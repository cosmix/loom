# Brief: lexer-conditional

Plan: PLAN-loom-priority-fixes, stage `bash-guard-parse-interest` (item 11). Codex unit `lexer-conditional`, tier `gpt-6.2-astra`, algorithmically hard, effort xhigh, budget twice a sol unit, finish inside 1500 s. You start after `lexer-limits` returned: `ParseError::ExtglobCommand`, `splice.rs` and the bash differential harness exist.

## Why this exists

The shell lexer refuses `#` that starts a word inside `[[ ... ]]` as ambiguous (`Hash::Ambiguous`), because bash reads it as regex text inside the operand of `=~` and as a comment everywhere else, and the scanner does not know which it is in. So `[[ x =~ (a #) ]]` and `[[ ( -n x ) ]] # note` make a guard fail with no way to run a valid command. You track the `=~` operand, so `#` is decided by bash's own rule, and you give the other refusal, an extglob where a command name may stand, its own error with a remedy.

## Rules you must follow (quoted; you open no skill file and no CLAUDE.md)

- Touch only the files listed under "Files you own". No git commands, no `.loom/` paths.
- Production files stay under 400 lines (`syntax.rs` is at 371: the operand state goes in the new `syntax/conditional.rs`), functions under 50 lines. `cargo fmt` can grow a file: aim for at most 380 lines per production file.
- Write complete code: no stubs, no empty bodies, no unfinished-work markers. Add no dependency.
- Rustdoc runs with `-D warnings`: no broken intra-doc links, no bare `<` or `>` in doc comments.
- The lexer must report every command bash would run (extra commands are allowed, fewer are the bug). Where bash reads text two ways and the scanner cannot tell, the scan stays refused (`Ambiguous`); never guess toward fewer commands.
- Compile first with `cargo test --manifest-path loom/Cargo.toml --lib --no-run`; probes of bash run only through the harness in `bash_differential_tests.rs`, which caps them.

## Files you own (write)

- `loom/src/parser/shell_lex/syntax/conditional.rs` (new, in a new directory `syntax/`; `syntax.rs` declares it with a plain `mod conditional;`, which resolves to that path because `syntax.rs` is a non-`mod.rs` file module. Do not edit `shell_lex.rs`)
- `loom/src/parser/shell_lex/syntax.rs`
- `loom/src/parser/shell_lex/scan.rs`
- `loom/src/parser/shell_lex/grammar_tests.rs`
- `loom/src/parser/shell_lex/nesting_tests.rs`

## Read-only

Everything else, including `parse.rs`, `splice.rs`, `tests.rs`, `bash_differential_tests.rs` (call its `pub(super) fn agrees(script: &str, markers: &[&str])` and `run_bash`), `shell_lex.rs` and the frozen contract `loom/tests/bash_guard_parse_interest_contracts.rs`.

## Interfaces pinned

- `Hash` in `syntax.rs` keeps exactly two variants, `Comment` and `Literal`; `Hash::Ambiguous` is deleted, and so is the `Hash::Ambiguous` arm of `scan.rs::Scanner::hash`.
- `ParseError::Ambiguous` stays (other cases use it: `${x:-$'a'}` inside double quotes, a `)` while a `case` or `[[` is open, heredoc delimiters holding substitutions, `ambiguous |= pending heredoc in words`).
- `syntax/conditional.rs`: `#[derive(Debug, Default)] pub(super) struct RegexOperand` owned by `Syntax` (a new field), with methods you choose; it records (a) that the previous plain unquoted word directly inside the `[[` frame was `=~`, (b) whether the scanner is inside the operand, (c) the parenthesis depth inside the operand. Documented in plain prose on the type.
- `scan.rs::Scan` gains `pub extglob_command: bool`; `Scan::error` returns `Some(ParseError::ExtglobCommand)` when it is set after the `unterminated`, `too_deep` and `too_large` causes and before `Ambiguous`.
- `syntax.rs::Syntax` gains `pub(super) extglob_command: bool`; `Scanner::paren_kind` sets it (and no longer sets `ambiguous`) for the case that sets `self.syntax.ambiguous |= self.syntax.command || self.syntax.lead == Some(Lead::Name)` today; the scanner copies it into `out.extglob_command` where it copies `ambiguous` (`scan.rs` around line 160).

## Bash's rule for the `=~` operand (what you implement)

After the word `=~` inside `[[ ]]`, bash reads the next word as a regular expression. That word starts at the first non-blank character after `=~` and:

- may hold `(`...`)` groups; whitespace inside a parenthesis group belongs to the word, and the parentheses must balance;
- may hold `|`, `&` and other operator characters only inside such a group or glued to word text (outside a group an unquoted `|`, `&&`, `||` or `)` ends the word as in any `[[ ]]` expression: keep today's behaviour for those; the cases below are what you must get right);
- ends at unquoted whitespace, or at `]]` when it follows whitespace, outside its own parentheses.

A `#` that starts a word inside this operand (after `(`, after `|`, after whitespace inside a group) is regex text: `Hash::Literal`. A `#` that starts a word anywhere else inside `[[ ]]` (after `[[`, after a `(` that opened a `[[` parenthesis, glued to the `)` closing one, after the closing `]]` and whitespace) starts a comment: `Hash::Comment`. A `#` in the middle of a word is text and never reaches `hash()`; only a word-initial `#` does.

## Steps (dependency order, each with its acceptance)

1. Read `syntax.rs` (`Frame`, `Syntax::open/close/operator/word/hash`), `scan.rs::Scanner::hash` and the places that call `Syntax::word`, and design the smallest `RegexOperand` that decides the cases below. Start from `loom map --outline loom/src/parser/shell_lex/syntax.rs`.
2. Implement it; delete `Hash::Ambiguous` and the `ambiguous` result of the `[[` parenthesis `#` cases (`syntax.rs` lines near 219 to 225).
3. Route the extglob case as pinned. Acceptance: `parse("!(x) ls")`-style inputs at command position give `Err(ParseError::ExtglobCommand)`; `echo !(a)` (not a command name) is unchanged.
4. Differential cases (put them in `grammar_tests.rs`, calling `super::bash_differential_tests::agrees`; each script's candidate commands are `echo M<n>`, the markers are what real bash prints):
   - `[[ "a #" =~ (a #) ]] && echo M1` (the `#` is regex text, so bash prints `M1` and the lexer must see `echo M1`);
   - `[[ x =~ a|#b ]] && echo M2` (run bash, assert agreement with whatever it prints: a regex that does not match prints nothing, and then the lexer is only required to parse without error and to see `echo M2` as a command, since extra commands are allowed);
   - `[[ "a#b" =~ (a)#b ]] && echo M3`;
   - `[[ x =~ (a) ]] #c` then a newline and `echo M4`;
   - `[[ ( -n x ) ]]` then a newline and `echo M5`, and `[[ ( -n x ) ]] # echo hidden` (nothing hidden printed: the lexer must not see `echo hidden` as a command).
   When bash (3.2 or 5) disagrees with the hand-written expectation, the lexer follows bash; report the case.
5. Pinned tests you own, edit exactly: `grammar_tests.rs` `text_bash_reads_inside_words_opens_no_heredoc_or_comment`: the first two inputs of the second loop (`[[ x =~ (a<<E) ]] && echo m\ngit add -A\nE` and `[[ x =~ (a #) ]] ; git add -A`) now parse and still show `git add -A` (assert with `sees_git_add` and `parse(..).is_ok()`); the third (`cat <<E; [[ x =~ (a\nE\n) ]]\ngit add -A`) stays `Err(ParseError::Ambiguous)`. `context_bash_reads_two_ways_fails_closed`: the first three inputs (`!(`, `@()`, `function @()`) expect `Err(ParseError::ExtglobCommand)`; the remaining two stay `Ambiguous`. Correct the doc comment of `sees_git_add` ("which every guard treats as a block"): it now says a parse failure counts as seen because the guard's entry decides it separately. `a_hash_glued_to_a_word_paren_is_no_comment` and the `[[` cases in `nesting_tests.rs` keep their assertions; they must still pass. `grammar_tests.rs:197` and `:220` stay unchanged.

## Patterns

- `syntax.rs::Syntax` frame stack (`Frame::Conditional`, `Frame::Paren(Paren::Conditional)`) and `closed: Option<Paren>`: keep them; add the operand state beside them.
- `parse.rs::Builder::nested` is the model for nested scripts; you do not touch it.

## Traps

- Two wrong fixes are both tested. Reading every `#` inside `[[ ]]` as literal makes the lexer treat the comment in `[[ ( -n x ) ]] # git add -A` as a command, so a commented command blocks. Reading every `#` as a comment makes the lexer drop the rest of the line after `[[ x =~ (a #) ]]`, so `[[ x =~ (a #) ]] && git add -A` hides the command; the second is the dangerous direction.
- Backslash-newline joins lines before `#` is judged (`scan.rs::hash` looks past them): keep that.
- The same scanner serves `lex` (flat tokens for criterion lints): run their tests.
- Do not add a lexer mode that reads less text as commands.

## Check commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib --no-run
cargo test --manifest-path loom/Cargo.toml --lib -- parser::shell_lex:: plan::schema::validation:: testrun::
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/parser/shell_lex/syntax/conditional.rs loom/src/parser/shell_lex/syntax.rs loom/src/parser/shell_lex/scan.rs loom/src/parser/shell_lex/grammar_tests.rs loom/src/parser/shell_lex/nesting_tests.rs
```

## Report

Files changed; check results; each construct with bash's reading and the lexer's; any case where bash 3.2 and a newer bash differ; line counts of `syntax.rs` and `conditional.rs`; anything unresolved.

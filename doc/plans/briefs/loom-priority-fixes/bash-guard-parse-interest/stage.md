### Stage: bash-guard-parse-interest — Per-guard parse interest, larger splice limits and fewer lexer refusals

Necessity: Q2 file overlap — `loom/src/hooks/guard/entry.rs`, the registry and `loom/src/parser/shell_lex/**` are one territory that no other stage of the plan edits, and the entry rule cannot ship before the lexer changes its refusals without leaving ordinary commands blocked.

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| §2 item 7 (bug #7); addendum 3.2 | Every guard exits 2 on a command the lexer cannot parse, including the advisory guards (`prefer-modern-tools`, `poll-guard`) and `worktree-isolation`, so a lexer limit refuses a valid command with no way to run it | `loom hook run <name>` (`entry.rs::run_guard`) asks `registry::interest::blocks_on_unparsed(name, text)` before it refuses an `Unparsed`; a guard with interest `Never` allows, a blocking guard refuses only when the text can reach one of that guard's blocks | contracts `unparsed-needle-rule`, `fail-open-guards` |
| §9.4 item 1 (`MAX_SPLICE_BYTES`, `MAX_SPLICE_LEVELS`) | `sh -c` scripts over 16 KiB and splices nested past 2 levels are refused | `MAX_SPLICE_BYTES` 16384 to 131072 (128 KiB), `MAX_SPLICE_LEVELS` 2 to 4; every other bound stays | contract `lexer-limits-and-conditionals` |
| §9.4 item 1 (`Syntax::hash`) | `#` inside `[[ ]]` is refused as ambiguous, so `[[ x =~ (a #) ]]` and `[[ ( -n x ) ]] # note` make a guard fail | `=~` operands are tracked: `#` is literal inside the operand and a comment everywhere else; `Hash::Ambiguous` is deleted | contract `lexer-limits-and-conditionals`; differential tests |
| §9.4 item 1 (extglob in command position) | `!(..)` or `@(..)` where a command name may stand is refused with the generic ambiguity message | Still refused (bash reads it as a subshell with extglob off and a glob command name with it on, and the hook cannot see the shell option), now with `ParseError::ExtglobCommand` and a remedy message | contract `lexer-limits-and-conditionals` |

**Differs from the proposal**

| Proposal | Code | This stage | Why it still resolves the finding |
| --- | --- | --- | --- |
| Addendum 3.2: "never fail closed on `ParseError` for non-control commands" | `ctx.parse()?` runs in every guard before it knows whether the command concerns it (`git/git_add.rs::check`, `git/commit_filter/mod.rs::check`, `discipline/poll_guard/mod.rs::check`, `tools/modern_tools/mod.rs::check`); with no tree the only text a rule can read is the raw command | One rule in the entry point: a blocking guard still refuses an unparsable command, but only when the text names a word that guard's parsed check needs; guards whose blocks are retriable advice or backed by the sandbox allow | The rule only narrows the set of unparsable commands that block, and each guard's row (below) is proved against that guard's parsed check at HEAD |
| A shared needle list for every blocking guard plus per-guard extras (source design) | `commit-filter::indirection_intent` blocks `x=commit; $G $x ...` with no `git` in the text | `commit-filter` carries one extra needle, `commit`; the other rows follow the source design | A command the guard blocks when it parses must pass the same test when it does not |

**Design**

Interest table and entry rule (worker `parse-interest`):

- `loom/src/hooks/guard/registry/interest.rs` (new, declared by `registry.rs` as `pub(crate) mod interest;`): `pub(crate) enum ParseInterest { Never, Blocking { also_all: &'static [&'static str], also_any: &'static [&'static str] } }` (`Clone, Copy`); `const INTERESTS: &[(&str, ParseInterest)]`; `pub(crate) fn parse_interest(name: &str) -> ParseInterest` (a name absent from the table is `Never`); `pub(crate) const UNPARSED_NEEDLES: &[&str] = &["loom", "relay_v1", "git"]`; `pub(crate) fn normalized(text: &str) -> String` (remove every backslash-newline pair, then every `'`, `"` and `\`, then ASCII-lowercase); `pub(crate) fn mentions_all(text, needles) -> bool` and `mentions_any`, both true when `text` contains `$'` (ANSI-C quoting can spell any byte), else tested on `normalized(text)`; `pub(crate) fn blocks_on_unparsed(name: &str, text: &str) -> bool`: `Never` is false; `Blocking` is `mentions_any(text, UNPARSED_NEEDLES) || (!also_all.is_empty() && mentions_all(text, also_all)) || (!also_any.is_empty() && mentions_any(text, also_any))`; `#[cfg(test)] pub(crate) fn interest_names()` for the registry test.
- `entry.rs::run_guard`: the `Some(Err(Unparsed))` arm moves to a helper `refuse_unparsed(guard, ctx, err) -> i32` (keeps `run_guard` under 50 lines); it returns 0 without output when `!blocks_on_unparsed(guard.name, ctx.command().unwrap_or(""))`, else the existing `[<guard>/unparsed]` refusal. No registration, CLI, `Guard` struct, verdict or ledger change.
- `verify/matchers/mod.rs` gains `pub(crate) const VERIFY_PROGRAMS: &[&str]`, the lowercase program names `check_program` and its helpers recognise at HEAD: `python`, `bundle`, `php`, `uv`, `npm`, `bun`, `pnpm`, `yarn`, `cargo`, `go`, `pytest`, `tsc`, `eslint`, `make`, `sbt`, `rake`, `rails`, `dotnet`, `swift`, `mvn`, `mvnw`, `gradle`, `gradlew`, `dart`, `flutter`, `mix`, `node`, `vitest`, `jest`, `mocha`, `rspec`, `phpunit`, `pest`, `ctest`, `unittest` (`python3.11` and the like contain `python`). A unit test in `matchers/tests.rs` runs a sample command per matcher arm and fails when a recognised program is missing from the list.

The table, re-proved against the guards registered at HEAD (ten: `git-add-guard`, `commit-filter`, `loom-relay-guard`, `loom-control-complete`, `loom-control-subagents`, `subagent-verify-guard`, `worktree-isolation`, `poll-guard`, `prefer-modern-tools`, `graph-answer`). Each guard's `check` still returns `Err(Unparsed)` exactly as today; only the entry's reading of it changes, so the new set of blocks is a subset of the old set.

| Guard | Row | Proof that a command failing the test cannot reach a block of the parsed check |
| --- | --- | --- |
| `git-add-guard` | `Blocking { also_all: &[], also_any: &[] }` | Its only block, `stages_too_much` (`git/git_add.rs`), needs a command whose program is `git` and a later `add`; word values come from quote removal, escapes and line continuations, which `normalized` undoes; `$'..'` forces the block |
| `commit-filter` | `Blocking { also_all: &[], also_any: &["commit"] }` | Blocks need `unset`/`-u LOOM_MAIN_AGENT_PID` (contains `loom`), `git` commit or add, `loom stage commit|complete`, an `eval` whose text matches `EVAL_TARGET` (`git` or `loom stage complete`), or `indirection_intent`, which needs an assignment word `x=git` or `x=commit` (`git` or `commit` in the text) |
| `loom-relay-guard` | `Blocking { also_all: &[], also_any: &[] }` | The check returns `Allow` before parsing unless the text holds `loom`, `LOOM_R` or `RELAY_V1`; `normalized` is a superset of that test |
| `loom-control-complete` | `Blocking { also_all: &["stage", "complete"], also_any: &[] }` | `detect::completion` matches any binary followed by the word `stage` and a verb containing `complete`; `heredoc::completion` parses bodies through the same function or needs `loom`, `stage` and `complete` in the raw text |
| `loom-control-subagents` | `Blocking { also_all: &[], also_any: &[] }` | `detect::worker_command` returns `Err` only when the lowercased text holds `loom`, `subagents` and a worker verb, which includes `loom`; a renamed binary behind a parse failure is allowed today and stays allowed (see Left out) |
| `subagent-verify-guard` | `Blocking { also_all: &[], also_any: VERIFY_PROGRAMS }` | Decides its caller before it parses; a block needs a program `check_command` recognises, all in `VERIFY_PROGRAMS` |
| `worktree-isolation` | `Never` | Blocks on paths (`..`, main checkout, other worktrees, `git -C`), which no needle can list. The session sandbox confines Bash writes (architecture note "Worktree Isolation (4-Layer Defense)", sandbox layer), and a parse failure must not stop ordinary `cd` and `rm` work. A lexer refusal of valid Bash would otherwise block it with no way out |
| `poll-guard` | `Never` | Its blocks at HEAD are `repeat-watch`, `repeat-poll` (fifth identical status command) and the read-gate `first-read` (`read_discipline::deny_once`, once per file per session). All are main-agent nudges gated on `deny_enabled`, and each passes on repeat; none protects state. An unparsed command skips the nudge and its counter row |
| `prefer-modern-tools` | `Never` | Advisory only (`Verdict::Warn`); never blocks on a parsed command |
| `graph-answer` | `Never` | Advisory; `searched_identifier` already treats a parse failure as no search |

A command that spells its action only through expansions (`$g add -A`, globs) is outside both the needle test and the parsed check; the needle test never narrows what the parsed check could catch.

Lexer (workers `lexer-limits`, then `lexer-conditional`), `loom/src/parser/shell_lex/**`:

- `parse.rs` is at 400 lines. `splice_payloads`, `shell_payload` and `is_c_flag` move to a new `shell_lex/splice.rs` (declared `mod splice;` in `shell_lex.rs`). `MAX_SPLICE_BYTES` becomes 131072 and `MAX_SPLICE_LEVELS` 4; `ParseError::SpliceTooLong` stays and its message names 128 KiB (`sh -c script longer than 131072 bytes`), `SpliceTooDeep` is unchanged. `MAX_DEPTH` (64), `MAX_SCANNED_BYTES` (8 MiB), `MAX_COMMANDS` and the arithmetic probe budget stay and bound the work: four levels of 128 KiB scan 512 KiB. `ParseError::ExtglobCommand` is added with the message `an extended glob where a command name stands reads differently with extglob on and off; write "! (cmd)" with a space, or quote the pattern` (worker `lexer-limits`, so that `lexer-conditional` compiles against it).
- `scan.rs::Scan` gains `extglob_command: bool`; `Scan::error` returns `ExtglobCommand` when it is set and no earlier cause (`unterminated`, `too_deep`, `too_large`) applies, before `Ambiguous`. `syntax.rs::Scanner::paren_kind` sets it (and no longer sets `ambiguous`) for the `!(` / `@(` / `function @(` case that sets `ambiguous` today.
- `=~` operand tracking in a new `shell_lex/syntax/conditional.rs` (`pub(super) struct RegexOperand`, owned by `Syntax`): after the unquoted word `=~` directly inside `[[ ]]`, the next word is the operand; it spans balanced parentheses (whitespace inside them belongs to it) and `|`, and ends at whitespace or `]]` outside its own parentheses. `Syntax::hash` returns `Hash::Literal` for a word-start `#` inside the operand and `Hash::Comment` for every other `#` inside `[[ ]]` (including inside `[[ ( ... ) ]]` parentheses and glued to a closing `)`). The `Hash` enum keeps `Comment` and `Literal`; `scan.rs::hash` loses its `Ambiguous` arm. `ParseError::Ambiguous` stays for the cases that still use it (`$'..'` inside `"${..}"`, unclosed `[[` parentheses over a `case`, heredoc delimiters holding substitutions, `!(`-style text where `ExtglobCommand` does not apply).
- `shell_lex/bash_differential_tests.rs` (new): `pub(super) fn run_bash(script: &str) -> Vec<String>` runs `bash --noprofile --norc -c` through `sh -c 'ulimit -v 2000000 2>/dev/null; exec bash ...'` under `crate::process::run_bounded_output` with a 20 s deadline (skips with a printed note when `bash` is absent), and `pub(super) fn agrees(script, markers)` asserts that every `echo M<n>` bash printed is among the lexer's commands (the lexer may see more, never fewer). Cases: a 100,000-byte `sh -c`, four nested levels, and the `=~` constructs `[[ x =~ (a #) ]] && echo M1`, `[[ x =~ a|#b ]] && echo M2`, `[[ x =~ (a)#b ]] && echo M3`, `[[ x =~ (a) ]] #c` newline `echo M4`, `[[ ( -n x ) ]]` newline `echo M5`.

Left out, on purpose: the single `loom hook pre-bash` dispatcher and any registration change (settings keep `hook run <name>` rows); the verdict algebra and `outcome.rs`; the block-ledger `action` field; every isolation relaxation (cwd tracking, main-checkout and cross-worktree reads, `eval` rules); control-guard and commit-filter behaviour beyond the table (including a renamed binary behind a parse failure for `loom-control-subagents`, which HEAD allows); `eval` splicing and heredoc substitution parsing; the commit-msg hook. A needle is a substring of the normalised text, so words such as `legitimate` also hold `git`; this only matters for a command that already failed to parse.

README: the sentence in `README.md` (the "A name without an extension is a guard built into the binary" paragraph) that says the guards "block a command they cannot parse with exit 2" becomes: a blocking guard refuses a command it cannot parse only when the command can reach one of that guard's blocks; `worktree-isolation` and the advisory guards allow it.

INVARIANTS: a parse failure blocks, in `loom hook run <name>`, only for a `Blocking` guard and then if and only if the quote- and escape-stripped, lowercased text holds a needle of that guard's row or the raw text holds `$'`; every command a blocking guard's parsed check can block passes that test (the set of blocked unparsable commands only shrinks against HEAD); `Never` guards exit 0 on `Unparsed`; the lexer reports every command bash would run within its work bounds (extra commands allowed, never fewer), and a script past a bound is `Unparsed`, never truncated; `#` is literal exactly where bash reads it as regex text and a comment everywhere else inside `[[ ]]`; raising a splice limit never removes it (`SpliceTooLong` past 131072 bytes, `SpliceTooDeep` past 4 levels); an extglob where a command name may stand is never parsed, only refused.

**Workers**

Order: `lexer-limits` and `parse-interest` in parallel; `lexer-conditional` after `lexer-limits`; `pinned-tests` after `parse-interest`. Fix rounds for failing tests in codex-written code go to `loom-software-engineer`.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| lexer-limits | Move splice extraction, raise limits, `ExtglobCommand` variant, differential harness and limit cases | codex sol; every number and name is pinned and the move is mechanical (not astra: no new algorithm) | loom/src/parser/shell_lex.rs, loom/src/parser/shell_lex/parse.rs, loom/src/parser/shell_lex/splice.rs, loom/src/parser/shell_lex/tests.rs, loom/src/parser/shell_lex/bash_differential_tests.rs | Design: Lexer; INVARIANTS | doc/plans/briefs/loom-priority-fixes/bash-guard-parse-interest/lexer-limits.md |
| lexer-conditional | `=~` operand tracking, `Hash::Ambiguous` deletion, extglob error routing | codex astra, algorithmically hard (effort xhigh, twice a sol budget): a lexer mismatch hides commands and unit tests alone do not catch it | loom/src/parser/shell_lex/syntax/conditional.rs, loom/src/parser/shell_lex/syntax.rs, loom/src/parser/shell_lex/scan.rs, loom/src/parser/shell_lex/grammar_tests.rs, loom/src/parser/shell_lex/nesting_tests.rs | Design: Lexer; INVARIANTS | doc/plans/briefs/loom-priority-fixes/bash-guard-parse-interest/lexer-conditional.md |
| parse-interest | Interest table, normaliser, entry rule, `VERIFY_PROGRAMS`, registry test | codex sol; six files with every signature, row and proof pinned | loom/src/hooks/guard/registry/interest.rs, loom/src/hooks/guard/registry.rs, loom/src/hooks/guard/entry.rs, loom/src/hooks/guard/tests/registry.rs, loom/src/hooks/guard/verify/matchers/mod.rs, loom/src/hooks/guard/verify/matchers/tests.rs | Design: Interest table and entry rule | doc/plans/briefs/loom-priority-fixes/bash-guard-parse-interest/parse-interest.md |
| pinned-tests | Pinned test and shell-script edits, README sentence, convergence of the fixture-backed entry and poll-guard tests | loom-software-engineer (sonnet): fixture-backed tests that Codex cannot run, two shell scripts, and iteration on failures in the codex rows' output | loom/src/hooks/guard/tests/entry.rs, loom/src/hooks/guard/discipline/poll_guard/tests.rs, loom-hooks/tests/prefer-modern-tools-quoted-payload.sh, loom-hooks/tests/worktree-isolation-quoted-payload.sh | Planned edits of pinned tests | doc/plans/briefs/loom-priority-fixes/bash-guard-parse-interest/pinned-tests.md |

Bash differential probes run inside the Rust test through the bounded runner, so Codex can write them; the orchestrator runs them after each unit and routes a failing case to a `loom-software-engineer` fix worker at `effort: high`.

**Planned edits of pinned tests**

| Test file | What it pins | Edit |
| --- | --- | --- |
| `loom/src/hooks/guard/tests/entry.rs::an_unparsable_command_blocks_naming_the_reason` | `[test-guard/unparsed]` for `echo 'open` | An unregistered name has interest `Never`: the test builds its guard under the registered name `git-add-guard` with `git status 'open` and expects `[git-add-guard/unparsed] ...`; new tests: `echo 'open` allows (exit 0, empty stderr); a `Never` name (`poll-guard`) allows `git status 'open`; `$'` text blocks |
| `loom/src/hooks/guard/discipline/poll_guard/tests.rs::an_unparsable_command_is_refused_as_unparsed` | exit 2 and `[poll-guard/unparsed]` for `pwd '` | Renamed `an_unparsable_command_is_allowed`: exit 0, empty stderr |
| `loom-hooks/tests/prefer-modern-tools-quoted-payload.sh` (block "Unterminated quote", lines 88 to 100) | exit 2 and `[prefer-modern-tools/unparsed]` | Expects exit 0 and empty stderr |
| `loom-hooks/tests/worktree-isolation-quoted-payload.sh` (lines 130 to 132) | `cat "../../foo` blocked as unparsed | Expects allow (`worktree-isolation` is `Never`); the comment says so; the parsed `cat "../../foo"` block case above it stays |
| `loom/tests/hook_run_contracts.rs::unterminated_quote_blocks_as_unparsed` | `[git-add-guard/unparsed]` for `git add -A 'unterminated` | Unchanged: the text names `git` |
| `loom-hooks/tests/git-add-guard-quoting.sh` A5 (lines 99 to 123) | `git add .work "oops` blocks as unparsed | Unchanged: names `git` |
| `loom-hooks/tests/loom-control-complete.sh:101`, `loom-control-tokenized-prefilter.sh:106` | `loom stage complete build-api "` blocks as unparsed | Unchanged: names `stage` and `complete` |
| `loom-hooks/tests/commit-filter-quoted-payload.sh` (m) | `git commit -m "wip` blocks | Unchanged: names `git` |
| `loom/src/hooks/guard/relay/relay_guard/tests.rs:283` | `loom stage commit "` through the entry blocks as unparsed | Unchanged: names `loom` |
| `Err(Unparsed)` assertions at check level (`subagent_verify/tests.rs:278`, `commit_filter/tests.rs:56`, `tools/modern_tools/tests.rs:130`, `tests/git_add.rs:89`, `control_subagents/tests.rs:202`, `control_complete/tests.rs:502`) | the guard's `check` returns `Err(Unparsed)` | Unchanged: no guard `check` changes |
| `loom/src/parser/shell_lex/tests.rs:276` (`env -S` three levels), `:360` (three `bash -c` levels), `:362` (16385-byte payload) | `SpliceTooDeep` at 3 levels, `SpliceTooLong` at 16 KiB | Three levels parse and expose `git commit`; a fifth level is `SpliceTooDeep`; a 131073-byte payload is `SpliceTooLong`; a 100,000-byte payload parses. `:368` (200 nested `$(`) is unchanged |
| `loom/src/parser/shell_lex/grammar_tests.rs` `text_bash_reads_inside_words_opens_no_heredoc_or_comment` (second loop) | `Ambiguous` for `[[ x =~ (a #) ]]` forms | The first two inputs parse and still show `git add -A`; the heredoc input `cat <<E; [[ x =~ (a` stays `Ambiguous`. The `sees_git_add` comment ("which every guard treats as a block") is corrected |
| `grammar_tests.rs` `context_bash_reads_two_ways_fails_closed` (lines 150 to 161) | `Ambiguous` for `!(`, `@()`, `function @()` | The first three expect `ExtglobCommand`; the `case` and `[[` paren cases stay `Ambiguous` |
| `grammar_tests.rs:197`, `:220` | `Ambiguous` for `${x:-$'a'}` in double quotes and a heredoc delimiter holding a substitution | Unchanged |
| `nesting_tests.rs` (`[[` cases, lines 120 to 210) | `[[ ]]` operators and `(` scanned as operators | Unchanged; re-run |
| `README.md` (the guard-registration paragraph) | "block a command they cannot parse" | Rewritten as stated in Design |

Not pinned, searched: `Ambiguous`, `SpliceTooLong`, `SpliceTooDeep`, `16384` and the `ParseError` display strings occur only in `shell_lex/**` tests and `hooks/guard/context.rs` (which prints the error through `Display`) across `loom/src`, `loom/tests`, `loom-hooks`, `skills`, `agents`, `codex`, `commands`, `plan-plugin`, `web`, the templates and `.github`. Knowledge files that become stale (named in the report, not edited here): `architecture/hook-system.md` ("Built-in Guards", the `Command the lexer refuses` row and the sentence that three advisory guards also block on an unparsable command; "Shell Lexer Design Choices": splice levels, 16 KiB, the ambiguous `#`), `concerns/code-quality-and-hook-debt.md` ("Built-In Guard Gaps").

**Contracts**

Walk of the 8-point checklist:

1. Untrusted input: the command text is attacker-shaped. The needle normaliser (backslash, quotes, `$'`, case) and the lexer cases are driven through the built binary in `unparsed-needle-rule` and `lexer-limits-and-conditionals`.
2. Filesystem paths: `worktree-isolation` still blocks a parsed main-checkout path from a worktree (`fail-open-guards` keeps that sibling).
3. Process I/O volume: a 100,000-byte `sh -c`, four nested levels, and the first sizes past each limit (140,000 bytes, five levels) are in `lexer-limits-and-conditionals`; the work stays bounded by `MAX_SCANNED_BYTES`.
4. Configuration propagation: none; the table is compiled in.
5. Lifecycle: no change to the watchdog or ledger.
6. Reachability: every contract drives `loom hook run <name>` through `env!("CARGO_BIN_EXE_loom")`, the registered entry point; wiring entries pin `blocks_on_unparsed` in `entry.rs` and `ExtglobCommand` in `scan.rs`.
7. External data: the Claude Code hook payload shape is untouched.
8. Rule scope: each narrowing has its still-blocking sibling in the same contract: `git-add-guard` blocks the needle case beside the allowed no-needle case; `worktree-isolation` fails open on `cat <main>/src/main.rs "oops` beside the parsed block of `cat <main>/src/main.rs`; `loom-control-complete` blocks a renamed binary naming `stage complete` beside `stage list`; `commit-filter` blocks `commit` indirection beside a plain `echo`; `$'` forces a block.

Why each contract exists:

- `unparsed-needle-rule` rejects an entry that maps every `Unparsed` to a block (the HEAD behaviour), one that maps every `Unparsed` to an allow, and a needle test that reads raw text without undoing quotes and escapes.
- `fail-open-guards` rejects giving `worktree-isolation` or an advisory guard a needle row, and rejects a rule that also lets a parsed block through.
- `lexer-limits-and-conditionals` rejects reading every `#` in `[[ ]]` as literal (a commented `git add -A` blocks) or as a comment (the regex operand hides `git add -A`), keeping the old limits, removing the limits instead of raising them, and parsing extglob command names.

**Estimate**

Slowest chain: `lexer-limits` 15 min, then `lexer-conditional` 40 min, then review 15 min; `parse-interest` 20 min then `pinned-tests` 25 min run beside it. About 70 minutes, main-agent context about 200,000 tokens, each worker under 150,000.

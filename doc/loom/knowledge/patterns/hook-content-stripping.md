# Hook Command Matching

> Text
> argv, match command words and argument values — and fall back to the old regexes when the
> command will not parse.

## Match Tokens, Not Text

A hook that validates a Bash command must answer "what does this command INVOKE?", and a regex
over the command string cannot: it cannot tell an argument's _value_ from its _mention_. Text
quoted inside a command — a task brief, a `loom memory note` body, a doc string — is scanned as if
it were shell. That produced months of false blocks (see
`mistakes/shell-command-matchers.md`).

The matching pipeline, in order:

1. **Strip embedded content.** `strip_embedded_content()` removes heredoc bodies (awk state
   machine, `<<MARKER` to `MARKER`) and `-m` / `--message` quoted text. This still runs FIRST and
   is still necessary: a heredoc body is not quoted, so its words would otherwise tokenize as real
   command words. Known limit: it cannot strip a multi-line `-m` body.
2. **Tokenize.** `loom_tokenize_command` walks the stripped string with quote/escape state and
   fills `LOOM_TOKENS` with argv-shaped words plus a `%%SEP%%` sentinel at every command boundary.
   It returns non-zero only when the string ends inside an unterminated quote.
3. **Match tokens.** Ask whether a segment INVOKES a command (`loom_tokens_invoke`) and whether
   that segment carries a given argument (`loom_tokens_cmd_has_arg`, `..._has_arg_pair`,
   `..._cmd_argv`), or whether any word-shaped token matches (`loom_tokens_word_matches`).
   Quoting changes an argument's VALUE, not what matches: `git "commit"` is still caught, while
   the same words inside one quoted argument are one token belonging to `echo`.
4. **Fall back.** When tokenizing fails, run the hook's ORIGINAL regexes verbatim, so protection
   is never weaker than before the conversion. The command is not valid bash anyway.

**Path checks key on whitespace, not quoting.** A real path argument is a whitespace-free word; a
prose payload is not. `loom_token_is_word` is that discriminator — so a quoted real path
(`cat "../../x"`) is still blocked while a brief mentioning `../../src/y` is not.

**Which hooks do this:** `git-add-guard`, `commit-filter`, `worktree-isolation`,
`prefer-modern-tools`, and the finalize bridge. `subagent-verify-guard` is the ONLY hook
still matching raw strings and still carries the bug class — see `concerns.md`.

**New command-matching logic must scan tokens.** Do not add a regex over the raw or stripped
string; the stripped-string regexes survive only as the unterminated-quote fallback.

**Converting a hook is not mechanical.** The 2026-08-26 conversion of three hooks removed the
false positives and opened seven bypasses the old regexes had blocked, none of which a fully green
suite revealed. Read `mistakes/shell-command-matchers.md` § "Converting a Raw-String Matcher to
Token Scanning Silently Narrows It" first.

**Security posture:** every failure mode here — a strip that misses, a parse that aborts, a
recursion budget exhausted — resolves toward the stricter check, never toward permitting. That is
the correct direction for a development guard.

Each hook sources `_common.sh` via `source "$(dirname "$0")/_common.sh"`. The installed shell hooks own this policy.

Full hook inventory (24 top-level scripts in `loom-hooks/`; 64 including `loom-hooks/tests/`):

- PreToolUse: worktree-isolation, commit-filter, subagent-verify-guard,
  git-add-guard, prefer-modern-tools, worktree-file-guard.sh,
  plans-path-guard.sh, ask-user-pre.sh
- PostToolUse: post-tool-use.sh, ask-user-post.sh
- Stop: commit-guard.sh, learning-validator.sh
- SessionStart: session-start.sh
- SessionEnd: session-end.sh
- PreCompact: pre-compact.sh
- UserPromptSubmit: skill-trigger.sh
- Library: \_common.sh (sourced, not registered)
- Git-side: git-pre-commit-hook.sh (appended to `.git/hooks/pre-commit` by `loom init`) and
  git-reference-transaction-hook.sh (installed as `.git/hooks/reference-transaction`, see
  [Target Guard](../architecture/target-guard.md)); both are embedded with `include_str!` in
  `git/hooks*.rs`, never in `LOOM_HOOKS`, and neither strips command text: git runs them, not the harness

The `PreToolUse` array in `fs/permissions/hooks/config.rs` has **35 entries** — most hooks are
registered against more than one matcher (worktree-file-guard on Edit/MultiEdit/Write/
NotebookEdit/Read/Glob/Grep, plans-path-guard on Edit/MultiEdit/Write, codex-forward-guard on
Bash/Edit/Write/Read/Task/Agent, stage-terminal-guard on Write/Edit/Task/Agent). Its exact length
and the per-index order of its first sixteen entries are asserted by
`fs/permissions/tests/hooks_tests.rs::test_hooks_config_structure`, so adding a hook means updating
that test too.

**Commit-filter's dual read is still load-bearing.** It matches TOKENS to decide whether a real
`git commit` is being invoked, but scans the ORIGINAL command for attribution trailers — those
exist precisely inside the message body, so stripping or tokenizing would blind the check. Detect
the invocation on tokens; inspect message content on the raw string.

## Two Ways The Stage-Finalize Prefilter Blocks A Command You Never Typed

The completion pin (the `loom-control-complete` guard, `hooks/guard/finish/control_complete/`) guards the
most destructive operation in loom, so it fails closed: a command it reads as a completion must be
byte-identical to the pinned invocation or it is rejected. It acts inside a stage worktree or a confined
knowledge session. Both false-positive paths below are most exposed in a knowledge-distillation stage,
whose job is feeding long prose through the loom CLI.

### Path 1: the parser matches your example

`detect/mod.rs::completion` looks for three words at a command position, after assignments and `env`: a
binary, `stage`, and a word containing the completion verb. Prose that spells that shape out where the
parser reads a command matches, and a quoted example there cannot be told from a real invocation.

**So never write the pinned triple literally inside a Bash command.** Render it as
`loom stage <VERB> x` and name the verb in prose.

### Path 2: a heredoc body is not inert

`heredoc.rs::completion` ignores heredoc bodies only when every body has a quoted delimiter (and, inside a
substitution, holds no line reading the delimiter followed by `)`) and every command in the call is an
inert reader (`cat tee wc head tail cd mkdir touch echo printf true :`, `loom knowledge`, `loom memory`,
`git commit`). Otherwise each body is parsed as a script and a completion shape in it counts. A call that
holds `loom`, `stage` and `complete` anywhere and feeds a shell, `eval`, `source`, `xargs` or an
interpreter (python, perl, ruby, node, bun and peers) also counts, so a quoted completion command hidden
in a python heredoc is caught. A command the lexer cannot parse is refused as `unparsed`.

### Detection and what to do

**Detection:** a block naming a completion command you never typed, on a command that is plainly not a
completion attempt.

**What to do:** use a quoted delimiter and an inert reader, and use a placeholder for the verb. Write a
long edit script or body with the Write tool and run it by path (`- < file` for `loom knowledge`): the
file's text is never part of the Bash command.

**What NOT to do.** Do not transform or re-encode the command text so the guard sees something different
from what runs: that is hook evasion and defeats a control that prevents lost work. Do not write a
knowledge file with a file tool from outside the worktree: `worktree-file-guard.sh` blocks it, except for
the session's own harness scratchpad (`allow_scratchpad`) and the loom relay scratch directory
`$LOOM_SCRATCH_DIR` (`allow_loom_scratch`), where judges draft verdicts.

**Do not "fix" the interpreter fallback by loosening it.** A non-match allows, so the fallback is
fail-safe by construction, and narrowing it opens a bypass: quoting the verb inside an otherwise valid
invocation still completes the stage while evading a naive quote-stripped matcher.

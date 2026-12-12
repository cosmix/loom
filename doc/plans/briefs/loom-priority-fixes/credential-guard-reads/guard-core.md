# Brief: guard-core

Stage `credential-guard-reads` of `doc/plans/PLAN-loom-priority-fixes.md`. Unit tier: codex astra (gpt-6.3-astra),
algorithmically hard, `--effort xhigh`, four file-sized changes. You close three read bypasses in the existing shell
hook `loom-hooks/credential-guard.sh` and add the new cases to three of its test scripts. A later Claude worker
(`converge`) runs the scripts and fixes what fails; you write the first implementation. The stage design, if you can
read it, is `doc/plans/briefs/loom-priority-fixes/credential-guard-reads/stage.md`; this brief restates all you need.

## Rules you must follow (quoted; you open no CLAUDE.md and no skill)

- Edit only the four files under "Files you own". No git command, nothing under `.loom/`, no `loom` command.
- Finish inside 1500 seconds. One concern: this hook and its three scripts.
- You may run `bash -n` on each file you edit and `bash scripts/check-hook-syntax.sh`. Do NOT run the test scripts
  or any `cargo test`: they build fixtures, and the `converge` worker runs them.
- Bash 3.2 and BSD tools (macOS): no associative arrays, no `mapfile`/`readarray`, no `${var,,}`, no `[[ -v ]]`, no
  GNU-only `sed`/`stat`/`grep -P` flags. `[[ $string == $glob_var ]]` with an unquoted right side is the glob
  matcher; brace groups are NOT expanded inside `[[ ]]`, so expand them yourself.
- `set -euo pipefail` is on in the hook. A failing `jq` or `[[ ]]` outside an `if` kills the hook with exit 1, which
  Claude Code treats as a non-blocking error (a silent allow). Every new command that can fail sits inside an `if`,
  an `||` branch that keeps the intended decision, or `$(... || true)`.
- No placeholders, stubs or TODO markers. No mention of any AI tool in code or comments. Comments state
  non-obvious constraints only. Keep each shell function under 50 lines.
- Do not edit `README.md`, any registration table, `loom-hooks/tests/run-all.sh` or any other hook, and add no
  new test script.

## Files you own (write)

- `loom-hooks/credential-guard.sh`
- `loom-hooks/tests/credential-guard-deny-read.sh`
- `loom-hooks/tests/credential-guard-terminal-history.sh`
- `loom-hooks/tests/credential-guard-session-policy.sh`

## Read-only

- Frozen contracts `loom/tests/credential_guard_read_contracts.rs` (exact exit codes and stderr phrases; it may not
  exist yet; never create or edit it).
- `loom-hooks/tests/credential-guard-tokens.sh`, `credential-guard-dotdot.sh` (owned by `converge`),
  `loom-hooks/_common.sh`, `loom-hooks/_bounded.sh`, `loom/tests/hook_payload_guard_contracts.rs` (runs this hook
  with an unreadable payload and expects exit 2), `loom/src/plan_session/guard/search.rs` (the Rust twin of the
  state-root rule, for intent only).

## Interfaces pinned

- Hook input: Claude Code PreToolUse JSON on stdin (`tool_name`, `tool_input.{file_path,notebook_path,path,pattern,glob}`,
  top-level `cwd`). Exit 0 allows, exit 2 blocks. The block banner first lines stay exactly
  `LOOM: BLOCKED - Credential path is closed to file tools` and `LOOM: BLOCKED - This search would walk into the state root`.
- New or changed shell names (fixed): `PAYLOAD_CWD`, `SEARCH_BASE`, `expand_deny_entry` (prints one path per line),
  `glob_names_secret <pattern>` (returns 0 when the pattern can reach a state-root secret), `filtered_search` (calls
  it for `Glob`).

## INVARIANTS (the review checks these)

A single-slash deny entry matches under its absolute AND its project-relative reading, every other spelling under
exactly one reading; an omitted or relative search root is resolved from the payload `cwd`, never from
`CLAUDE_PROJECT_DIR`, and falls back to the hook's own directory only when the payload carries no absolute `cwd`; a
`Glob` filter that can name a state-root secret blocks from any root above the state root exactly as an absolute or
`..` pattern does, while `**/*`, `*` and `**/*.rs` still run; the new blocks apply in loom sessions only, so the
operator's own session is refused nothing new; a missing or invalid capsule in a loom session still blocks.

## Steps

1. Search base. After the tool-name `case`, add `PAYLOAD_CWD=$(printf '%s' "$INPUT_JSON" | jq -r '.cwd // empty'
   2>/dev/null || true)` and `case "$PAYLOAD_CWD" in /*) SEARCH_BASE="$PAYLOAD_CWD" ;; *) SEARCH_BASE="$PWD" ;; esac`.
   In "Target extraction": the `Glob | Grep` arm with no path sets `RAW_TARGET="$SEARCH_BASE"` (it said
   `"$PROJECT_DIR"`; fix its comment), and the relative arm sets `LEXICAL_TARGET="$SEARCH_BASE/$RAW_TARGET"` (it said
   `$PWD/$RAW_TARGET`). `PROJECT_DIR` keeps one job: rooting project-relative deny entries. Update the header comment
   where it says a search with no root is the project root: the root is the payload `cwd`, because the persistent cwd
   of a checkout-rooted session moves with a Bash `cd`.
2. Deny entry readings. Rewrite `expand_deny_entry`: `//p` prints `/p`; `/p` prints `/p` and then `$PROJECT_DIR/p`,
   two lines; `~` and `~/p` print the `$HOME` form (return 1 without HOME); bare `p` and `./p` print `$PROJECT_DIR/p`.
   In `deny_read_blocks` loop `while IFS= read -r expanded` over the function's output through a here-string (never a
   pipeline: the loop sets `DENY_ENTRY`), keep the `../` skip and the non-empty guard, run
   `split_pattern`/`canonical_target`/`pattern_matches` per line, and set `DENY_ENTRY="$entry"` on the first match.
   Replace the comment that says a single leading slash is project-relative with the both-readings rule and its
   reason: the capsule writes absolute single-slash entries (plan `deny_read`, hidden host sockets) and older Claude
   Code read `/p` as project-relative, so deny matches both (more denies never widen access). Add no `allowRead`
   handling: the hook never read it.
3. Relative secret globs. Add `glob_names_secret` before `filtered_search`: (a) `case "/$1/" in */.loom/* |
   */terminal-history/*) return 0 ;; esac`; (b) `last=${1##*/}`; when it holds one `{...}` group, split it into
   prefix, inner text and suffix, split the inner text on `,` (`IFS=, read -r -a parts <<< "$inner"`), and build at
   most 32 alternatives `prefix+part+suffix` (more than 32: return 0); with no group the one alternative is `last`;
   return 0 when, for some alternative, at least one of `admin.token`, `user.token`, `completion-attestation.key`,
   `x.terminal` matches it (`if [[ $sample == $alt ]]`) and `a.rs` does not. A pattern holding `[` or a backslash
   must not make a `[[ ]]` test error out: every match runs inside an `if` condition. In `filtered_search`, the
   `Glob` arm reads the pattern as before and succeeds when it is absolute, holds `..`, or `glob_names_secret
   "$filter"`. A `Grep` `glob` of any text already counts; keep it. Add a comment with the limit (a wildcard in a
   directory component that hides `terminal-history`, such as `**/terminal-h*/*`, is not parsed; the root rules
   still cover it) and the revisit condition (a glob matcher that models dotfile and `**` semantics).
4. `..` from inside the state root. In `walks_into_state_root` add an arm before `else return 1`: tool is `Glob`, the
   pattern holds `..`, and `TARGET` lies inside the state root (`*/.loom/work/*`, or `"$WORK_ROOT"/*`); reason text
   `a ".." pattern from a root inside the state root can climb out of it to the token files`.
5. Comment. In the comment above `in_loom_session`, "Same test as teammate-idle.sh, pre-compact.sh and
   learning-validator.sh;" becomes "Same test as teammate-idle.sh and pre-compact.sh;" (another stage deletes
   `learning-validator.sh`; the new sentence is true before and after it). Change nothing else in that comment.
6. Tests: extend the three scripts you own; keep every existing case and helper working, each script runnable as
   `bash <script>` with no binary, and every temp directory, the existing `TMPROOT`/`ROOT` line included, created with
   `mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"` (a bare `mktemp -d` ignores `TMPDIR` on macOS, and the
   confined criteria runner denies the `/var/folders` path it falls back to).
   - `credential-guard-deny-read.sh`: entry `/<abs path of a fixture dir outside the project>/secret` plus
     `/<abs>/deep` written with two leading slashes; cases: the absolute path blocks; `$PROJECT` joined with the
     absolute path blocks (the project reading); the `//` entry blocks the absolute path only; a sibling allows.
   - `credential-guard-session-policy.sh`: one single-slash absolute entry in the capsule `denyRead`, looped over
     every tool (Read, Write, Edit, MultiEdit, NotebookEdit, Grep, Glob) as the existing `secrets/key` cases are.
   - `credential-guard-terminal-history.sh`: give the payload helpers an optional `cwd` argument (existing calls keep
     working); cases: path-less Grep and Glob with `cwd` = `$MAIN/.loom/work` block (hook process directory `$MAIN`);
     with `cwd` = `$MAIN` and `$MAIN/.loom/work/memory` they run; Glob patterns `**/*.terminal`, `*.token`,
     `*attestation.key`, `*.{rs,terminal}` with path `$MAIN` block in a loom session and run in the operator's
     session; `**/*.rs`, `**/*` and `*` run; `../*.token` rooted at `$MAIN/.loom/work/memory` blocks and `*.md` there
     runs; a 33-alternative brace group blocks; a Grep `glob` of `*.token` still blocks.

## Patterns

- `split_pattern` and `pattern_matches` in the hook stay as they are; copy their calling convention.
- Do not copy the Bash-4-only idioms of other hooks.

## Traps

- macOS temp dirs are `/var/...` symlinks to `/private/var/...`: `canonical_target` already resolves entries and
  targets; keep every comparison on canonical forms.
- A `read` loop in a pipeline runs in a subshell and loses `DENY_ENTRY`: use a here-string.
- `hook_payload_guard_contracts.rs` expects exit 2 for an unreadable payload: the new `jq` read of `.cwd` must not
  turn that case into exit 0 or exit 1.

## Check commands

```bash
bash -n loom-hooks/credential-guard.sh
bash -n loom-hooks/tests/credential-guard-deny-read.sh
bash -n loom-hooks/tests/credential-guard-terminal-history.sh
bash -n loom-hooks/tests/credential-guard-session-policy.sh
bash scripts/check-hook-syntax.sh
```

## Report

Files changed; the result of each check command; every place where the steps did not fit the code as you found it;
anything unresolved. No git command, no commit.

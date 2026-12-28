# Sensitive Files

> Secret files: guard, mask, override

## What Is Closed and Where

Sensitive project files (`.env` and its variants, private keys, keystores, `.netrc`, and `credentials` and `secrets` data files) are closed to agents. `fs/sensitive.rs` is the one owner of the name rule and of the allow list; templates such as `.env.example` stay readable and `.npmrc` is deliberately unlisted. `commands/ask/payload.rs` keeps a broader list of its own, because refusing to send a file to another model is cheap.

| Where an agent runs | What closes the file |
| --- | --- |
| Claude Code (any session), Codex, agy | the built-in PreToolUse guard `sensitive-files` (`hooks/guard/files/sensitive/`) |
| Native Codex and agy workers, one-shot agy runs | `native_worker/boundary/sensitive_mask.rs`: these load no hooks, so `/dev/null` is bound over each file on Linux and Seatbelt denies the literal paths on macOS |
| Planning sessions, file tools | `plan_session/guard/`, calling the same function as the hook guard |
| Planning sessions, Bash | `denyRead` entries added by `plan_session/sandbox/layer.rs`; the frozen contract `fallback_contract_tests.rs` keeps Bash out of the guard's matcher. Absent with `plan.sandbox = false` |

The guard is a guardrail against an agent opening such a file. It does not contain a hostile process: a name held in a shell variable, names piped to `xargs` and a program that opens the file itself all pass.

## The Override

`guard.sensitive_files_allow` (user config only, comma-separated globs, no braces) opens files whose names only look sensitive. A project file cannot set it, because an agent can write project files, and the guard refuses a `loom config` command that names the key. A glob that would match everything is rejected.

## Rules of the Guard

- **It runs on every tool call in every repository.** An ordinary command does no directory listing, no git call and no config load; those happen only after a word could name a sensitive file, or for a glob or recursive search that opens its operands.
- **Existence decides a plain operand.** A name alone decides only when the path cannot be resolved (unknown cwd, variable, interpolation).
- **Handing a file to a program is allowed** (`--env-file`, `ssh -i`, `curl --key`, `dotenv -e`): the program uses it and the agent does not see it. Printing, copying or uploading it is refused.
- **Search text is not a path.** The pattern of `rg`, `sed` or `jq` and the value of `git log -S` are skipped.
- **Ignore files count.** `rg --hidden` and the Grep tool honour them, so a git-ignored `.env` does not refuse the search; `grep -r` and `rg -uu` read it, so they are refused over one. The first two are judged by hidden files alone, because a plain `rg` reads a committed test certificate as well.
- **Writing.** Creating a new `.env` is allowed; overwriting an existing one is refused.

## The Walk

`fs/sensitive/walk.rs` finds the files for the boundary mask, the planning sandbox and recursive searches: breadth first, bounded, never following a link, ignoring `.gitignore`, skipping `node_modules`, `target` and similar, and covering each `.worktrees/<stage>` after the main tree. A link out of the project to a system file or CA bundle is skipped, because denying that bundle breaks TLS in the session. Files created after a launch are not covered.

# Sensitive Files

> Secret files: guard, mask, override

## What Is Closed and Where

Sensitive project files (`.env` and its variants, private keys, keystores, `.netrc`, and `credentials` and `secrets` data files, state files that carry secrets) are closed to agents. A file is closed when it has a built-in name or an entry of the user's extra list covers it, and no entry of the allow list does. `fs/sensitive.rs` owns that rule for every layer; `fs/sensitive/names.rs` holds the built-in names and `fs/sensitive/entry.rs` reads the entries of both lists; templates such as `.env.example` stay readable and `.npmrc` is deliberately unlisted. `commands/ask/payload.rs` keeps a broader list of its own, because refusing to send a file to another model is cheap.

| Where an agent runs | What closes the file |
| --- | --- |
| Claude Code (any session), Codex, agy | the built-in PreToolUse guard `sensitive-files` (`hooks/guard/files/sensitive/`) |
| Native Codex and agy workers, one-shot agy runs | `native_worker/boundary/sensitive_mask.rs`: these load no hooks, so `/dev/null` is bound over each file on Linux and Seatbelt denies the literal paths on macOS |
| Planning sessions, file tools | `plan_session/guard/`, calling the same function as the hook guard |
| Planning sessions, Bash | `denyRead` entries added by `plan_session/sandbox/layer.rs`; the frozen contract `fallback_contract_tests.rs` keeps Bash out of the guard's matcher. Absent with `plan.sandbox = false` |

The guard is a guardrail against an agent opening such a file. It does not contain a hostile process: a name held in a shell variable, names piped to `xargs`, `find -exec` with a general selection, `git grep` or `git diff` without a path, values `helm template` prints and a program that opens the file itself all pass.

## The Two Lists

`guard.sensitive_files_extra` closes more files and `guard.sensitive_files_allow` opens files again; both are comma-separated text of kind `ValueKind::List`. An entry is a file-name glob, a path glob (matched against the end of the path), a directory (`dir/` or `dir/**`) or any of these below `~/`; braces and entries matching every file are rejected. Both live in the user config only, because an agent can write project files.

## Protection of the Guard Itself

`hooks/guard/files/control/` runs inside the same hook and refuses a call that writes, moves, deletes or changes the mode of `~/.loom/config.toml`, the installed hook scripts, their registrations for the three clients, and the loom binary; reading them is allowed. Shared settings files are judged by the resulting text: permission edits pass, while a change to a hook entry that runs loom, `disableAllHooks` or a variable that relocates loom's config is refused. A `loom config` command naming a `guard.` key is refused, and so is an HTTP client command naming either list, because a loopback dashboard hands its CSRF token to any local client. Loom stage sessions are also bound by the write denies of `sandbox/control_surfaces.rs`.

## Rules of the Guard

- **It runs on every tool call in every repository.** An ordinary command does no directory listing and no git call; those happen only after a word could name a sensitive file, or for a glob or recursive search that opens its operands. Judging a path loads the user config once.
- **Existence decides a plain operand.** A name alone decides only when the path cannot be resolved (unknown cwd, variable, interpolation).
- **Handing a file to a program is allowed** (`--env-file`, `ssh -i`, `curl --key`, `dotenv -e`): the program uses it and the agent does not see it. Printing, copying or uploading it is refused.
- **Search text is not a path.** The pattern of `rg`, `sed` or `jq` and the value of `git log -S` are skipped.
- **Ignore files count.** `rg --hidden` and the Grep tool honour them, so a git-ignored `.env` does not refuse the search; `grep -r` and `rg -uu` read it, so they are refused over one. For built-in names the first two are judged by hidden files alone, because a plain `rg` reads a committed test certificate as well; a file the user listed refuses any search that would print it.
- **Writing.** Creating a new `.env` is allowed; overwriting an existing one is refused.

## The Walk

`fs/sensitive/walk.rs` finds the files for the boundary mask, the planning sandbox and recursive searches: breadth first, bounded, never following a link, ignoring `.gitignore`, skipping `node_modules`, `target` and similar, and covering each `.worktrees/<stage>` after the main tree. A link out of the project to a system file or CA bundle is skipped, because denying that bundle breaks TLS in the session. Files created after a launch are not covered.

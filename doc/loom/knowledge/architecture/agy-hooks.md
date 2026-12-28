# Agy Hooks

> agy hook keys and contract

## What agy Gets

`loom install-assets` writes three keys into `~/.gemini/config/hooks.json` (`fs/permissions/agy_hooks.rs`) and the scripts and keyword index into `~/.gemini/config/hooks/loom/`. `loom init` and `loom repair` do the same when agy is present. Each key keeps the user's own `"enabled": false`, and no other key is touched.

| Key | Event | Runs |
| --- | --- | --- |
| `loom-sensitive-files` | `PreToolUse`, matcher `*` | `loom hook run sensitive-files --agy` |
| `loom-shell-guards` | `PreToolUse`, matcher `run_command` | `commit-filter`, `git-add-guard`, `worktree-isolation`, `poll-guard` with `--agy` |
| `loom-context` | `SessionStart`, `PreInvocation` | `loom hook agy session-start` and `pre-invocation`, which run `knowledge-orient.sh`, `user-prompt-context.sh` and `skill-trigger.sh --agy` |

`prefer-modern-tools` and `no-preexisting-failures` are not registered: they only advise, and agy's `PreToolUse` answer cannot carry a note without blocking.

Native agy workers load none of this; the boundary mask covers sensitive files there ([sensitive files](sensitive-files.md)).

## agy's Hook Contract as Measured (1.6.4)

- **Only stdout refuses.** `{"decision":"deny","reason":"..."}` blocks and the model reads the reason. Exit codes, stderr and a hook that times out let the call run, so every refusal in `--agy` mode, an overrun included, is a stdout deny, and the guard's deadline is below the registered timeout.
- **Silence is the only safe pass.** Empty output keeps agy's own permission checks. `"allow"` is documented to approve the call without asking, so loom never prints it.
- **Tool names differ from agy's documentation.** A file view arrives as `read_file` with `args.Path`; the docs name `view_file` and `AbsolutePath`. The guard therefore judges by argument, not by tool name.
- **`PreInvocation` fires before every model call.** `invocationNum` is 0 only for the first of a turn, and loom acts on that one.
- **Hooks run in the directory of `hooks.json`.** Use the payload's `cwd`.
- **An unknown output key invalidates the whole answer.** Injected text goes in `injectSteps[].systemMessage.systemMessage`.

# sign-in-sessions: carry the key into tmux sessions without leaving a copy

Read `common.md` beside this file first. `sign-in-core` has finished: the interface is in `sign-in-core.md`.

**Owns:** `loom/src/orchestrator/terminal/tmux/mod.rs`, `loom/src/orchestrator/terminal/launch/wrapper.rs`, `loom/src/orchestrator/terminal/launch/wrapper/script_text.rs`, `loom/src/orchestrator/terminal/launch/wrapper/tests.rs`, `loom/src/orchestrator/terminal/launch/wrapper/tests_exec_env.rs`, `loom/src/plan_session/launch/script.rs`, `loom/src/plan_session/launch_tests.rs`, `loom/src/plan_session/commands/side.rs`, `loom/tests/plan_session_bridge_runtime_contracts/launch.rs`.

Everywhere below, the variables are `claude::auth::session_sign_in().session_pairs()`, never `current()`: a working login wins over the key.

**Why this is above the floor.** The key crosses a tmux server and a shell before it reaches `claude`. It must never be in a program argument, in a file, in the tmux server's stored environment or in a sibling process, and every one of those mistakes still starts a working session.

1. **tmux.** In `spawn_in_tmux`, set them on the `new-session` client after `apply_stage_environment`, which clears what came before. Each session has its own server, so the pane inherits them. Once the session is confirmed, run `set-environment -g -u NAME` on that server for each name that was set, best effort. Measured with tmux 3.6: the pane keeps its copy and the server forgets it. Control commands get nothing.
2. **Wrapper script.** `env -i NAME=value` puts a value in the argument list, so these names do not go into `_loom_env`. Right after `cd_section`, before anything else starts, a constant shell fragment moves each set name into an unexported array and unsets it. When `LOOM_CLAUDE_API_KEY` is unset and `ANTHROPIC_API_KEY` is set, it takes that value under the first name: an operator who reruns a kept wrapper by hand, as the crash message suggests, has only the second. The last line becomes `exec env -i ... "$BASH" --norc --noprofile -c '<relay>' loom-sign-in <claude command>` with descriptor 9 reading `printf '%s\0'` of the array through process substitution; the relay is `while IFS= read -r -d "" p <&9; do [ -n "$p" ] && export "$p"; done; unset p; exec 9<&-; exec "$@"`. The emptiness test matters: `printf` over an empty array still writes one NUL, and every session without a key would print an `export` error. Put the redirection of stderr to `tee` before the one of descriptor 9, or `tee` inherits the key pipe. `printf` is a builtin, so nothing reaches an argument list or a file. Never use a here-string or heredoc: old bash writes them to disk. The PID recorded for the session must still be that of `claude`, so every step is an `exec`. The `tee` on stderr must not see the values.
3. **Planner session.** `plan_session/launch/script.rs` uses the same fragments, and its script runs under `bash`.
4. **Planner side process.** `side.rs::command` adds them after `env_clear`. Do not put them in `SideSpec.env`, which derives `Debug`.
5. `script_text.rs`: keep the shell text as constants there. `build_wrapper_script` is 47 lines. Correct the comments that say no credential reaches a session: the sign-in variables reach `claude`, nothing else does.

With no sign-in variable set, sessions must start and behave as they do now.

**Tests to change.** The environment test in `wrapper/tests.rs` asserts that the key is absent: it now asserts that `LOOM_CLAUDE_API_KEY` reaches the command, that `ANTHROPIC_API_KEY` and `GITHUB_TOKEN` do not, and that the script text does not hold the value. Tests of the planner script that run it with `sh` use `bash`, in `loom/tests/plan_session_bridge_runtime_contracts/launch.rs` too: change that call and no assertion. Those tests need the existing skip for a host without process substitution.

**New tests.** A value with spaces, quotes, `$` and a newline arrives unchanged; the `tee` environment lacks it; the recorded PID is that of the final command; the `new-session` command carries the names in its environment and not in its arguments; no variable set gives a session with none and an empty stderr log.

**Contract file (never write):** `loom/src/orchestrator/terminal/launch/wrapper/sign_in_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::` and `... --lib plan_session::` pass.

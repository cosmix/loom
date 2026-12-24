# sign-in-spawns: give the variables back where loom starts claude itself

Read `common.md` beside this file first. `sign-in-core` has finished: `process::sign_in::{apply, current}` exist, with the interface in `sign-in-core.md`.

**Why.** `main` now removes the sign-in variables from loom's own environment, so each place that starts `claude`, or a loom process that will, must add them back.

**Owns:** `loom/src/claude/session.rs`, `loom/src/commands/run/auth_preflight.rs`, `loom/src/daemon/server/launch.rs`, `loom/src/daemon/server/launch/tests.rs`, `loom/src/plan_server/run/start.rs`, `loom/src/plan_server/run/start/tests.rs`, `loom/src/fs/plan_review/summary.rs`, `loom/src/commands/ask/run.rs`, `loom/src/commands/ask/mod.rs`, `loom/src/commands/ask/run_tests.rs`.

1. `claude/session.rs::spawn_foreground`: `sign_in::apply(&mut cmd)` before the spawn. The operator is at the terminal, so the native names are right.
2. `fs/plan_review/summary.rs`: the same on its `claude` command.
3. `daemon/server/launch.rs`: in `spawn_daemon`, on the command `daemon_command` returned, which has already applied the captured environment. Leave `daemon_command` and its signature alone: other tests call it. The child takes them out of its own environment again in `main`.
4. `plan_server/run/start.rs`: on both commands that start `loom run`. Extract the two command builders and give them `&SignInEnv`, so a test can pass one.
5. `commands/ask`: `Worker` gains `sign_in: bool`, true only for the Claude process lane; the run applies the variables only then. No other lane may receive them.
6. `auth_preflight.rs`: the refusal text also names the sign-in variables a session receives, and its advice becomes `run claude /login or set ANTHROPIC_API_KEY, then loom run again`.

**Traps.** Every call goes after the last `env_clear` or environment replacement of that command. Never log a command with `{:?}`. `loom pressure --dry-run` prints arguments only and must stay so.

**Tests.** The two `loom run` builders carry the key when given a `SignInEnv` that holds one (read it with `get_envs`); an `ask` worker of another lane does not; the refusal text names the variable.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib commands::`, `... --lib daemon::server::` and `... --lib plan_server::run::` pass.

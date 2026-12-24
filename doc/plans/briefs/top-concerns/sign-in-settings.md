# sign-in-settings: the agent's commands cannot read the key

Read `common.md` beside this file first. `sign-in-core` has finished: the interface is in `sign-in-core.md`.

**Owns:** `loom/src/sandbox/settings/policy.rs`, `loom/src/sandbox/settings/policy/tests.rs`, `loom/src/orchestrator/terminal/launch/session_settings/contents.rs`, `loom/src/plan_session/sandbox/mod.rs`, `loom/src/plan_session/sandbox/assert.rs`, `loom/src/plan_session/sandbox/tests.rs`, `loom/src/plan_session/sandbox/tests_kinds_fixture.rs`.

**Why this is above the floor.** It is the only thing between an agent's shell and the operator's key.

1. `policy.rs::sandbox_settings`, when the sandbox is enabled: `sandbox["credentials"] = sign_in::credential_denies()`. Always, whether or not a key is set. Measured on Claude Code 2.1.357: with the deny a sandboxed command sees an empty variable, without it the value.
2. `plan_session/sandbox/mod.rs::sandbox_layer`: the same key in its settings object. The file is 398 lines: one line.
3. `contents.rs::capsule_settings` and the planner's settings: set the top-level `apiKeyHelper` from `claude::auth::session_sign_in().api_key_helper()`, only when it is `Some`: the same value the session's environment is built from. Without a key the setting must be absent, or it would replace a helper the operator configured. The planner's goes through a small helper function outside the 398-line file if it does not fit.
4. `assert.rs::assert_planning_settings` checks that the credentials block is present when the sandbox is on.

The settings hold the text of the helper command, never the key.

**Limit to state in the doc comment.** With the sandbox off, and in commands that run outside it, the agent's shell can read the variable, as it can in any Claude Code session started with a key.

**Tests.** Every secret name is denied in stage and planner settings; the helper appears only when a key is held; the serialised settings never contain the key's value; settings without a key are otherwise unchanged.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib sandbox::`, `... --lib orchestrator::terminal::launch::` and `... --lib plan_session::sandbox::` pass.

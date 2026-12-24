# sign-in-core: loom holds the sign-in variables and gives them to claude alone

Read `common.md` beside this file first.

**Rule of the operator.** Signing in to Claude with an API key in the environment is a supported mode. Nothing in loom may break under it.

**Defect.** Stage and planner sessions, and the login probe, run under `AGENT_SESSION_ENV_NAMES` (`loom/src/process/environment.rs`), which leaves the key out. `loom run` therefore refuses to start and the planner is read-only for someone who has only a key.

**Owns:** `loom/src/process/sign_in.rs` (new), `loom/src/process/sign_in_tests.rs` (new), `loom/src/process/mod.rs`, `loom/src/main.rs`, `loom/src/claude/auth.rs`, `loom/src/claude/auth_tests.rs`.

**Why this is above the floor.** The key must reach every `claude` and nothing else. A missed path either leaves a user signed out or hands the key to a build script, and no ordinary test shows the second.

**Design: deny by default.** Every loom process takes the variables out of its own environment at the very start of `main`, as `git/signing.rs` does for the signing variables, and only a `claude` start adds them back. Acceptance criteria, provisioning, git, native workers and tmux helpers then need no filter of their own.

**Pinned interface** of `process::sign_in`, public where the tests of other modules need it:

- `SIGN_IN_ENV_NAMES`: `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN`, `ANTHROPIC_BASE_URL`, `ANTHROPIC_CUSTOM_HEADERS`. `pub const SESSION_KEY_ENV: &str = "LOOM_CLAUDE_API_KEY";`
- `#[derive(Clone, Default)] pub struct SignInEnv` with `from_source(source) -> Self` over any iterator of pairs (empty values skipped), `pairs()`, `apply_to(&self, &mut Command)` and `session_pairs(&self) -> Vec<(&'static str, OsString)>`. `Debug` is written by hand and prints names only.
- `session_pairs` is for an unattended or loom-configured session: it is `pairs()` with `ANTHROPIC_API_KEY` renamed to `SESSION_KEY_ENV`. An interactive `claude` that finds a new `ANTHROPIC_API_KEY` stops and asks "Do you want to use this API key?", with No selected, which would hang a stage. Measured on Claude Code 2.1.357. A key supplied by `apiKeyHelper` raises no question.
- `from_source` also reads `SESSION_KEY_ENV` as `ANTHROPIC_API_KEY` when the latter is absent, so a loom started inside a session still has the key.
- `pub fn take_from_process()`: capture, install once, remove the five names and `SESSION_KEY_ENV` from the process. `pub fn current() -> SignInEnv`: the installed value, else what the process holds; under `cfg(test)` the fallback is empty, so no test depends on the developer's shell. `pub fn apply(command: &mut Command)`: `current().apply_to(command)`.
- `pub fn api_key_helper(&self) -> Option<&'static str>` on `SignInEnv`: `Some` only when a key is held, with the text `printf %s "$LOOM_CLAUDE_API_KEY"`.
- `pub fn credential_denies() -> serde_json::Value`: `{"envVars":[{"name":"...","mode":"deny"}, ...]}` for every name but `ANTHROPIC_BASE_URL`, `SESSION_KEY_ENV` included.

**Steps**

1. `main.rs`: `loom::process::sign_in::take_from_process();` as the first statement, before any thread exists. `main` is 49 lines: add exactly one.
2. `auth.rs`: new `pub fn session_sign_in() -> SignInEnv`, the variables an unattended or loom-configured session gets. **A login that works without them wins.** Someone with a claude.ai login and a key in the shell runs stages on the subscription today; handing their sessions the key would move them to API billing without asking and switch Remote Control off. So: nothing held gives an empty value and runs no probe; otherwise run the login probe once per process, under the session environment without the variables. `LoggedIn` gives an empty value; `NotLoggedIn` gives `current()`; `Unknown` gives `current()` and one warning line, since a user who has only a key must not be signed out by a slow probe. Memoise it. Split the decision into a function that takes the probe, for the tests.
   `stage_auth_status_from` adds the sign-in variables of its source under their own names after the environment is cleared. `stage_auth_status` must chain `session_sign_in().pairs()` onto `std::env::vars_os()`: `main` has already emptied the process of them, so passing `vars_os()` alone, as today, would report every key user as logged out. `operator_auth_status` adds `current()`. The probe is not interactive, so it needs no renaming; `claude auth status --json` then reports `api_key` or `oauth_token`.
3. Do not add the names to `AGENT_SESSION_ENV_NAMES` or either allowlist: both session scripts turn that list into program arguments, and one of them is a file.

**Traps.** Never print a `Command` that carries these variables with `{:?}`: Rust prints its environment. Tests build values with `from_source` and never change the process environment. Use invented values only.

**Tests.** `Debug` of a held key has the name and not the value; `session_pairs` renames the key and keeps the others; an empty value is not held; the helper is absent without a key; the deny list has every secret name; a fake `claude` that reports logged in only when it sees the key is `LoggedIn` through the stage probe, both through the `_from` form and through the composition `stage_auth_status` uses; a login that works without the key gives an empty session value, a missing one gives the key, an inconclusive probe gives the key.

**Contract files (never write):** `loom/src/process/sign_in_contract_tests.rs`, `loom/src/claude/key_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib process::` and `... --lib claude::` pass.

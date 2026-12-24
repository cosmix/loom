# bootstrap-fixtures: let the integration tests run bootstrap under the capsule

Read `common.md` beside this file first. `bootstrap-confine` has finished: `loom knowledge bootstrap` prepares a capsule, clears the environment and moved its marker to the session's scratch directory.

**Problem.** Tests drive the real binary with fake `claude` scripts that no longer fit: they do not answer the capsule probe, they touch the old marker path, and they read `FAKE_*` variables the cleared environment drops.

**Owns:** `loom/tests/integration/knowledge_bootstrap.rs`, `loom/tests/integration/knowledge_bootstrap_support.rs`, `loom/tests/foreground_timeout_contracts.rs`. The last is an earlier plan's contract file: change its fixture and no assertion.

1. A fake answers `--help` first, printing the flags the probe looks for (read `probe_capsule_support` in `loom/src/orchestrator/terminal/launch/capsule.rs`), before it logs anything. A probe is not a session, so `assert!(!sandbox.log_exists())` in the dry-run test must keep its meaning.
2. A fake takes the marker path from the `touch --` command in the arguments it receives.
3. Paths a fake needs (log, arguments, brief) are written into the script when the test creates it, not passed as environment variables.
4. `HOME`, and `XDG_RUNTIME_DIR` when set, must not be under `/tmp`: the launcher refuses such a scratch root. Use a directory under `env!("CARGO_TARGET_TMPDIR")`, unique per test and removed afterwards, with this build's hooks installed the way other integration tests install them. Never touch the real home directory.
5. Where the capsule cannot be made (`bwrap` or `socat` missing, or a nested sandbox), skip through the existing skip helper with its reason. The refusal itself is worth one test that needs neither: a host without the capability gets the message from `bootstrap-confine.md` and no brief is left.

Do not weaken an assertion. If one no longer describes correct behaviour, report it.

Add one test: with `ANTHROPIC_API_KEY` as the only credential, bootstrap starts its fake `claude`, the fake sees `LOOM_CLAUDE_API_KEY`, and neither the settings file nor the arguments hold the value.

**Contract file (never write):** `loom/tests/bootstrap_confinement_contracts.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --test integration knowledge_bootstrap` and `... --test foreground_timeout_contracts` pass. Say which tests skipped here and why.

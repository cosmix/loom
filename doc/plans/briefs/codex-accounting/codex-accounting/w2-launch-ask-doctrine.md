# W2 — Native launch flag, `loom ask` model check, astra in doctrine text

Tier: haiku (`loom-software-developer`). You are a leaf worker: spawn no subagents, run no git,
touch only the files you own. Every decision is settled below; if you meet one that is not, stop
and report it. The frozen contract files are read-only.

## Files you own

- `loom/src/native_worker/boundary/mod.rs`
- `loom/src/native_worker/boundary/linux.rs`
- `loom/src/native_worker/boundary/codex_home_tests.rs`
- `loom/src/commands/ask/mod.rs`
- `loom/src/orchestrator/signals/format/codex.rs`
- `loom/src/orchestrator/signals/format/codex_native.rs`
- `loom/src/orchestrator/signals/format/sections/semi_stable.rs`
- `loom/src/orchestrator/signals/tests_doctrine.rs`
- `README.md`

Read-only (frozen contract): `loom/src/commands/ask/contract_tests.rs`.

## 1. Disable `multi_agent` on native Codex workers

Codex enables its `multi_agent` feature by default; a worker that spawns child threads writes
rollouts loom never attributes. `loom ask` already disables it (`commands/ask/backend.rs:21-29`).

- In `loom/src/native_worker/boundary/mod.rs`, above `app_server_args` (`:192-198`), add with no
  `cfg` attribute:

  ```rust
  /// The arguments the boundary hands the codex program. `multi_agent` is off:
  /// token accounting follows one thread per worker.
  pub(super) const APP_SERVER_ARGS: [&str; 5] =
      ["app-server", "--disable", "multi_agent", "--listen", "stdio://"];
  ```

- The macOS-only `app_server_args()` returns `APP_SERVER_ARGS.map(std::ffi::OsString::from).into()`.
- `loom/src/native_worker/boundary/linux.rs:83` becomes
  `args.extend(super::APP_SERVER_ARGS.map(OsString::from));`.
- In `codex_home_tests.rs` add the test `argv_disables_multi_agent`, written like
  `argv_project_codex_dir_is_read_only` (`:208-216`): return early when `no_bwrap(..)` says so,
  build `RealFixture::new()`, and assert with the file's `position` helper that `fixture.argv()`
  holds the five words `app-server`, `--disable`, `multi_agent`, `--listen`, `stdio://` in a row.
- Run `cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary`. A failing test
  in a file you do not own: stop and report it.

## 2. `loom ask --backend codex --model` goes through `resolve_codex_model`

`AskRequest::model` (`loom/src/commands/ask/mod.rs:65-71`) hands `--model` to `codex exec -m`
unchecked. Every other Codex entry point resolves through `crate::codex::resolve_codex_model`
(`loom/src/codex.rs:53`), which returns the listed id for a known family (upgrading a superseded
version) and `None` otherwise.

- Change the method to `fn model(&self) -> Result<&str>`:
  - no `--model`: `Ok(self.backend.default_model())`;
  - `Backend::Codex` with a model: `crate::codex::resolve_codex_model(model)` or
    `anyhow::bail!("unknown codex model `{model}`; known models: {}", crate::codex::CODEX_MODELS.join(", "))`;
  - any other backend: `Ok(model)` as today.
- The two callers are `mod.rs:122` and `:140`; both use `?`. In `answer` (`mod.rs:132-140`)
  resolve the model before calling `ask`, so an unknown model fails before any worker starts.
- Update the `--model` help text at `mod.rs:45` to
  `/// Model (default: haiku on claude, the luna tier on codex; codex accepts its listed models)`.

## 3. Name `gpt-6.3-astra` wherever luna is named

Astra and luna are both tiers used only on request; three texts name luna alone.

- `format/codex.rs:95`: `luna only when the user or plan asks` becomes
  `luna and astra only when the user or plan asks`.
- `format/codex.rs:128`: `luna only on request` becomes `luna and astra only on request`.
- `format/sections/semi_stable.rs:91-92`: the list `(gpt-6.1-terra /` `gpt-6.2-sol / gpt-6-luna)`
  becomes `gpt-6.1-terra / gpt-6.2-sol / gpt-6.3-astra / gpt-6-luna` inside the same parentheses.
  Re-wrap the two string lines so neither passes 100 columns; keep every other word.
- `format/codex_native.rs:232-240` (`native_text_interpolates_models_and_effort`): add
  `CODEX_IMPLEMENTER_MODEL_ASTRA` to the list of constants the loop checks.
- `tests_doctrine.rs`: next to `block_b_names_codex_sol` (`:184`), add
  `block_b_names_codex_astra`, the same test with `CODEX_IMPLEMENTER_MODEL_ASTRA`.
- `README.md:549`: `GPT-6.2 Astra and GPT-6 Luna` becomes `GPT-6.3 Astra and GPT-6 Luna`.
  `README.md:1420`: `GPT-6.2 Astra or GPT-6 Luna` becomes `GPT-6.3 Astra or GPT-6 Luna`. Keep the
  table's column alignment. No other README text changes.
- Run `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals`. If a size test in
  `tests_size.rs` fails, do not raise its ceiling: stop and report the test name and both numbers.

## Checks

```bash
cargo fmt --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary
cargo test --manifest-path loom/Cargo.toml --lib commands::ask
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
```

Never run the full suite. Record mistakes and surprises with `loom memory note` at once. Report:
files changed, each check with its result, anything unresolved.

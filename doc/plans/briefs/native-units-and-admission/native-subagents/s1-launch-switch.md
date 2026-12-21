Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagents / s1-launch-switch

Lane: agy helium, effort high; common.md rule 13 binds you, about 20 minutes. Starts with s2, s3, s4, s5 and s6 once the main agent wrote the contract module lines.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed: every fixture you build from it carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the user's `loom subagents probe`; where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

The launch half of NS2: with `subagents` true, Codex starts with its multi-agent feature on, and agy's `initialize` announces the subagent capability and per-call token usage of protocol version 1. With `subagents` false, both are byte for byte what loom sends at 62beb743c. The flag reaches you from the manifest through the skeleton's plumbing.

## Files you own

- `loom/src/native_worker/boundary/mod.rs` (body of `app_server_args`, the constant's comment, one test module line)
- `loom/src/native_worker/boundary/app_server_args_tests.rs` (new)
- `loom/src/native_worker/acp/wire.rs` (body of `initialize`, one test module line)
- `loom/src/native_worker/acp/wire_tests.rs` (new)

Read only: `boundary/launch_spec.rs`, `boundary/codex_home_tests.rs`, `acp/mod.rs`, `acp/tests.rs`; the contract files `boundary/launch_switch_contract_tests.rs` and `acp/wire_contract_tests.rs` (report their result, change nothing).

## Read first

- `boundary/mod.rs`: `APP_SERVER_ARGS` = `["app-server", "--disable", "multi_agent", "--listen", "stdio://"]` with the comment "`multi_agent` is off: token accounting follows one thread per worker"; the skeleton's inert `app_server_args(subagents: bool) -> Vec<OsString>`. Linux (`boundary/linux.rs`) and macOS (`spawn_with_args(spec, &spec.launch.args)`) both start `spec.launch.args`, so this one function covers both.
- `acp/wire.rs::initialize(id, client_version, subagents)`: today's frame `{"jsonrpc":"2.0","id":id,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{},"clientInfo":{"name":"loom","version":client_version}}}`.
- `commands/ask/backend.rs` disables `multi_agent` for `loom ask`: not a worker launch, leave it.

## Check the Codex feature name first (offline host calls)

```bash
codex --version
codex features list 2>&1 | rg -i 'multi|agent|collab'
codex app-server --help 2>&1 | rg -i -- '--enable|--disable'
```

| Found | `ON` arguments |
| --- | --- |
| `multi_agent` listed, on or off by default | `["app-server", "--enable", "multi_agent", "--listen", "stdio://"]` |
| no `multi_agent`; one feature whose name or description names multi-agent, sub-agents or collaboration | the same with that name; report it |
| `codex` missing, no `features` subcommand, nothing matches | the first row; report "feature name unconfirmed" |

An explicit `--enable` covers a feature that is on by default as well as one that needs enabling (whether Codex enables it by default is one of the four unknowns of the section). The `OFF` arguments never change.

## The change

1. `boundary/mod.rs`: the comment of `APP_SERVER_ARGS` becomes `/// A worker launched with subagents off: the multi-agent feature is disabled, so the worker runs one thread (NS2).`. Add `const APP_SERVER_ARGS_SUBAGENTS: [&str; 5] = [..]` (the table's row) with `/// A worker launched with subagents on: the multi-agent feature is enabled; a child runs as a thread of the worker's own app-server, inside the same boundary (NS9).`. Replace the inert body and its `Inert:` doc line: `let args = if subagents { APP_SERVER_ARGS_SUBAGENTS } else { APP_SERVER_ARGS }; args.map(OsString::from).into()`. Add `#[cfg(test)]` / `#[path = "app_server_args_tests.rs"]` / `mod app_server_args_tests;` (not platform-bound).
2. `acp/wire.rs::initialize`: drop the `let _ = subagents;` line and the `Inert:` doc line; `let capabilities = if subagents { json!({"subagents": {}, "session": {"tokenUsage": {}}}) } else { json!({}) };` with the comment `// ACP RFDs "subagents" and "token-usage" (read 2026-12-20): \`{}\` opts in to child sessions; v1 sends per-call usage only to a client advertising session.tokenUsage.`; the frame takes `"clientCapabilities": capabilities`. `protocolVersion` stays 1 (version 2 is a preview). Add `#[cfg(test)] #[path = "wire_tests.rs"] mod tests;`.

## Tests

`app_server_args_tests.rs`: `off_is_the_disabled_launch` (exact five `OsString`s of today); `on_enables_and_never_disables` (`--enable` followed by the feature, no `--disable`, starts `app-server`, ends `--listen`, `stdio://`). Rejects a launch that ignores the flag or loses the stdio listener.

`wire_tests.rs`: `off_sends_todays_initialize` (the full frame above); `on_opts_in_at_version_1` (`clientCapabilities` equals `{"subagents": {}, "session": {"tokenUsage": {}}}`, `protocolVersion` 1, all other fields equal to the off frame). Rejects version 2 and any other change.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::app_server_args_tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::launch_switch_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp::wire
rustfmt --edition 2021 --check loom/src/native_worker/boundary/mod.rs loom/src/native_worker/boundary/app_server_args_tests.rs loom/src/native_worker/acp/wire.rs loom/src/native_worker/acp/wire_tests.rs
```

On Linux also `cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::codex_home_tests::argv_disables_multi_agent`: it passes unchanged (its fixture passes `false`).

## Report

Files and line counts; the probe commands' output lines and the table row taken; each check's result; lines added and deleted outside tests (about +10, -2); sentences made false: `doc/loom/knowledge/architecture/codex-concurrency.md` (sentinel `--disable multi_agent --listen stdio://`).

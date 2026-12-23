Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagents / s1-launch-switch

Lane: agy helium, effort high; common.md rule 13 binds you, about 20 minutes. Starts with s2, s3, s4, s5 and s6.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed, unless its section names the program version it was read at: every fixture you build from a claim carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the user's `loom subagents probe`; where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

The launch half of NS2: with `subagents` true, Codex starts with its multi-agent feature on, and agy's `initialize` announces the subagent capability and per-call token usage of protocol version 1. With `subagents` false, Codex starts without any subagent tool and agy's `initialize` frame is byte for byte what loom sends at the stage base. The flag reaches you from the manifest through the skeleton's plumbing.

## Files you own

- `loom/src/native_worker/boundary/mod.rs` (`APP_SERVER_ARGS`, the body of `app_server_args`, one constant, one test module line)
- `loom/src/native_worker/boundary/app_server_args_tests.rs` (new)
- `loom/src/native_worker/boundary/codex_home_tests.rs` (only the expected list of `argv_disables_multi_agent`)
- `loom/src/native_worker/acp/wire.rs` (body of `initialize`, one test module line)
- `loom/src/native_worker/acp/wire_tests.rs` (new)

Read only: `boundary/launch_spec.rs`, `acp/mod.rs`, `acp/tests.rs`; the contract files `boundary/launch_switch_contract_tests.rs` and `acp/wire_contract_tests.rs` (report their result, change nothing).

## Read first

- `boundary/mod.rs`: `APP_SERVER_ARGS` = `["app-server", "--disable", "multi_agent", "--listen", "stdio://"]` with the comment "`multi_agent` is off: token accounting follows one thread per worker"; the skeleton's inert `app_server_args(subagents: bool) -> Vec<OsString>`. Linux (`boundary/linux.rs`) and macOS (`spawn_with_args(spec, &spec.launch.args)`) both start `spec.launch.args`, so this one function covers both.
- `acp/wire.rs::initialize(id, client_version, subagents)`: today's frame `{"jsonrpc":"2.0","id":id,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{},"clientInfo":{"name":"loom","version":client_version}}}`.
- `commands/ask/backend.rs` disables `multi_agent` for `loom ask`: not a worker launch, leave it.

## Settled: the two argument lists

Read in Codex 0.179.0 on 2026-12-23, with no model run:

- `codex features list` names `multi_agent` (deprecated, on) and `multi_agent_v2` (stable, off). Codex says of the first that it "still controls the V1 fallback" and that `[agents].enabled = false` "disables subagent tools even when the model selects a subagent version, unless `[features].multi_agent_v2` is enabled". Every gpt-6 model loom offers selects version 2.
- So `--disable multi_agent` alone leaves the tools `spawn_agent`, `wait_agent` and `list_agents` on. `codex debug prompt-input -c model=gpt-6.1-terra --disable multi_agent x` still prints the `multi_agent_role` instructions; with `-c agents.enabled=false` added it does not.
- `codex app-server` accepts `-c`, `--enable` and `--disable` before `--listen`.

| | Arguments |
| --- | --- |
| `OFF` | `["app-server", "-c", "agents.enabled=false", "--disable", "multi_agent", "--disable", "multi_agent_v2", "--listen", "stdio://"]` |
| `ON` | `["app-server", "-c", "agents.enabled=true", "--enable", "multi_agent", "--listen", "stdio://"]` |

If `codex` is on your PATH, run `codex --version` and `codex features list 2>&1 | rg 'multi_agent'` and report what differs from the above. Write the lists of the table in any case.

## The change

1. `boundary/mod.rs`: `APP_SERVER_ARGS` becomes the `OFF` list, `[&str; 9]`, with the comment `/// A worker launched with subagents off (NS2). agents.enabled=false removes the subagent tools; the two features stay off because multi_agent_v2 would override it.`. Add `const APP_SERVER_ARGS_SUBAGENTS: [&str; 7] = [..]` (the `ON` list) with `/// A worker launched with subagents on: a child runs as a thread of the worker's own app-server, inside the same boundary (NS9).`. Replace the inert body and its `Inert:` doc line: `if subagents { APP_SERVER_ARGS_SUBAGENTS.map(OsString::from).into() } else { APP_SERVER_ARGS.map(OsString::from).into() }`. Add `#[cfg(test)]` / `#[path = "app_server_args_tests.rs"]` / `mod app_server_args_tests;` (not platform-bound). `codex_home_tests.rs::argv_disables_multi_agent`: its expected slice becomes the `OFF` list; nothing else changes there.
2. `acp/wire.rs::initialize`: drop the `let _ = subagents;` line and the `Inert:` doc line; `let capabilities = if subagents { json!({"subagents": {}, "session": {"tokenUsage": {}}}) } else { json!({}) };` with the comment `// ACP RFDs "subagents" and "token-usage" (read 2026-12-20): \`{}\` opts in to child sessions; v1 sends per-call usage only to a client advertising session.tokenUsage.`; the frame takes `"clientCapabilities": capabilities`. `protocolVersion` stays 1 (version 2 is a preview). agy 1.6.2 answers both frames alike (NS4a); the opt-in serves a later version. Add `#[cfg(test)] #[path = "wire_tests.rs"] mod tests;`.

## Tests

`app_server_args_tests.rs`: `off_removes_the_subagent_tools` (the `OFF` list exactly); `on_enables_and_never_disables` (`-c`, `agents.enabled=true`, then `--enable`, `multi_agent`; no `--disable`; starts `app-server`, ends `--listen`, `stdio://`). Rejects a launch that ignores the flag, one that disables only the old feature, and one that loses the stdio listener.

`wire_tests.rs`: `off_sends_todays_initialize` (the full frame above); `on_opts_in_at_version_1` (`clientCapabilities` equals `{"subagents": {}, "session": {"tokenUsage": {}}}`, `protocolVersion` 1, all other fields equal to the off frame). Rejects version 2 and any other change.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::app_server_args_tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::launch_switch_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp::wire
rustfmt --edition 2021 --check loom/src/native_worker/boundary/mod.rs loom/src/native_worker/boundary/app_server_args_tests.rs loom/src/native_worker/boundary/codex_home_tests.rs loom/src/native_worker/acp/wire.rs loom/src/native_worker/acp/wire_tests.rs
```

On Linux also `cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::codex_home_tests::argv_disables_multi_agent`, with its new expected list (its fixture passes `false`).

## Report

Files and line counts; what `codex features list` printed, when it could run; each check's result; lines added and deleted outside tests (about +10, -2); sentences made false: `doc/loom/knowledge/architecture/codex-concurrency.md` (sentinel `--disable multi_agent --listen stdio://`).

# shared-types / C5: lower_hex and the RFC 3339 parser at the remaining call sites

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. No git, no `.loom/`, no test that needs a git fixture, tmux, network or a confined child (compile such tests, say in the report they were not run). Keep every file at or under its current length: each edit below shrinks its file.

## Goal

Wave 1 of this stage created `crate::validation::lower_hex` and left `crate::utils::parse_rfc3339_utc` as the one RFC 3339 parser. You convert the call sites below onto them, so one definition of "lowercase hex of these lengths" and one of "RFC 3339 instant" remain. A site converts only when its accept set and result type stay exactly as they are; every other site stays untouched.

## The two helpers (wave 1 left them; `loom map` was built before wave 1 and does not show `lower_hex`)

```rust
// loom/src/validation.rs: true when text is only 0-9 and a-f and text.len() is one of lengths
pub fn lower_hex(text: &str, lengths: &[usize]) -> bool
// loom/src/utils.rs: chrono parse_from_rfc3339, offset normalised to UTC, None on any failure
pub fn parse_rfc3339_utc(value: &str) -> Option<chrono::DateTime<chrono::Utc>>
```

Call them by full path (`crate::validation::lower_hex`, `crate::utils::parse_rfc3339_utc`) or import them; drop any import the edit leaves unused (clippy denies it). `lower_hex("", &[n])` is false for n > 0, as the old length checks were.

## Files owned

The 25 files in the two tables below, and no other. Anchor by function name; earlier stages moved or edited some of these files.

## Hex sites that convert (replace the hand-written length and digit check; keep messages and control flow)

| File | Function | Becomes |
| --- | --- | --- |
| `loom/src/relay/line.rs` | `parse_hex_field` | `lower_hex(value, &[expected_len]).then(\|\| value.to_string())` |
| `loom/src/fs/inbox/paths.rs` | `validate_request_id` | `if !lower_hex(id, &[32])` guards the same `bail!` |
| `loom/src/host_verify/store.rs` | `validate_job_id` | `if lower_hex(job_id, &[32]) { return Ok(()); }`, drop the `hex` closure |
| `loom/src/fs/memory/parser.rs` | `is_event_id` | `lower_hex(id, &[32])` |
| `loom/src/plan_session/attachments/stored.rs` | `valid_id` | `lower_hex(id, &[ID_LEN])` |
| `loom/src/plan_session/attachments/parse.rs` | `is_sentence_id` | `text.strip_prefix("s-").is_some_and(\|hex\| lower_hex(hex, &[8]))` |
| `loom/src/plan_server/ids.rs` | `parse` | condition `lower_hex(value, &[32])` |
| `loom/src/plan_server/review/compare.rs` | `is_commit_id` | `lower_hex(text, &[40])` |
| `loom/src/git/worktree/scratch_admin.rs` | `is_shared_index` | `lower_hex(hash, &[40, 64])` |
| `loom/src/git/stage_commit/checks.rs` | `require_object_id` | condition `lower_hex(value, &[40, 64])`, drop the `hex` binding |
| `loom/src/verify/criteria/cache_manifest.rs` | `ObjectFormat::is_oid` | `lower_hex(value, &[len])` |
| `loom/src/web_server/auth.rs` | `validate_token_format` | `ensure!(lower_hex(token, &[64]), "<same message>")` |
| `loom/src/planning/trace/settle.rs` | `hash_word` | `lower_hex(word, &[HASH_LEN]).then(\|\| word.to_owned())` |
| `loom/src/models/forward_receipt/transcript/argv.rs` | `is_invocation_id` | `value.strip_prefix("inv-").is_some_and(\|hex\| lower_hex(hex, &[32]))` |
| `loom/src/commands/subagents/forward_jobs_wait.rs` | `valid_receipt_id` | `lower_hex(value, &[64])` |
| `loom/src/handoff/completion/identity.rs` | `validated_commit` | `ensure!(lower_hex(commit, &[40]), "<same message>")` |
| `loom/src/handoff/completion/attest.rs` | `verify_mac` | `.filter(\|value\| lower_hex(value, &[64]))` |
| `loom/src/git/target_guard/attestation.rs` | `is_object_id` | `lower_hex(id, &[40, 64])` |
| `loom/src/fs/admin_proof.rs` | `parse_proof`, the `mac` check | `if !lower_hex(mac, &[64])` guards the same `bail!`; leave the `nonce` check. This file was `src/commands/stage/admin_proof.rs` before the layering stage; it sits near 398 lines, so only shrink it |
| `loom/src/subagent_lifecycle/validation.rs` | `valid_digest` | `strip_prefix("sha256:").is_some_and(\|hex\| lower_hex(hex, &[64]))`; its old test `is_ascii_hexdigit && !is_ascii_uppercase` is the same set |
| `loom/src/commands/hook/worker_brief.rs` | `marker_nonce` | `lower_hex(nonce, &[32]).then(\|\| nonce.to_string())` |

## RFC 3339 sites that convert

| File | Function | Becomes |
| --- | --- | --- |
| `loom/src/orchestrator/tick.rs` | `parse_busy` | `let started_at = crate::utils::parse_rfc3339_utc(parts.next()?)?;` and `Busy { started_at, .. }` without `with_timezone` |
| `loom/src/orchestrator/tick.rs` | `read` | `let Some(recorded_at) = crate::utils::parse_rfc3339_utc(timestamp.trim()) else { return Ok(None); };` and `recorded_at` without `with_timezone`. Keep `DateTime`/`Utc` imports only if still used |
| `loom/src/orchestrator/monitor/completion_blockers.rs` | `idle_budget_expired` | `.and_then(crate::utils::parse_rfc3339_utc)` and `now.signed_duration_since(observed)` |
| `loom/src/planning/summary/cost/estimate.rs` | `totals` | `let Some(time) = crate::utils::parse_rfc3339_utc(&line.time) else { continue; };` the comparisons `time > now`, `time >= week_start` and `with_timezone(&Local)` compile unchanged on a `DateTime<Utc>` |
| `loom/src/quota/claude.rs` | `parse_resets_at` | `crate::utils::parse_rfc3339_utc(text).map(\|dt\| dt.timestamp())` |

## Sites that stay (do not touch; the reason is the evidence)

- Hex: `relay/mod.rs` test `new_request_id_is_thirty_two_lowercase_hex_characters` and every other test or fixture assertion on a generator's output (a test must not share the code it checks); `fs/safe_replace.rs` (`random[1..]` is a byte slice of a name that need not be UTF-8); `handoff/schema/completion_validate.rs::is_lower_hex(byte)` (a byte predicate with a separate length error); `native_worker/ids.rs` (names the offending character); every check built on `is_ascii_hexdigit` without an uppercase exclusion (it accepts uppercase): `process/boot_id.rs`, `plan_server/request.rs`, `plan_server/files/diff.rs`, `orchestrator/adjudication/prompt/sources.rs`, `orchestrator/orphan_candidates.rs`, `orchestrator/core/session_lifecycle.rs`, `host_verify/store/groups.rs`, `planning/runtime.rs`, `context/worktree_graph.rs`, `git/merge/{control_paths,resolved}.rs`, `git/{changes,revision}.rs`, `verify/review/base_move.rs`, `verify/completion/knowledge_baseline.rs`, `commands/subagents/wait/model.rs`.
- Timestamps: `plan_server/review/built.rs::section_changed`, `plan/amendment/journal.rs` and `subagent_lifecycle/claude.rs::validate_started_at` put chrono's parse error into the error they return, which the `Option` helper would drop; `commands/usage/time_range.rs::parse_until` the same; `commands/usage/transcript.rs::timestamp` is a lenient chrono parse; `handoff/completion/checkpoint.rs`, `handoff/schema/completion_validate.rs` and `models/forward_receipt.rs` carry a "Kept beside" comment (error text, zero-offset check); `fs/memory/parser.rs` and `orchestrator/signals/recovery_parsing.rs` parse a `%Y-%m-%d %H:%M:%S` format that is not RFC 3339.

## Traps

- Do not add a helper, wrapper or alias. Do not move `lower_hex` or `parse_rfc3339_utc`.
- A message, an exit code and a return type stay byte for byte; only the condition changes.
- `tick.rs` was edited by the orchestrator-core stage: read the function before editing.
- Several of these files have inline tests that call the function you edit; they must pass unchanged.

## Done when

`rg -n "b'a'..=b'f'|'a'..='f'" loom/src --glob '!*test*' --glob '!*tests/*'` finds only the files named under "Sites that stay". `rg -n 'parse_from_rfc3339' loom/src --glob '!*test*'` finds only `utils.rs` and the files named under "Sites that stay".

## Proof

```bash
cargo build --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib relay::
cargo test --manifest-path loom/Cargo.toml --lib fs::inbox
cargo test --manifest-path loom/Cargo.toml --lib fs::memory
cargo test --manifest-path loom/Cargo.toml --lib plan_session::attachments
cargo test --manifest-path loom/Cargo.toml --lib plan_server::ids
cargo test --manifest-path loom/Cargo.toml --lib planning::trace
cargo test --manifest-path loom/Cargo.toml --lib planning::summary::cost
cargo test --manifest-path loom/Cargo.toml --lib quota::claude
cargo test --manifest-path loom/Cargo.toml --lib handoff::completion
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::tick
```

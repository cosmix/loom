Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# l3-heartbeat: the contract writer's own heartbeat file

Stage `contract-liveness`, worker `l3-heartbeat`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you, about 20 minutes. Builds K8 (the file and its writers; l2-routing builds the routing that reads it) and the heartbeat half of K3.

## Files you own

- `loom/src/orchestrator/monitor/heartbeat_store.rs`
- `loom/src/orchestrator/monitor/heartbeat.rs` (367 lines at 62beb743c; you add under 30)
- `loom/src/orchestrator/monitor/heartbeat/tests.rs`
- `loom-hooks/_heartbeat.sh`
- `loom-hooks/_post-tool-heartbeat.sh`
- `loom-hooks/session-start.sh` (the design file left it out; its first heartbeat write needs the same split, see Traps)
- `loom/src/orchestrator/core/companion.rs` (one call: `retire_contract_session`, built by stage `contract-beside`, removes the writer's heartbeat file through your `cleanup_contract_heartbeat`; no other line of the file)
- `loom-hooks/tests/heartbeat-protocol.sh` (new cases for the writer's file; the script is already registered in `run-all.sh`, which you do not edit: a sibling stage edits it at the same time)

## Files you read only

- `loom-hooks/tests/post-tool-use-judge-heartbeat.sh` (the model for the new hook test)
- `loom-hooks/tests/session-start-heartbeat-escaping.sh` (how session-start.sh is driven)
- `loom/src/orchestrator/terminal/launch/wrapper.rs` (exports `LOOM_SESSION_TYPE`, the value of `SessionType`'s `Display`; the Contract kind prints `contract`, `loom/src/models/session/types.rs`)
- `loom/src/hooks/guard/finish/heartbeat/mod.rs`, `loom-hooks/_lifecycle.sh` (other heartbeat writers, see Traps)
- The briefs `l2-routing.md` and `l1-adoption.md` beside this one: they own the readers; you own none of their files.

## Code map (read at 62beb743c)

| File | Symbol | Today |
|---|---|---|
| `heartbeat_store.rs` | `heartbeat_path` | `<work>/heartbeat/<stage>.json` |
| `heartbeat_store.rs` | `judge_heartbeat_path`, `cleanup_judge_heartbeat` | `<work>/heartbeat/<stage>.adjudication.json`; removal logging NotFound as quiet. `JUDGE_STEM_SUFFIX` is imported from `heartbeat.rs` |
| `heartbeat.rs` | `JUDGE_STEM_SUFFIX` (`pub(super)`, `".adjudication"`) | marks a judge file |
| `heartbeat.rs` | `HeartbeatWatcher` (fields `heartbeats`, `judge_heartbeats`), `poll` | `poll` reads every `*.json` in `heartbeat/`; a stem ending in the judge suffix goes to `cache_judge_heartbeat` and yields no `HeartbeatUpdate`; every other stem is a stage id. A `<stage>.contract.json` file today would be read as a stage named `<stage>.contract` and produce an update |
| `heartbeat.rs` | `judge_heartbeat`, `remove_judge` | accessor and forget for the judge cache |
| `_post-tool-heartbeat.sh` | `_loom_heartbeat_locate` | picks `${HEARTBEAT_DIR}/${LOOM_STAGE_ID}.json`, or `.adjudication.json` when `LOOM_SESSION_TYPE=adjudication` |
| `_post-tool-heartbeat.sh` | `_loom_heartbeat_writable` | refuses a symlink; runs `loom_heartbeat_owner_is_current` unless the type is adjudication |
| `_heartbeat.sh` | `loom_heartbeat_owner_is_current` and the lock helpers | ownership is the stage record's `session:` field; sourced by the other hooks, guarded by `_LOOM_HEARTBEAT_LOADED` |
| `session-start.sh` | the block after the comment "A symlinked heartbeat path is refused" | sets `HEARTBEAT_FILE` to `<stage>.json`, takes the lock, and writes unless `loom_heartbeat_owner_is_current` refuses |
| `loom-hooks/tests/heartbeat-protocol.sh` | the cases and helpers of the heartbeat hook test | registered in `run-all.sh`; you add cases to it and register nothing |

The tree at the stage base differs from 62beb743c (contract-beside and the agy plan merged). Read this map again at the stage base before your first edit, anchor by symbol or sentinel phrase and never by line number, and report any name that moved.

## Pinned signatures

```rust
// loom/src/orchestrator/monitor/heartbeat_store.rs, beside judge_heartbeat_path
pub const CONTRACT_STEM_SUFFIX: &str = ".contract";
pub fn contract_heartbeat_path(work_dir: &Path, stage_id: &str) -> PathBuf; // heartbeat/<stage>.contract.json
pub fn cleanup_contract_heartbeat(work_dir: &Path, stage_id: &str);

// loom/src/orchestrator/monitor/heartbeat.rs, beside judge_heartbeat and remove_judge
pub fn contract_heartbeat(&self, stage_id: &str) -> Option<&Heartbeat>;
pub fn remove_contract(&mut self, stage_id: &str);
```

`heartbeat.rs` re-exports `contract_heartbeat_path` and `cleanup_contract_heartbeat` in the same `pub use super::heartbeat_store::{...}` list as the judge pair, so `heartbeat::contract_heartbeat_path` resolves for l2-routing.

## Steps

1. `heartbeat_store.rs`: add `CONTRACT_STEM_SUFFIX` and `contract_heartbeat_path` after `judge_heartbeat_path`, same shape: `work_dir.join("heartbeat").join(format!("{stage_id}{CONTRACT_STEM_SUFFIX}.json"))`. Add `cleanup_contract_heartbeat` after `cleanup_judge_heartbeat`, same body with the contract path, tracing target `loom::contract` and message "failed to remove the contract writer heartbeat". Rust has no shared helper for the judge pair today; keep two functions of 12 lines rather than a generic one.
2. `heartbeat.rs`: extend the `pub use super::heartbeat_store::{...}` list with `CONTRACT_STEM_SUFFIX`, `cleanup_contract_heartbeat`, `contract_heartbeat_path` (keep the list sorted as rustfmt leaves it). Add field `contract_heartbeats: HashMap<String, Heartbeat>` after `judge_heartbeats` with a doc comment (the stage's contract writer, keyed by stage id, so a writer's timestamp answers for the writer and never for the stage session), initialised in `new` with `HashMap::new()`.
3. `heartbeat.rs` `poll`: after the judge branch and before `let stage_id = stem.to_string();`, add a branch `if let Some(stage_id) = stem.strip_suffix(CONTRACT_STEM_SUFFIX) { self.cache_contract_heartbeat(stage_id, &path); continue; }`. Add `cache_contract_heartbeat` as a copy of `cache_judge_heartbeat` writing `contract_heartbeats`, with its doc comment saying it produces no `HeartbeatUpdate` for the same reason (an update lands on the stage's session record, and the writer is not that session). Add `contract_heartbeat` and `remove_contract` beside `judge_heartbeat` and `remove_judge`. Run `rustfmt --edition 2021` on the file; the file must stay at or under 400 lines.
4. `_heartbeat.sh`: add two functions after `loom_heartbeat_owner_is_current`:

```bash
# loom_heartbeat_stem_suffix - Stem suffix of the heartbeat file this session owns
# beside the stage session's: a judge and a contract writer each work on a stage
# whose record names another session, so each gets a file of its own on the same
# stage key (loom/src/orchestrator/monitor/heartbeat.rs reads both suffixes).
loom_heartbeat_stem_suffix() {
    case "${LOOM_SESSION_TYPE:-}" in
    adjudication) printf '%s' ".adjudication" ;;
    contract) printf '%s' ".contract" ;;
    esac
}

# loom_heartbeat_has_own_file - True when this session writes a file of its own.
loom_heartbeat_has_own_file() {
    [[ -n "$(loom_heartbeat_stem_suffix)" ]]
}
```

5. `_post-tool-heartbeat.sh` `_loom_heartbeat_locate`: replace the adjudication `if` block with `HEARTBEAT_FILE="${HEARTBEAT_DIR}/${LOOM_STAGE_ID}$(loom_heartbeat_stem_suffix).json"` (one line, set where the plain path is set today). In `_loom_heartbeat_writable`: replace `[[ "${LOOM_SESSION_TYPE:-}" != "adjudication" ]]` by `! loom_heartbeat_has_own_file`; update the comment above it to "an adjudication session and a contract writer each own their own file". Behaviour for adjudication is unchanged.
6. `session-start.sh`: a contract writer's SessionStart must write its own file and skip the ownership gate. Before `HEARTBEAT_FILE=`, add `HEARTBEAT_SUFFIX=""` and `[[ "${LOOM_SESSION_TYPE:-}" == "contract" ]] && HEARTBEAT_SUFFIX=".contract"`; use `"${HEARTBEAT_DIR}/${LOOM_STAGE_ID}${HEARTBEAT_SUFFIX}.json"`; change the gate line to `elif [[ -z "$HEARTBEAT_SUFFIX" ]] && ! loom_heartbeat_owner_is_current ...`. Adjudication keeps today's behaviour here (do not widen it). Add a two-line comment naming why.
7. `loom-hooks/tests/heartbeat-protocol.sh`: add the writer cases of the Tests section to this script, with its own helpers; add no new script and no `run_test` line.
8. `heartbeat/tests.rs`: Rust tests below.
9. `loom/src/orchestrator/core/companion.rs`, `retire_contract_session` (built by stage `contract-beside`): once the writer is retired, call your `cleanup_contract_heartbeat` for the stage, as `judge_close.rs` calls `cleanup_judge_heartbeat` for a judge. Edit no other line of that file; if the function has another name at the stage base, find it with `rg -n 'fn retire_contract' loom/src/orchestrator/core` and report it.

## Tests

`heartbeat/tests.rs` (Rust):

- `contract_heartbeat_path_has_contract_stem`: for a temp work dir, `contract_heartbeat_path(dir, "stage-1")` ends with `heartbeat/stage-1.contract.json`, differs from `heartbeat_path` and from `judge_heartbeat_path`. Rejects a path that reuses the stage's file.
- `writer_heartbeat_never_overwrites_stage_heartbeat`: write the stage heartbeat (session `stage-session`) with `write_heartbeat`; write a second `Heartbeat` (session `writer-session`) as JSON to `contract_heartbeat_path` (create the directory; `write_heartbeat` always writes the stage path); poll a `HeartbeatWatcher`. Assert exactly one `HeartbeatUpdate` (stage id `stage-1`, session `stage-session`), `get_heartbeat("stage-1")` is the stage's, `get_heartbeat("stage-1.contract")` is `None`, `contract_heartbeat("stage-1")` is the writer's, and the stage file on disk still names `stage-session`. Rejects a watcher that reads the writer file as a stage named `stage-1.contract` or lets it replace the stage's cache.
- `watcher_forgets_a_retired_writer_heartbeat`: after the poll above, `remove_contract("stage-1")` makes `contract_heartbeat` `None` and leaves `get_heartbeat` unchanged; `cleanup_contract_heartbeat` removes the file and a second call (NotFound) does not panic.

`loom-hooks/tests/heartbeat-protocol.sh` (shell; the hook reads a JSON payload, no project language involved): add these cases, with the `stage_owner` helper and driving pattern of `post-tool-use-judge-heartbeat.sh` copied in where the script lacks them. Cases: (a) `LOOM_SESSION_TYPE=contract`, session `writer-session`, stage record owned by `stage-agent-session`, run `post-tool-use.sh` with a Bash payload: `heartbeat/test-stage.contract.json` exists with `session_id` `writer-session` and `stage_id` `test-stage`, and `heartbeat/test-stage.json` does not exist. (b) Same environment through `session-start.sh` (drive it as `session-start-heartbeat-escaping.sh` does): the contract file exists, the stage file does not. (c) Stage file already holding the stage session's heartbeat (`session_id` `stage-agent-session`) then a writer post-tool run: the stage file is byte-identical afterwards. (d) No `LOOM_SESSION_TYPE`, session `writer-session` not owning the stage: no heartbeat file of either name (the ownership gate still refuses). Each case rejects an implementation that lets the writer through the stage's file or drops the gate for ordinary sessions.

## Checks to run

```bash
cd loom && rustfmt --edition 2021 --check src/orchestrator/monitor/heartbeat.rs src/orchestrator/monitor/heartbeat_store.rs src/orchestrator/monitor/heartbeat/tests.rs
cd loom && cargo test -p loom heartbeat
bash loom-hooks/tests/post-tool-use-judge-heartbeat.sh
bash loom-hooks/tests/session-start-heartbeat-escaping.sh
bash loom-hooks/tests/heartbeat-protocol.sh
shellcheck loom-hooks/_heartbeat.sh loom-hooks/_post-tool-heartbeat.sh loom-hooks/session-start.sh loom-hooks/tests/heartbeat-protocol.sh
```

Skip `shellcheck` if it is not installed and say so. Run no other tests.

## Traps

- The watcher keys every file by its stem. Without step 3 the writer file becomes a phantom stage `<stage>.contract` and its updates reach the update handler (source: `HeartbeatWatcher::poll`, 62beb743c).
- Two other writers also write `<stage>.json`: `loom_lifecycle_refresh_heartbeat` in `_lifecycle.sh` (SubagentStop and TeammateIdle) and the Rust completion heartbeat in `loom/src/hooks/guard/finish/heartbeat/mod.rs`. Both gate on the stage record's `session:` field, so a writer cannot overwrite the stage file through them; you do not edit them. A writer's subagent refresh therefore writes nothing; report it as a gap, do not widen it.
- A writer's SessionStart runs beside the stage session's, possibly before the stage record names its session. With no readable owner, `loom_heartbeat_owner_is_current` lets the first writer create `<stage>.json`, and then the stage session is refused as a non-owner (source: the "ordinary first SessionStart" comment in `_heartbeat.sh`). Step 6 prevents it.
- A replaced writer reuses the file name. Readers compare the heartbeat's `session_id` with the live writer's id, as the file may hold a predecessor's record (l2-routing's concern; say nothing in the hook).
- Stage ids with a trailing `.contract` or `.adjudication` collide with the suffix rule; the judge file has the same property and loom's stage id rule is out of scope here.
- `LOOM_SESSION_TYPE` is exported by the launch wrapper only for sessions it launches; its value for the Contract kind is `contract` (`Display` of `SessionType`). Verify with `rg -n 'contract' loom/src/models/session/types.rs` at the base.

## Report back

Files changed; names that moved. The one call you added in `retire_contract_session` (`orchestrator/core/companion.rs`) and the `HeartbeatWatcher` call site you chose for `remove_contract`. Name the gap in the subagent refresh. Nothing for the doctrine stage.

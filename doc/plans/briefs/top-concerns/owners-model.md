# owners-model: one criterion dispute can name entries of several stages

Read `common.md` beside this file first.

**Defect.** Integration-verify re-runs every completed stage's wiring. One reviewed rename can break patterns of several stages, and each owner stage needs its own dispute and its own adjudication, against a limit of three. The fourth parks the plan.

**Owns:** `loom/src/models/dispute_criterion.rs`, `loom/src/models/dispute.rs`, `loom/src/cli/types_stage_disputes.rs`, `loom/src/cli/types_stage_disputes_tests.rs`, `loom/src/stage_service/types.rs`, `loom/src/daemon/protocol.rs`, `loom/src/daemon/protocol_debug.rs`, `loom/src/daemon/wire_tests.rs`, `loom/src/daemon/server/stage_control.rs`, `loom/src/daemon/server/dispute_owner_tests.rs`, `loom/src/daemon/server/self_service_tests.rs`, `loom/src/daemon/server/tests/self_service_client.rs`, `loom/src/commands/stage/dispute_transport.rs`, `loom/src/commands/stage/dispute_wording.rs`, `loom/src/commands/stage/dispute_criteria_tests.rs`, `loom/src/fs/stage_request/apply.rs`, `loom/src/fs/stage_request/tests/apply.rs`, `loom/src/fs/stage_request/tests/spool.rs`, `loom/src/orchestrator/core/inbox_drain/stage_request_dispatch.rs`. To keep the crate compiling you may also add the new field, and nothing else, in `loom/src/orchestrator/adjudication/prompt.rs`, `prompt/tests_owner.rs`, `tests_owner_wiring.rs` and `verdict_indices_contract_tests.rs` of the same directory; `owners-verdict` edits the first three after you.

**Pinned shape** (the other units and the contracts use exactly this)

- `models/dispute_criterion.rs`: `#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)] #[serde(deny_unknown_fields)] pub struct OwnerEntries { pub stage: String, pub criterion_indices: Vec<usize> }`.
- Re-export `OwnerEntries` from `models/dispute.rs` beside `CriterionTarget`; the path the contracts use is `models::dispute::OwnerEntries`.
- `CriterionTarget` and `DisputeKind::Criterion` gain `more_owners: Vec<OwnerEntries>`; in serialised types with `#[serde(default, skip_serializing_if = "Vec::is_empty")]`. `owner_stage` and `criterion_indices` keep the first owner, so a request with one owner reads and writes as today.
- `CriterionTarget::owners(&self) -> Vec<OwnerEntries>`: the first owner, when there is one, then `more_owners`. The same accessor on `DisputeKind`, empty for other kinds.
- The same field travels through `StageRequest::Dispute` and `Request::DisputeCriteria` and every pass-through in the owned files.

**CLI.** `--criterion <stage>:<n>`, repeatable, only with `--field wiring` or `--field reachable`, in conflict with `--owner-stage` and `--criterion-index`. Split at the last `:`, validate the stage id with the existing validator, group by stage in first-seen order, sort and deduplicate the indices. One stage becomes exactly today's `--owner-stage` form. The help text says when to use it: several stages failing for one cause.

**Wording.** `dispute_wording.rs` lists every owner and its indices.

**Traps.** `models/dispute.rs` is 388 lines: put new code in `dispute_criterion.rs`. `StageRequest` refuses unknown keys, so the field must exist on every hop. `amended_stage` keeps returning the first owner; `owners-verdict` handles the rest.

**Tests.** `--criterion up:1 --criterion b:0 --criterion up:0` gives `up [0,1]` and `b [0]`; a single stage equals the `--owner-stage` form; the flag with `--field acceptance` or beside `--criterion-index` is refused; the spool and the wire round-trip two owners; a one-owner request serialises without the new key.

**Contract files (never write):** `loom/src/stage_service/dispute_owners_contract_tests.rs`, `loom/src/orchestrator/adjudication/owners_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib cli::`, `... --lib fs::stage_request::` and `... --lib daemon::` pass.

# owners-admission: check every owner before a dispute is written

Read `common.md` beside this file first. `owners-model` has finished: `CriterionTarget::owners()` and `more_owners` exist.

**Owns:** `loom/src/stage_service/dispute.rs`, `loom/src/stage_service/dispute_owners.rs` (new), `loom/src/stage_service/mod.rs` (only its `mod` line), `loom/src/daemon/server/dispute_owner_tests.rs`.

1. Move `prepare` and `owner_list_len` from `dispute.rs` (394 lines) to `dispute_owners.rs`.
2. `prepare` sorts and deduplicates the indices of every owner and returns the length of every owner's list. Every owner is read before the stage lock is taken: `update_stage` holds the store lock, and loading another stage inside it would wait on itself.
3. `refusal` checks every owner with today's rules: the filing stage is integration-verify; the owner is another stage, completed and merged; the field is wiring or reachable; every index is in range. Also refuse the same stage named twice across owners. Keep today's message texts; a message about one owner names that owner. Nothing is written when any owner fails.
4. One filing spends one dispute, however many owners it names: `dispute_count` rises by one.

**Tests** (in `dispute_owner_tests.rs`, whose private `setup_owner` they reuse): two owners give one open dispute and a count of one; a bad index in the second owner writes no request and leaves the count at zero; a second owner that is not merged is refused by name; a duplicate stage is refused.

**Contract file (never write):** `loom/src/stage_service/dispute_owners_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib stage_service::` and `cargo test --manifest-path loom/Cargo.toml --lib daemon::server::` pass.

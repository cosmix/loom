# W1: bulk finding status route and readable imported titles

Read `doc/plans/briefs/planner-hosted-review/common.md` first (decision D4).

You are a codex unit. Run no git command that changes state and touch no `.loom/` path. Run only
the tests named below.

## Files you own

- `loom/src/plan_server/trace/status_route.rs`
- `loom/src/plan_server/trace/status_many_route.rs` (new)
- `loom/src/plan_server/trace/mod.rs` (module line and one route entry)
- `loom/src/plan_server/trace/status_tests.rs` (additions only)
- `loom/src/planning/findings/import.rs`
- `loom/src/planning/findings/import_tests.rs` (additions only)
- `loom/maintainability-baseline.txt` (lower your own rows only)

## 1. `POST /api/findings/status-many`

Read `status_route.rs` in full (110 lines) and the route table in `trace/mod.rs:55-95`.

- Body, `#[serde(deny_unknown_fields)]`: `{ feature: String, ids: Vec<String>, hash: String,
  status: FindingStatusView }`.
- Order of checks, each answering like the single route does:
  1. `is_feature_name(feature)`, else 400 `bad_request`.
  2. Hosted: `ctx.access().require(person, Target::Feature(..), Action::TriageFindings, false)`;
     solo: 404 when the feature does not exist. Copy the single route's block exactly; extract it
     into one shared function in `status_route.rs` that both routes call rather than duplicating.
  3. `ids` holds 1 to 200 entries, no duplicates, else 400 `bad_request` with a message naming the
     rule.
  4. `status_of(&body.status)` (reuse it).
  5. Read the ledger, compare `normalized_hash` with `hash`, answer the conflict exactly as
     `write_status` does.
  6. Apply `set_status` for each id in turn to the text read in step 5. The first id the ledger
     lacks answers 400 `bad_request` with `the ledger has no such finding: <id>` and nothing is
     written.
  7. One `save_document` of the final text with `opened_hash: &body.hash`, answered through
     `outcome_response`/`refusal_response`.
- Share the read, hash-check and save code with `write_status` through one helper that takes the
  text transform as a closure; the single route's behaviour and messages stay identical.
- Register the route in `trace/mod.rs` beside `/api/findings/status` with the same method, access
  kind and body type as that entry.
- Tests in `status_tests.rs`, following its helpers: two ids dismissed in one call with one reason;
  an unknown id among known ones writes nothing; duplicate ids refused; 201 ids refused; a stale
  hash answers a conflict.

## 2. Imported titles

`import.rs` (`append`, about lines 135-145) titles an imported entry with the first 80 bytes of its
text. Cut instead at the last word boundary at or before 80 characters (never inside a UTF-8
character) and append `…` when anything was cut. Add a test in `import_tests.rs` with a long
multi-byte text.

## Rules (loom-rust skill, quoted)

- No `unwrap`/`expect` outside tests; errors carry context.
- Functions at most 50 lines, files at most 400 lines.
- `cargo fmt` clean, `cargo clippy --all-targets -- -D warnings` clean.

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib plan_server::trace::
cargo test --manifest-path loom/Cargo.toml --lib planning::findings::
```

Write `report.md` beside your work: what changed, the test output summary, anything unresolved.

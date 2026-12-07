# C4: delete Review the feature, Address the findings and their skills (Rust and plugin)

Read `doc/plans/briefs/findings-rethink/common.md` first: D9 is your spec. Claude worker
(loom-software-engineer, sonnet): many small deletions with test updates across modules.

## Files you own

- `loom/src/planning/checklist/**`, `loom/src/planning/checklist.rs`
- `loom/src/planning/guidance/**` (delete `address.rs`, `address_tests.rs`; edit `opening.rs`,
  `start.rs`, `team.rs`, tests)
- `loom/src/plan_server/chat/team.rs`, `loom/src/plan_server/chat/tests_dispatch/{scopes,team}.rs`
- `loom/src/plan_server/features.rs` (offer mentions only)
- `loom/src/plan_server/wire/checklist.rs` (the two `OfferKind` arms; C2 owns its candidates field:
  edit only the offer mapping), `loom/src/plan_server/wire/checklist_tests.rs`,
  `loom/src/plan_server/wire/tests_schema.rs`
- `loom/src/plan_server/summaries/rebuilds/team/tests.rs`, `loom/src/plan_session/scope_tests_io.rs`
  (address-team mentions only)
- `loom/src/assets/mod.rs` (test list), `plan-plugin/skills/review/` and
  `plan-plugin/skills/address-findings/` (delete)
- `loom/tests/{review_feature_contracts,follow_ups_contracts,planning_checklist_contracts,planning_guidance_contracts}.rs`,
  `loom/tests/planning_checklist_contracts/features.rs`
- `README.md` line ~140 (the offer mention only)

## Where things are

- `checklist/offers.rs:68-71,133-134,171-172,321-335`; `checklist/tests.rs:150-153`.
- `guidance/opening.rs:119-120` skill mapping; `start.rs:68-72,214`; `team.rs:82-83`.
- Skill count tests: `guidance/tests.rs:77-96` (`count == 11`), `guidance/tests/drafting.rs:60-95`,
  `loom/tests/planning_guidance_contracts.rs:17-30` (`SKILLS: [&str; 11]`); `assets/mod.rs:58-72`.
  The sessions stage adds `findings` and `sort-findings` later; set the counts to the skills that
  exist after your deletion (9) and list them.
- `loom/tests/review_feature_contracts.rs` pins the review offer: delete the file (it is an earlier
  plan's contract; the operator retired the feature) and its `Cargo.toml` `[[test]]` entry if one
  exists.

## Required outcome

No `ReviewFeature`, `AddressFindings`, `review-feature`, `address-findings`, `review_feature` or
`address_findings` remains under `loom/src`, `loom/tests` or `plan-plugin`:

```bash
rg -n 'ReviewFeature|AddressFindings|review-feature|address-findings|review_feature|address_findings' loom/src loom/tests plan-plugin
```

prints nothing. The follow-up offer (`plan-follow-ups`) and its contracts keep passing.

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib planning::checklist
cargo test --manifest-path loom/Cargo.toml --lib planning::guidance
cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::
cargo test --manifest-path loom/Cargo.toml --test follow_ups_contracts --test planning_checklist_contracts --test planning_guidance_contracts
```

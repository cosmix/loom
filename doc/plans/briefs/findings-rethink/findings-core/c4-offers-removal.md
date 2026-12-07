# C4: delete Review the feature, Address the findings and their skills (Rust and plugin)

Read `doc/plans/briefs/findings-rethink/common.md` first: D9 is your spec. Claude worker
(loom-software-engineer, sonnet): many small deletions with test updates across modules. Line
numbers below are from the tree before this plan; locate each site with `rg`, never by line.

## Files you own

- `loom/src/planning/checklist/**`, `loom/src/planning/checklist.rs`
- `loom/src/planning/guidance/**` (delete `address.rs`, `address_tests.rs`; edit `opening.rs`,
  `start.rs`, `team.rs`, tests)
- `loom/src/plan_server/chat/team.rs`, `loom/src/plan_server/chat/tests_dispatch/**`
- `loom/src/plan_server/features.rs` (offer mentions only)
- `loom/src/plan_server/wire/checklist.rs` (the two `OfferKind` arms; C2 owns its candidates
  field: edit only the offer mapping), `loom/src/plan_server/wire/checklist_tests.rs`,
  `loom/src/plan_server/wire/tests_schema.rs`, `loom/src/plan_server/wire/team.rs` (the address
  run's doc comment and view, ~12)
- `loom/src/plan_session/scope.rs` (`TeamRun::Address`, ~63-69, and `SessionScope::address`,
  ~113-130, both deleted; `chat/team.rs` ~144 matches on the variant),
  `loom/src/plan_session/scope_tests_io.rs`, `loom/src/plan_server/summaries/rebuilds/team/tests.rs`
  (address-team mentions only)
- `loom/src/assets/mod.rs` (test list), `plan-plugin/skills/review/` and
  `plan-plugin/skills/address-findings/` (delete)
- `plan-plugin/skills/metaplan/SKILL.md`: only the paragraph near line 127-130 that ends "or an
  address session (`loom-plan:address-findings`)"; rewrite its last sentence to "a finding's
  `Status:` changes only on the Findings page or through `loom plan findings set`". W3 (sessions
  stage) rewrites the rest of that skill later.
- `loom/tests/{review_feature_contracts,follow_ups_contracts,planning_checklist_contracts,planning_guidance_contracts}.rs`,
  `loom/tests/planning_checklist_contracts/**`
- `README.md` line ~140 (the offer mention only)

## Where things are

- `checklist/offers.rs:68-71,133-134,171-172,321-335`; `checklist/tests.rs:150-153`.
- `guidance/opening.rs:119-120` skill mapping; `start.rs:68-72,214`; `team.rs:82-83`.
- Skill count tests: `guidance/tests.rs:77-96` (`count == 11`; the review skill assertion ~377 is
  deleted), `guidance/tests/drafting.rs:60-95`, `loom/tests/planning_guidance_contracts.rs:17-30`
  (`SKILLS: [&str; 11]`); `assets/mod.rs:58-72`. The sessions stage adds `findings` and
  `sort-findings` later; set the counts to the skills that exist after your deletion (9) and list
  them.
- `loom/tests/review_feature_contracts.rs` pins the review offer: delete the file (an earlier
  plan's contract; the operator retired the feature). `loom/Cargo.toml` has no `[[test]]` entry
  for it (integration tests are discovered), so the manifest needs no change.

## Required outcome

No `ReviewFeature`, `AddressFindings`, `review-feature`, `address-findings`, `review_feature`,
`address_findings`, `TeamRun::Address` or `SessionScope::address` remains under `loom/src`,
`loom/tests` or `plan-plugin`:

```bash
rg -n 'ReviewFeature|AddressFindings|review-feature|address-findings|review_feature|address_findings|TeamRun::Address|SessionScope::address' loom/src loom/tests plan-plugin
```

prints nothing (C1 neutralises the two sample strings in `planning/findings/same_tests.rs`). The
follow-up offer (`plan-follow-ups`) and its contracts keep passing.

## Verify

While C1 to C3 are still working, verify with

```bash
cargo check --manifest-path loom/Cargo.toml --lib --tests --message-format short 2>&1 | rg 'src/(planning/(checklist|guidance)|plan_server/(chat|features|wire/(checklist|team|tests_schema))|plan_session/scope)'
```

and aim for zero errors in your own files. The main agent runs these after the wave:

```bash
cargo test --manifest-path loom/Cargo.toml --lib planning::checklist
cargo test --manifest-path loom/Cargo.toml --lib planning::guidance
cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::
cargo test --manifest-path loom/Cargo.toml --test follow_ups_contracts --test planning_checklist_contracts --test planning_guidance_contracts
```

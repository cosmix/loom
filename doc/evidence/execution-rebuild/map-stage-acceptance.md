# What a stage lists as acceptance, in doctrine and in practice

Question: which commands end up in a stage's acceptance criteria, and what does the plan-writing doctrine tell an author to put there, for a project in any language? Read from the tree at 561e89f03 on 2026-12-20 by a read-only agent. The sample is two plans of this repository.

## 1. Doctrine (`skills/loom-plan-writer/`)

(a) What a standard stage lists as acceptance:

- `SKILL.md:276`: every `standard` and `integration-verify` stage "MUST define `acceptance` OR at least ONE goal-backward check".
- `SKILL.md:303`: "A standard stage's acceptance proves its own code (`cargo test --lib <module>::`, `--test <target>`, a name filter), plus build and lint".
- `references/verification-rules.md:13`: "Acceptance then carries the build, the lint and the stage's filtered tests."
- `references/verification-rules.md:15`: acceptance "must include every repo-wide gate (lint, typecheck, the tests covering its files, build/bundle budget)". The same line says "Copy the repo's FULL canonical gate VERBATIM — read the real scripts (`package.json` / Makefile / cargo aliases)", and lists "the stage's filtered tests (the unfiltered run belongs to integration-verify, rule 6 below), build."

(b) Which stage runs the whole suite:

- `references/verification-rules.md:56`, rule 6: "The full suite runs once, in integration-verify."
- `SKILL.md:139`: integration-verify does "full build and test with ZERO tolerance"; in a `version: 2` plan "its acceptance lists the full test command".
- `references/bookend-stages.md:5`: the integration-verify summary says "the full suite passes".

(c) Wording that limits a stage's test command to its own code:

- `verification-rules.md:56-61`: "A standard stage's acceptance proves the code that stage wrote: `cargo test --lib <module>::`, `cargo test --test <target>`, or a name filter over its own tests, plus the build and lint lines. Do not put `cargo test --all-targets` (or an unfiltered `cargo test` or `cargo nextest run`) on every stage".
- `references/codex-implementers.md:31`: checks it can run are "The tests for the code it wrote and its module ... never the whole suite".
- `SKILL.md:241`: each stage "costs ... a FULL re-run of the acceptance gate. Default to ONE stage".
- Counter-wording at `verification-rules.md:15`: "Scoped subsets (`eslint src/foo`, a single-config `tsc --noEmit`, ...) under-cover the stage's own files".
- Language: the rule 6 and `SKILL.md:303` examples are cargo-only. `verification-rules.md:15` is language-neutral.

## 2. Validation code (`loom/src/plan/schema/validation_suite.rs`)

- `classify` at `:40-66` takes the first runner invocation the adapters recognise. It returns no run for `--no-run`, and marks a run not full for Rust when it is package-scoped (`-p`, `--package`; `scopes_package` at `:68`).
- Whole suite = `adapter.is_full_run(argv)` true, after skipping `--skip` pairs (`without_skips`, `:75`), and not package-scoped. Runners: the 23 adapters in `loom/src/testrun/adapters/`.
- `is_full_suite_run` (`:91`) is `#[cfg(test)]`. The production path is `warn_full_suite_outside_integration_verify` (`:254`), called from `loom/src/plan/schema/validation/preflight_stage.rs:75`, inside `warn_ungrantable_acceptance` (`preflight_stage.rs:56`), reached from `push_stage_warnings` (`preflight_stage.rs:10,17`).
- Outside integration-verify it pushes a warning, not a failure (`validation_suite.rs:270-273`: "runs the whole test suite (...) ... leave the unfiltered suite to the integration-verify stage"). `SKILL.md:102` says `loom plan verify --strict` "fails on warnings too".
- In integration-verify it warns on a filtered run that a full run of the same runner subsumes (`warn_subsumed_filtered_runs`, `validation_suite.rs:284`).
- Separately, `loom/src/commands/plan/verify/dry_run_breadth.rs:103,135` computes a `full` flag through `is_whole_suite`, used in the dry-run report.

## 3. Per-language guidance

- Language skills with a `## Loom Test Runner Adapter` section: cpp `skills/loom-cpp/SKILL.md:292`; scala `loom-scala:273`; java `loom-java:254`; elixir `loom-elixir:247`; javascript `loom-javascript:350`; c `loom-c:360`; csharp `loom-csharp:295`; ruby `loom-ruby:303`; kotlin `loom-kotlin:284`; python `loom-python:275`; dart `loom-dart:325`; golang `loom-golang:291`; typescript `loom-typescript:308`; rust `loom-rust:384`; swift `loom-swift:348`; php `loom-php:315`.
- Catalog table: `skills/loom-skills/SKILL.md:60-118`. The loader reads the skill catalog from a user-level directory outside this repo (`loom-skills/SKILL.md:21`).
- Code adapters' `language()` values: java, elixir, javascript, dart, python, csharp, php, swift, ruby, rust, scala, go, cpp (13 languages, 23 adapters). Example: `testrun/adapters/gradle.rs:75` returns `java`; `ctest.rs:55` returns `cpp`. Kotlin has a skill but no adapter of its own.
- Lint/format guidance per language: only `skills/loom-rust/SKILL.md:379` says clippy must run with `--all-targets --all-features`. A search for the common lint and format tools found no comparable line in the other language skills. Per-language lint catalog: not found.
- The doctrine routes to the language skill via `loom project detect` (`SKILL.md:92`).

## 4. Sample

- Plans: `doc/plans/IN_PROGRESS-PLAN-agy-support.md` (YAML). The three newest archive files are `REVIEW-PLAN-codex-accounting.md`, `DONE-PLAN-codex-accounting.md` and `REVIEW-PLAN-pressure-fallback-and-plan-stats.md`. Both REVIEW files are prose with no stage YAML, so the YAML sample is two plans, ten stages.
- agy-support (standard): `agy-boundary` (:818) 16 commands, 3 lint/format, 13 scoped. `agy-worker-lane` (:1520) 34: 3 lint, 27 scoped, 4 build. `agy-lane-guidance` (:2178) 12: 2 lint, 5 scoped, 5 other (`rg -qF` presence checks). `agy-reviewer-backends` (:2489) 28: 3 lint, 24 scoped, 1 build. `agy-quota` (:3074) 21: 3 lint, 12 scoped, 1 build, 5 other. `agy-accounting` (:3605) 27: 3 lint, 15 scoped, 8 other, 1 build.
- agy-support integration-verify (:4182) 13: 1 whole suite (`cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast`, line 4355), 3 lint, 1 build, 8 other. `knowledge-distill` (:4425) 9 other.
- codex-accounting (standard, :206): 23 commands: 5 lint, 14 scoped, 4 other.
- codex-accounting integration-verify (:517): 7 commands: 1 whole suite (line 561), 2 lint, 1 build, 3 other. `knowledge-distill` (:596): 2 other.
- Example scoped commands: `cargo test --manifest-path loom/Cargo.toml --lib agy::` (agy-support :1158); `cd web && bun run test src/lib/tokens.test.ts ...` (codex-accounting, a file list).
- The counts above are complete.

## 5. Counts

- Standard stages in the sample: 7 (6 in agy-support, 1 in codex-accounting). Standard stages running a whole-suite command: 0.
- Integration-verify stages in the sample: 2. Running a whole-suite command: 2 of 2 (lines 4355 and 561), each `cargo test --all-targets --no-fail-fast`.
- Caveat: the sample is small (two YAML plans).

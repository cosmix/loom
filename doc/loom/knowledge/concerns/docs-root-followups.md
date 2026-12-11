# Docs Root Followups

> Docs root: default-root callers, test gaps, symlink nits

## Docs Root Follow-Ups

Open items after the docs-root plan ([Docs Root](../architecture/docs-root.md)). None changes behaviour for a project on `doc/`.

- **Validation-only callers pass the default root.** `sandbox/config/preflight.rs` (`resolve_spawn_policy`, `sandbox_policy_refusals`), `preflight/unix_sockets.rs` and `init/plan_setup.rs` merge the sandbox policy with `DocsRoot::default()`; the output reaches only `validate_config` and `warn_missing_grants`, and the capsule merges with the resolved root. Passing the resolved root would keep the validated grant identical to the launched one.
- **`Offer`'s `Serialize` emits `target` under `DocsRoot::default()`** (`planning/checklist/offers.rs`). No production path serializes an `Offer` or `Checklist` (the wire uses `OfferView`); a future one would leak `doc/` for a project on another root.
- **The plan-session write check resolves the root twice** (`plan_session/guard/mod.rs`, then `LockedSet::scan` through `discover`); `classify_write` uses the second. Pass one resolution through.
- **`under_knowledge_dir` duplicates `names_knowledge_dir`'s component scan** (`hooks/guard/discipline/read_discipline/paths.rs`, `fs/docs_root.rs`) and classes `vendor/loom/knowledge/*.md` as tier-1. Share one helper and consider matching `LOOM_DOCS_ROOT` first.
- **`FileSnapshot` follows symlinks** (`commands/docs/snapshot.rs`: `take` uses `std::fs::metadata`, `restore` uses `std::fs::write`), while the move refuses symlinked inputs elsewhere (`transaction.rs` `read_regular`). An lstat refusal would make `.claude/settings.local.json` follow the same rule.
- **Test gaps** (suggested in review, not written): an invalid user-tier `docs.root` (`redirect_user_config` with `root = "../x"`), and a tree candidate with a real `docs/loom` and symlinked `docs/loom/knowledge` beside a real `doc/` tree (expect `doc` / `Tree`, not `Conflict`).
- **Duplicated style string.** The `settings-note` utility classes (`m-0 text-[11px] text-(--tone-warning)`) appear in `web/src/components/settings-cards.tsx` and `settings-lanes.tsx`; a `.settings-note` rule beside `.settings-help` in `settings.css` would hold one definition.
- **`loom check --static` fails `test-integrity` inside a stage sandbox** (no orchestrator socket answers), and `loom stage review status` cannot fingerprint there; the host-job `loom check` and stage finish run both. Dispute it as environment-only rather than chasing it.

Proposed check: a `loom plan verify` lint that flags a plan whose stages add an integration target spawning `CARGO_BIN_EXE_loom` without listing it in `SANCTIONED_SPAWNERS` (`loom/tests/integration/binary_spawn_guard.rs`), the failure class in [Docs Root Delivery](../mistakes/docs-root-delivery.md).

## Binary Spawn Guard Keeps Failing Late

A new test that spawns `CARGO_BIN_EXE_loom` directly, outside the file's scrubbing helper, passes a stage that runs only targeted tests and fails `binary_spawn_guard` in the full suite. The pressure-fallback plan hit it again (`support::loom_command` is the helper there). The `loom plan verify` lint proposed above would catch it; running `cargo test --test integration binary_spawn_guard` in any stage that adds an integration test is the cheaper gate.

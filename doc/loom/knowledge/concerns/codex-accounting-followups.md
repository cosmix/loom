# Codex Accounting Followups

> Proposals

## Proposed Checks From the Codex Accounting Plan

- **Criterion that fails for a usage error.** `loom plan verify` accepts a criterion that fails at the base commit as expected, which hides one that can never pass: a CLI rejection probe missing an argument the parser requires exits 2 before the code under test. Proposed: flag a criterion whose baseline run ends in an argument-parser usage error ([earlier instance](../mistakes/verification-harness.md)).
- **Old literals in sibling tests.** A changed displayed value left two tests outside every worker's file list pinning the old one. Proposed: the plan-writer skill and `loom plan verify` ask a stage that changes a shown value to search test files for the old literal before writing ownership rows ([earlier instance](../mistakes/planner-hosted-review-delivery.md)).
- **Web build output.** `bun run build` in `web/` prints Vite's over-500 kB chunk warning and rolldown's `MODULE_LEVEL_DIRECTIVE` for `react-compiler-runtime`, and it rewrites the tracked `web/dist`, so a build criterion changes the worktree during `loom check`.

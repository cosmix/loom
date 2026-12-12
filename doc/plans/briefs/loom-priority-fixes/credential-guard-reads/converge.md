# Brief: converge

Stage `credential-guard-reads` of `doc/plans/PLAN-loom-priority-fixes.md` (read the design items and the INVARIANTS
line in `doc/plans/briefs/loom-priority-fixes/credential-guard-reads/stage.md` first). You are a
`loom-software-engineer`: the Codex unit `guard-core` wrote the hook change and the new test cases, and you prove
them by running the scripts and iterating, on Bash 3.2 and BSD tools, which Codex does not do.

## Files you own (write)

- `loom-hooks/tests/credential-guard-tokens.sh`, `loom-hooks/tests/credential-guard-dotdot.sh` (regression scripts:
  change the bare `mktemp -d` line to `mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"` in both; otherwise edit
  only when a case needs a payload change, such as a `cwd` field).
- After `guard-core` returns, its four files pass to you: `loom-hooks/credential-guard.sh`,
  `loom-hooks/tests/credential-guard-deny-read.sh`, `loom-hooks/tests/credential-guard-terminal-history.sh`,
  `loom-hooks/tests/credential-guard-session-policy.sh`. Edit them only to make a failing script or contract pass,
  and keep the design: never weaken a case to make it pass.

## Read-only

- Frozen contracts `loom/tests/credential_guard_read_contracts.rs` (never edit).
- `loom-hooks/_common.sh`, `loom-hooks/_bounded.sh`, `loom/tests/hook_payload_guard_contracts.rs`.
- `README.md`: not in this stage's `files:`. The README sentence of the stage design goes to `knowledge-distill`;
  do not edit it.

## Interfaces pinned

Exit 0 allows, exit 2 blocks; banner first lines `LOOM: BLOCKED - Credential path is closed to file tools` and
`LOOM: BLOCKED - This search would walk into the state root`. Shell names `PAYLOAD_CWD`, `SEARCH_BASE`,
`expand_deny_entry`, `glob_names_secret`, `filtered_search` stay.

## Steps

1. Read the diff `guard-core` left (`git diff -- loom-hooks/`) against design items 1 to 5 of `stage.md`. A missing
   item is a finding to report, and you implement it.
2. Run the check commands below in order. For each failure, decide whether the hook or the case is wrong by the
   INVARIANTS line, fix it, and rerun that script.
3. Temp directories: every script you touch creates them with `mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"`;
   a bare `mktemp -d` ignores `TMPDIR` on macOS.
4. Run `shellcheck` and `shfmt -d` on the files you changed if they are installed; fix findings in changed lines.
5. Memory: `loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction:
   ..."` for each false knowledge claim you confirm (candidates in the stage design: `concerns/sandbox-and-confinement-gaps.md`
   and `architecture/execution-containment.md` "Sandbox-List vs Permission-Rule Path Syntax"); a mistake note when
   a fix fails once. Never write a knowledge file or Claude Code auto-memory.

## Traps

- `set -euo pipefail` in the hook: a failing command outside an `if` exits 1, a silent allow in Claude Code.
- `doc/loom/knowledge/mistakes/hooks-shell-portability.md` lists the BSD and Bash 3.2 differences that broke hooks
  before: read it once.
- macOS `/var` against `/private/var`: compare canonical forms only.

## Check commands

```bash
bash loom-hooks/tests/credential-guard-deny-read.sh
bash loom-hooks/tests/credential-guard-session-policy.sh
bash loom-hooks/tests/credential-guard-terminal-history.sh
bash loom-hooks/tests/credential-guard-tokens.sh
bash loom-hooks/tests/credential-guard-dotdot.sh
bash scripts/check-hook-syntax.sh
cargo test --manifest-path loom/Cargo.toml --test credential_guard_read_contracts --test hook_payload_guard_contracts
```

Never run `loom-hooks/tests/run-all.sh` and never the whole cargo suite.

## Report

Files changed; each command's result; every defect you found in the unit's code and the fix; stale knowledge
recorded; anything unresolved.

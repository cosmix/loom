Read doc/plans/briefs/tail-and-shape/common.md first (section "Stage `gate-results`" and the rules of the plan).

# gate-results / r6-ledger-deletion

Lane: agy helium (gemini-helium), effort high. You write the first implementation; a Claude worker fixes any failing test or finding afterwards. All six workers of this stage start together. Every decision is settled below; a file the list does not name is not yours.

Statements about the repository in this brief were read at eb75f61ec. Where your tree differs, the file and symbol names win over any description here; report the difference.

## Problem

Decision G-R8: the kept-pass ledger is deleted, because the record of results (r1, r3) replaces it. The ledger's files share no line with the record's code, so you delete them whole while r3 removes the ledger's callers and its module declarations from the files r3 owns. Deleting first lets r2 and r4 see the crate stop naming the ledger.

## Files you own

Delete these whole (line counts at eb75f61ec in parentheses):

- loom/src/host_verify/kept.rs (358)
- loom/src/host_verify/kept/tests.rs (398)
- loom/src/host_verify/child_kept.rs (400)
- loom/src/host_verify/child_kept_tests.rs (293)
- loom/src/host_verify/store/kept.rs (41)
- loom/src/host_verify/tests_kept.rs (666)
- loom/src/host_verify/tests_kept_vouched.rs (439)
- loom/src/host_verify/kept_contract_tests.rs (297)
- loom/src/host_verify/kept_reuse_contract_tests.rs (126)
- loom/tests/kept_ledger_contracts.rs (238)

Never edited, whatever the compiler says: loom/src/host_verify/mod.rs, store.rs, child.rs, child_complete.rs and child_progress.rs (r3 removes their uses of the ledger and the lines `mod child_kept;`, `pub mod kept;`, the test module lines and `mod kept;` in store.rs), loom/src/host_verify/tests_child_reuse.rs (r3 deletes its one test of the stored kept pass, `a_resolvers_check_stores_no_kept_pass`, and rewrites its cached-pass tests), loom/src/host_verify/verdict_reuse.rs and submit_coverage.rs (other stages), everything under loom/src/testrun (r2) and under loom/src/verify (r4).

## Settled decisions this brief rests on

- G-R8: the ledger (`kept.rs`, `child_kept.rs`, `store/kept.rs`), the tests that pin it and its two contract files are deleted. The tests are not rewritten: the record's behaviour has its own contracts (`results_contract_tests.rs`, frozen by the contract session) and r3's tests.
- The deletions are expected test-integrity events (TI-decl-rust and TI-assert-rust); the stage's INTEGRITY paragraph names every one of these files.

## Steps, in order

1. Before deleting, search for what still names each symbol of the ledger outside the ten files and outside r3's files: `rg -n 'child_kept|kept::|store::kept|load_kept|save_kept|remove_kept|record_check_passes|KeptPasses|tests_kept|kept_contract_tests|kept_reuse_contract_tests' loom/src loom/tests`. Expected hits outside the ten files: r3's files (mod.rs, store.rs, child.rs, child_complete.rs), tests_child_reuse.rs (r3's), the doc comment in verdict_reuse.rs (another stage's), and the adapter test closed_tests.rs (r2's). Report any other hit and do not edit it.
2. Delete the ten files.
3. Read the report of step 1 again against the tree and list every remaining hit by file in your report.

## Check before reporting

```bash
rg -n -l 'child_kept|tests_kept|kept_contract_tests|kept_reuse_contract_tests|kept_ledger_contracts|load_kept' loom/src loom/tests
```

The crate does not compile until r3 has removed its uses of the ledger, so run no build or test: the main agent compiles once all six workers return. The command lists only r3's files (tests_child_reuse.rs among them), verdict_reuse.rs and closed_tests.rs until r3 returns.

## Traps

- Deleting a test file leaves its `mod` line in mod.rs; that line is r3's to remove. Do not edit mod.rs to make a check pass.
- `a_resolvers_check_stores_no_kept_pass` in tests_child_reuse.rs names the ledger; that file is r3's, and r3 deletes the test. Do not edit it.
- Run no git command. The main agent stages the deletions.

## Report

Files deleted and the one file edited, with line counts; the output of the search of step 1 and what each remaining hit is; anything left undone.

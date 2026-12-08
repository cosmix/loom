# Planner Findings Followups

> Open items on the findings sort, ledger, chat opening and page

## Sort and ledger

- A sort that ends during shutdown or after a failed start can leave its result directory until the next install sweep (`findings_sort/spawner.rs`); remove it on the `Err` path if tidiness matters. `install.rs` sweeps after publishing the queue, so a request in that gap could start a sort whose directory the sweep removes: sweep first.
- The shutdown hook registration in `install.rs` has no test; only `SortQueue::shutdown` does.
- A trace GET that starts a sort renders the sort brief (ledger and every plan of the feature) on the request thread under the queue lock. The batch hash and the brief come from two ledger reads on that thread.
- Every ledger write is a plans-directory change that re-runs the past-run import over every run review of the feature; it adds nothing and its cost grows with the reviews.
- A citation longer than the cap gives a status line over 200 characters (`text.rs` `closure()` never cuts one), from the sort or a CLI reason ending in a long `(...)`. Bound the citation at apply, or require CLI reasons to fit.
- The config help for `plan.findings_sort` says `manual` sorts "only when asked" (`user_config/keys.rs`), while a plan turning Done still starts a recheck under `manual`.
- `apply.rs` documents recheck-held entries as recording nothing, while their `Note:` is still written or cleared.
- `import_run_review` fails when the generated review is not `REVIEW-PLAN-*.md` (a config without `plan_id`, which `loom init` never writes). `import_review` is used only by tests.
- `scope::TeamRun` has the single variant `Draft`.

## Chat opening

- `FULL_ENTRIES` (40) entries with 1,500-byte text and `Where:` values, plus a chip quote, can pass `MAX_DELIVERED_BYTES` on the solo path (`opening/findings.rs`); give the opening a total budget.
- The browser reserves 9,000 bytes per findings chip whatever it holds, so a message with 11 or more chips is refused although the server might accept it (`chat/message-problem.ts`).

## Findings page and tests

- `run-leftovers.ts` `newestRun` takes ledger order for run order; the past-run import appends in slug order, so a back-filled ledger can name the wrong run.
- With nothing open and nothing planned the page opens on an empty Planned tile; choosing the first tile with a count would avoid it (`ui/DESIGN.md` changes with it).
- A row repeats the importance word its group head shows.
- The real-sandbox probes in `tests/plan_session_confinement/findings.rs` return early where the sandbox is unavailable, so the lock-directory grant and the hosted refusal go unexercised there.
- No test interleaves a findings route with a sort apply while the ledger is open live beyond the disk-hash refusal (`trace/status_hosted_tests.rs`).

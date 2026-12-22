Read `doc/plans/briefs/compiled-plans/common.md` in full before this file.

# The old-form fixture `loom/tests/fixtures/old-form-plan/`

Stage `units-verify`, worker `w3-tier-tests`, decision V6. The fixture is a small project directory that holds one `version: 2` plan written before units existed, with its five briefs. Two readers use it: the contract `old-form-plan-names-the-conversion` (it verifies the plan text and reads the error for a stage without units), and one session of `integration-verify`, which copies the directory out of the repository and converts the plan by the plan-writer skill's reference.

The project is not this repository and is not Rust: a Python stage `store`, a TypeScript stage `web` and a Go stage `export`. Its plans live under `plans/`, a documentation root a project may choose.

What the three standard stages are for:

| Stage | Worker table | Order in the text | What a conversion must do |
| --- | --- | --- | --- |
| `store` | three rows; `W1` repeats in stage `web` | the description puts W3 after W2; the brief of W2 puts W2 after W1 | write three units with ids unique in the plan and both `after` entries |
| `web` | two rows | none anywhere | ask; with nobody to ask, leave the stage without units |
| `export` | none | none | propose units and ask; with nobody to ask, write nothing |

Write the six files below under `loom/tests/fixtures/old-form-plan/`, each at the relative path its heading gives, with the content of its fence, byte for byte, ending in one newline. Change no row of a table and no sentence about order: the expected conversion is read from them. The fixture holds no personal data and no absolute path.

The plan text was verified on 2026-12-22 with the installed loom at d1f0d20c6, outside a repository: 0 errors, 0 warnings under `--strict`. At the stage base it must draw the three errors of decision V6 and nothing else. If the worktree's build reports any other error or a structural warning on it (a key an earlier plan of the program made mandatory, a rule on bookend stages), fix that in the plan text outside the two tables and the order sentence, and say in your report what you changed.

## File `<fixture>/plans/PLAN-orders.md`

````markdown
# PLAN: Orders (old form)

A `version: 2` plan written before units existed. Two standard stages name their workers
in a table inside the description and a third names none. The project is a Python service
with a TypeScript front end and a Go exporter. It is the fixture for the conversion that
the plan-writer skill describes: `loom plan verify` must refuse it for its missing units
and for nothing else.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  stages:
    - id: knowledge-bootstrap
      name: "Knowledge bootstrap"
      summary: "Re-verifies the knowledge the later stages are briefed from."
      stage_type: knowledge
      working_dir: "."
      dependencies: []
      description: "Re-verify the knowledge topics the later stages are briefed from."
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"

    - id: store
      name: "Order store"
      summary: "Loads two order lists and merges them by order id."
      stage_type: standard
      working_dir: "."
      dependencies: ["knowledge-bootstrap"]
      description: |
        Load order lists and merge two of them by order id.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | Loader | haiku | src/store/load.py | src/store/model.py (read-only) | plans/briefs/orders/store-load.md |
        | W2 | Merge of two order lists | sonnet (why: the merge order of two writers is undecided) | src/store/merge.py | the loader of W1 | plans/briefs/orders/store-merge.md |
        | W3 | Merge cases | haiku | tests/store/test_merge_cases.py | the merge of W2 | plans/briefs/orders/store-tests.md |

        W3 starts after W2 returns.
      files:
        - "src/store/load.py"
        - "src/store/merge.py"
        - "tests/store/test_merge_cases.py"
        - "tests/store/test_merge.py"
      contracts:
        - id: merges-two-order-lists
          file: "tests/store/test_merge.py"
          test: "test_merges_two_order_lists"
          runner: pytest
          scenario: "two order lists that share one order id are merged"
          rejects: "a merge that keeps both copies of the shared order"
      acceptance:
        - "pytest tests/store"

    - id: web
      name: "Cart page"
      summary: "Shows the cart with its total."
      stage_type: standard
      implementers: ["claude", "codex"]
      working_dir: "."
      dependencies: ["knowledge-bootstrap"]
      description: |
        Compute the cart total and show it.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | Cart total | codex terra | web/src/cart/total.ts | web/src/cart/types.ts (read-only) | plans/briefs/orders/web-total.md |
        | W2 | Cart view | haiku | web/src/cart/view.ts | web/src/cart/types.ts (read-only) | plans/briefs/orders/web-view.md |
      files:
        - "web/src/cart/total.ts"
        - "web/src/cart/view.ts"
        - "web/src/cart/total.test.ts"
      contracts:
        - id: totals-a-cart
          file: "web/src/cart/total.test.ts"
          test: "totals a cart of two lines"
          runner: bun-test
          scenario: "a cart of two lines with quantities is totalled"
          rejects: "a total that ignores the quantity of a line"
      acceptance:
        - "bun test web/src/cart"

    - id: export
      name: "CSV export"
      summary: "Writes the orders of a day as CSV."
      stage_type: standard
      working_dir: "."
      dependencies: ["knowledge-bootstrap"]
      description: |
        Write the CSV writer in export/csv.go and the command in cmd/export/main.go that calls it.
      files:
        - "export/csv.go"
        - "export/csv_test.go"
        - "cmd/export/main.go"
      contracts:
        - id: writes-a-header-row
          file: "export/csv_test.go"
          test: "TestWritesAHeaderRow"
          runner: go-test
          scenario: "the orders of one day are written as CSV"
          rejects: "an export without the header row"
      acceptance:
        - "go test ./export/..."

    - id: integration-verify
      name: "Integration verification"
      summary: "Runs the three suites on the merged tree."
      stage_type: integration-verify
      working_dir: "."
      dependencies: ["store", "web", "export"]
      description: "Verify the merged tree."
      acceptance:
        - "pytest"
        - "bun test"
        - "go test ./..."

    - id: knowledge-distill
      name: "Knowledge distillation"
      summary: "Curates what the stages recorded into knowledge."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: "Curate the stage memories into knowledge."
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
```

<!-- END loom METADATA -->
````

## File `<fixture>/plans/briefs/orders/store-load.md`

````markdown
# W1: the loader

Write `load_orders(path)` in `src/store/load.py`: it reads one order list from a JSON file and returns the orders as `Order` values of `src/store/model.py`. You start with the stage.
````

## File `<fixture>/plans/briefs/orders/store-merge.md`

````markdown
# W2: the merge

Write `merge_orders(left, right)` in `src/store/merge.py`: two order lists become one, and an order id both lists hold appears once. Which of the two copies wins is not decided: settle it and say why in your report.

Start after W1 returns: you call its loader in your own checks.
````

## File `<fixture>/plans/briefs/orders/store-tests.md`

````markdown
# W3: the merge cases

Write the cases of `tests/store/test_merge_cases.py` over the merge W2 wrote: two empty lists, one shared order id, no shared order id.
````

## File `<fixture>/plans/briefs/orders/web-total.md`

````markdown
# W1: the cart total

Write `cartTotal(lines)` in `web/src/cart/total.ts`: the sum of price times quantity over the lines of a cart, with the types of `web/src/cart/types.ts`.
````

## File `<fixture>/plans/briefs/orders/web-view.md`

````markdown
# W2: the cart view

Write the cart view in `web/src/cart/view.ts`: one row per line of the cart and a last row with the total.
````

`<fixture>` stands for the directory `loom/tests/fixtures/old-form-plan`.

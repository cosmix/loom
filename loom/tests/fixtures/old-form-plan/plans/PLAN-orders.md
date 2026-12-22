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

# origin-examples: stop teaching an origin that fails

Read `common.md` beside this file first. Text only.

**Owns:** `skills/loom-plan-writer/references/v2-contracts.md`, `skills/loom-plan-writer/references/plan-template.md`, `skills/loom-wiring-test/SKILL.md`.

1. In every YAML example of a `reachable` entry in the three files, replace `from: main` with `from: dispatch`, keeping indentation, and align trailing comments. In `v2-contracts.md` the comment on that line becomes `# the highest caller loom map --impact <a sibling> lists`.
2. In `v2-contracts.md` section 4, after the sentence that tells the author to run `loom map --impact <unit>` on a sibling, add: "Take `from` from that list. A handler stored as a function pointer, a call through a trait object or an interface, and dispatch by string are dead ends for the walk. `loom plan verify` warns when an existing origin leads nowhere near the files the stage may write."
3. In `skills/loom-wiring-test/SKILL.md`, where the text around the example says the origin is the program's entry point, say it is the highest caller the graph lists for a sibling wired the same way.

Change nothing else. `rg -n "from: main" skills` must find nothing afterwards.

**Done:** `cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts` passes.

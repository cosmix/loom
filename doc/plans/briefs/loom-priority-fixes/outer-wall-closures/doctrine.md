# Brief: doctrine

> README hand-over: `README.md` is not in this stage's `files:`. Do not edit it. Where this brief names a README sentence, put the old and new text in your report instead; the plan's `knowledge-distill` stage applies every README sentence once all stages have merged.

Stage `outer-wall-closures`, plan `PLAN-loom-priority-fixes`. You are a Codex worker (terra). The stage changes who may write the knowledge directory and which tools a session capsule denies; four doctrine surfaces now state something false. Every sentence is given below. No compile dependency: you start with the other wave rows.

## Rules you must follow (you cannot open CLAUDE.md or any skill)

- Do not run `git` in any form, do not run `loom`, do not touch `.loom/`. Finish inside 1500 seconds.
- Touch only the files under "Files you own". Plain declarative prose, no emoji, no mention of an AI system. Every fenced block in markdown names a language. Do not rewrap or reformat text you do not change (the README and SKILL.md hold very long lines: use exact-string edits).
- Run no builds and no tests. The only command you run is `rg` to confirm leftovers.

## Files you own (write)

- `skills/loom-plan-writer/SKILL.md`
- `skills/loom-plan-writer/references/sandbox.md`
- `README.md`
- `loom/src/models/stage/kinds.rs` (a doc comment only)

## What is true after the stage

Only `knowledge` and `knowledge-distill` stage sessions and merge sessions are granted writes to `doc/loom/knowledge/**`. Every other session (`standard`, `integration-verify`, and every adjudication or contract session) has the directory denied in the OS sandbox (`denyWrite`) and as an `Edit(<dir>/**)` permission rule, and completion rejects a `standard` or `integration-verify` stage whose diff touches it. No file guard enforces this: `worktree-file-guard.sh` never mentions knowledge. Every session capsule sets `permissions.disableBypassPermissionsMode` to `disable`, and denies `WebFetch` and `WebSearch` unless the plan lists them in `sandbox.network.web_tools`: entries `WebSearch` or `WebFetch(domain:<host>)` (lower-case DNS name or `*.<name>`), each `WebFetch` host inside the same `network` section's `allowed_domains` or `additional_domains` (`loom plan verify` rejects any other entry). While at least one host is opted in the bare `WebFetch` deny is gone, so an unlisted host is decided by the stage's permission mode.

## Edits (exact)

1. `skills/loom-plan-writer/SKILL.md`, line 348 (the paragraph starting `Resolve network domains, protected paths and required tools`). Replace its last sentence, from `Every stage's sandbox grants writes to` to the end of the paragraph, with:

```text
Only `knowledge` and `knowledge-distill` stage sessions and merge resolvers can write `doc/loom/knowledge/**` (the knowledge CLI runs inside the sandbox); every `standard` and `integration-verify` session has that directory denied in the OS sandbox and the file tools, and completion rejects a branch whose diff touches it, so such a stage records a stale or missing fact with `loom memory`. The capsule also denies `WebFetch` and `WebSearch`; a stage that needs them lists `WebSearch` or `WebFetch(domain:<host>)` in `sandbox.network.web_tools`, each host inside the same `network` section's `allowed_domains` or `additional_domains`.
```

2. `skills/loom-plan-writer/references/sandbox.md`: in the YAML under "Configuration shape", add after the `allowed_domains: []` line a line `      web_tools: []                # WebSearch / WebFetch(domain:<host>); both denied unless listed; hosts must lie inside allowed_domains or additional_domains` (same indentation as its neighbours). After the paragraph that starts `**Granting the session's network.**` add a new paragraph:

```text
**Web tools.** `WebFetch` and `WebSearch` run in Claude Code's own process, outside the Bash sandbox, so `allowed_domains` does not bind them. The session capsule denies both. A stage that must use them lists `WebSearch` and `WebFetch(domain:<host>)` entries in `network.web_tools`; `<host>` is a lower-case DNS name or `*.<name>` and must be inside the same section's `allowed_domains` or `additional_domains` (Claude Code adds a `WebFetch` domain rule to the sandbox's allowed hosts, so the entry may not widen them). While any host is listed, fetches to unlisted hosts are decided by the stage's permission mode, not denied. A stage's own `network` section replaces the plan's whole, so list the entries on the section that is in force.
```

3. `README.md`:
   - The note at about line 1475: replace the first sentence, from `Note: every stage's sandbox grants writes` through `so knowledge changes go through `loom knowledge ...` commands.`, with:

```text
Note: only `knowledge` and `knowledge-distill` stage sessions and merge sessions are granted writes to `doc/loom/knowledge/**` (`sandbox/config.rs`, `knowledge_access`), because the knowledge CLI runs inside the sandbox; every other session has the directory denied in `denyWrite` and as an `Edit` rule, completion rejects a `standard` or `integration-verify` stage whose diff touches it, and such a stage records a correction with `loom memory`. A plan's own `deny_write` entry for the directory is ignored for the sessions that hold the grant, and `loom plan verify` warns about it.
```

   - In the same paragraph, the sentence `The capsule also denies the tools that run outside the Bash sandbox: LSP, RemoteTrigger, CronCreate, PushNotification, and Workflow everywhere except the stage session of an `ultracode` stage.` becomes the same sentence with `WebFetch, WebSearch,` inserted after `PushNotification,` and this sentence appended after it: `WebSearch and WebFetch(domain:<host>) are opt-in through `sandbox.network.web_tools`, each host inside the same section's `allowed_domains` or `additional_domains`; while a host is opted in, an unlisted `WebFetch` host is decided by the permission mode.`
   - The sandbox YAML sample (about line 1465 to 1472): after the `additional_domains: []` line add `      web_tools: []`.
   - "Permission Mode" (about line 1544): after `` `bypass-permissions` is rejected at init time.`` add: `Every session capsule also sets `permissions.disableBypassPermissionsMode` to `disable`, so a session cannot switch itself to bypass mode.`
4. `loom/src/models/stage/kinds.rs`: the doc comment of `StageType::IntegrationVerify` says `Can use `loom memory` and `loom knowledge` (for curating memories)`. Replace that line with `/// Can use `loom memory`; its sandbox denies the knowledge directory and completion rejects a diff that touches it (curation belongs to knowledge-distill)`. Change nothing else in the file.

## Traps

- Do not edit any file under `doc/loom/knowledge/`: a standard stage may not write it (a stale-knowledge memory note carries those claims).
- Do not touch `CLAUDE.md.template`, `AGENTS.md.template`, `agents/`, `codex/`, `commands/` or `plan-plugin/`: they were checked and say nothing false.
- `rg -n "grants writes to|worktree-file-guard.sh blocks Write|apply_knowledge_write_grant" README.md skills` must return nothing when you finish.

## Check commands

```text
rg -n "grants writes to|worktree-file-guard.sh blocks Write|apply_knowledge_write_grant" README.md skills
rg -n "web_tools" README.md skills
```

## Report

Files changed; the output of the two `rg` commands; surprises. Under 100 words.

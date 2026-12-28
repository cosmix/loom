<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="doc/images/loom-wordmark-white.svg">
    <img src="doc/images/loom-wordmark-black.svg" alt="loom" width="220">
  </picture>
</p>

<p align="center">
  <strong>Agentic engineering for the rest of us.</strong><br>
  You design the system. Loom builds it, checks every piece, and learns from its mistakes.
</p>

Loop engineering is sold as the whole of software development: state a high-level goal, and an agent loops until finished software comes out. It does get there, by brute force, paying in tokens for every wrong turn and rediscovering what an engineer on the team already knew.

Loom is for engineers who would rather spend their own judgment than someone else's compute. You discuss, theorise, test, explore, and plan the system, and put your experience into that plan. Loom implements it with Claude Code (and optionally Codex or agy) sessions running in parallel across isolated git worktrees. It checks every stage's work itself, then checks all of it together: in a final integration-verify stage, or in the one implementation stage of a plan that has only one. Along the way it records its own mistakes and distils them into a knowledge base the next plan starts from. You can watch from a terminal dashboard or a browser, steer any session, or take the keyboard at any time.

<p align="center">
  <img src="doc/images/loom-webui.gif" alt="A loom run in the web dashboard: the plan as a dependency graph, a stage's detail dialog, its live terminal with control taken over, the ledger, the settings, and a stage completing and freeing the stages that depend on it" width="880">
</p>

<p align="center">
  <em>A real run in <code>loom status --web</code>, sped up: watch a stage's session, take the keyboard, and see a finished stage merge and start the ones that depend on it.</em>
</p>

## Why Loom

- **Your expertise where it counts, tokens everywhere else** — you do the thinking and put it into the plan. Loom executes it unattended and comes back to you only when a stage needs a person; you can monitor, steer, or take over whenever you like. ([Human Expertise Where It Matters](#human-expertise-where-it-matters))
- **Plan in the browser** — `loom plan` is a feature planner: a chat with a planning session writes a feature's vision, product spec, metaplan and plans, and every document opens as a summary you can follow down to its source and settle. ([Feature Planner](#feature-planner))
- **It learns your project** — every session records what it got wrong and what it decided. Each plan ends by distilling that into a knowledge base in your repo, so every plan starts from what the earlier ones learned. ([It Learns From Every Plan](#it-learns-from-every-plan))
- **Parallel by default** — stages form a dependency graph, everything independent runs at once in its own git worktree, and each stage merges back as it finishes. ([Parallel execution and progressive merge](#parallel-execution-and-progressive-merge))
- **Done means verified** — loom runs each stage's acceptance criteria itself and inspects the tree for stubs, unwired code, and code nothing calls. The agent's own account of its work does not count. In a plan with two or more implementation stages, an `integration-verify` stage then reviews and tests the combined work as one system; a plan with one implementation stage runs the full suite and the review in that stage. ([Verification Model](#verification-model))
- **Rules enforced by hooks** — commit discipline, worktree boundaries, and subagent limits fire from shell hooks, so they hold whatever the model intends. ([Deterministic guardrails](#deterministic-guardrails))
- **Contained by default** — sessions run in a filesystem and network sandbox and cannot write loom's own state, hooks, or config. ([Sandbox Configuration](#sandbox-configuration))
- **Expensive models only where judgment is needed** — the orchestrator plans and commits, the daemon starts the gate; implementation goes to the cheapest subagent that can do the piece, Claude, Codex or agy. ([Model Allocation](#model-allocation))
- **Survives crashes and context limits** — all state is plain files. The daemon spots dead and hung sessions and retries them, and a handoff is written before a session runs out of context. ([Crash recovery and liveness](#crash-recovery-and-liveness))
- **Watch it live, steer when you want** — `loom status --live` is a dashboard in your terminal. `loom status --web` is the same run in a browser: the plan as a dependency graph, a ledger of every stage, usage statistics across all your projects, and terminals you can watch read-only or take over. ([Primary Commands](#primary-commands), [Web Dashboard](#web-dashboard))

## Quick Start

### 1. Install

```bash
curl -fsSL https://raw.githubusercontent.com/cosmix/loom/main/install.sh | bash
```

You need `git`, the `claude` CLI, and `jq`, plus `minisign` for release downloads. Signed binaries cover Linux x86_64 and macOS Apple Silicon; every other platform builds from source — see [Installation](#installation).

### 2. Write a plan

Plans are how loom knows what to build. You can write one in the browser, with the Feature Planner, or in Claude Code, with the `/loom-plan-writer` skill.

**In the browser.** Run `loom plan` in your project:

```bash
cd /path/to/project
loom plan
```

It opens the [Feature Planner](#feature-planner), where a chat with a planning session writes a feature's vision, product spec, metaplan and plans. You read each one as a summary that opens down to its source, settle the ones you agree with, then pressure-test a plan and start its run from the same page. The next section shows it in full.

**In Claude Code.** Open Claude Code in your target project and use the skill to create the plan:

```bash
cd /path/to/project
claude  # start Claude Code CLI
```

Inside the Claude Code session:

1. Load the plan-writing skill by typing `/loom-plan-writer` (or just mention that you're writing a loom plan).
2. Describe what you want to build and discuss with Claude, as you would in plan mode.
3. When done, Claude will write the plan to `doc/plans/PLAN-<name>.md`.

However you wrote it, validate the plan file before you spend anything on it:

```bash
loom plan verify doc/plans/PLAN-<name>.md
```

Then read it yourself and check that it captured your intent in enough detail. For longer plans, `loom pressure doc/plans/PLAN-<name>.md` has Claude review it adversarially and harden it, joined by a Codex review when the `codex` CLI and its pressure skill are installed and by an agy review when the agy lane is available: the agy CLI is found, `loom agy login` is done and the native worker boundary qualifies on the host. With neither, `loom pressure` runs the Claude review alone and says so.

### 3. Run it

```bash
loom init doc/plans/PLAN-<name>.md
loom run
loom status --live
loom stop
```

`loom init` parses the plan, creates stage state, and installs the project hook wiring. `loom run` starts the daemon and orchestrator. (The Feature Planner's Run panel does both for you.) `loom status --live` follows the run in your terminal, and `loom status --web` puts it in a browser. Add `--terminals` to watch or take over the Claude Code sessions from the browser. `--host <addr>` binds the dashboard to an address other than `127.0.0.1`; read [Web Dashboard Remote Access](#web-dashboard-remote-access) first, since a non-loopback bind serves plain HTTP.

`loom stop` stops the daemon, and the orchestrator with it.

Next: the [Feature Planner](#feature-planner) in detail. After it come the two ideas loom is built on, [human expertise where it matters](#human-expertise-where-it-matters) and [learning from every plan](#it-learns-from-every-plan), then [How It Works](#how-it-works) and the [Feature Tour](#feature-tour), a map of everything below.

## Feature Planner

```bash
loom plan [--port <PORT>] [--host <HOST>] [--no-open]
```

`loom plan` serves a local web app for planning a project. You talk to a Claude Code session in a chat panel, it writes the documents under `doc/` in loom's conventions, and you read, question and settle them in the browser. It ends at a reviewed plan, a run, and the follow-up plans the run leaves behind. The files stay plain Markdown that any editor can change, and the app picks up the edits.

<p align="center">
  <img src="doc/images/loom-planner.gif" alt="The feature planner from a new idea to plans: describing the work on the New work page, the planning session settling it as a feature, then the vision, product spec, metaplan and plans each created with a button; each document opens as a summary whose sentences open to the sentences they rest on and to the source passage, then fold closed; revising a document by attaching a sentence to the chat; and the settings dialog switching the theme from Ledger to Aubergine" width="880">
</p>

<p align="center">
  <em>One feature from the first description to plans: each document as a summary that opens down to its source and folds back, a revision made by attaching a sentence to the chat, and a theme change in Settings.</em>
</p>

### Starting it

Run `loom plan` in a git repository. It prints a URL with an access token and opens it in a browser, unless you pass `--no-open`, the session is over SSH, or Linux has no display. It binds `127.0.0.1` starting at port 7272 and takes the next free port if that one is busy; `--port` binds exactly that port, and `--host` accepts the same values as the dashboard's. One planning server runs per project, and no `loom init` is needed. The app needs tmux, Claude Code and its login, and on Linux the sandbox prerequisites; without them it starts read-only and says what is missing. Details: [Plan Commands](#plan-commands).

The home page lists the project's features, each with its progress and what needs you. `/new` is the kickoff: describe the work, and the session settles whether it is a feature or a standalone plan before it writes anything.

### One feature, four documents

A feature lives at `/f/<feature>`. A spine on the left lists its documents in workflow order and is the only place its progress is drawn:

1. **Vision**: what the product is, and which sections its spec needs.
2. **Product spec**: one numbered section per topic, under `doc/product/<feature>/`. A Coverage ledger shows which spec headings the metaplan, plans and stages cover.
3. **Metaplan**: one entry per loom plan, in `doc/plans/<feature>/index.md`.
4. **Plans**: the loom plans, plus a Findings ledger for what runs leave open.

Each document opens as a summary, with its source one click away. In a summary, opening a sentence replaces it with the sentences it rests on, and opening one of those shows the source passage; folding closes it again. Nobody has to read every document to form a view, and every claim traces to its text. Summaries are generated, kept in `doc/loom/summaries/`, and rebuilt when their sources change.

You mark a document settled when you agree with it. The mark is a `Settled:` line in the file. The spine flags a settled document that was revised, or whose vision row, metaplan entry or upstream section changed since.

### The chat

The chat panel is the conversation with a planning session. Loom starts the session in tmux under your Claude Code login, and `loom-plan:*` skills from `plan-plugin/` (vision, section, metaplan, plan, refine, findings) give it loom's conventions for the step at hand. A feature has any number of chats, listed in the panel, each with its own session and draft; offers on empty pages and the New chat control start one without ending the others. The panel knows which document you are viewing, attaches a passage or a summary sentence to your next message, shows permission prompts as cards, and lists the files each turn changed with a diff and a Restore. An idle chat shows the background tasks it waits on, and `/` opens a list of the session's skills and commands with the terminal-only ones disabled and the reason shown. One browser holds the authoring seat at a time and writes in every chat; other browsers read them live. On Home, a standalone plan or a kickoff the panel shows a single session, and one such session runs at a time.

### From plan to run to follow-ups

1. **Pressure test.** A written plan's page offers a pressure test, the `loom pressure` rounds with two model families. Their dated record is appended to the plan's `## Pressure tests` section, and the spine shows which plans have one.
2. **Run.** The metaplan page, the Plans home, has a Run panel. Start a run does `loom init` and `loom run` for the plan (only `loom run` to resume a stopped one), and Open dashboard links to the [Web Dashboard](#web-dashboard).
3. **Review.** When plans have run, loom writes `doc/plans/REVIEW-<plan id>.md`: spec conformance, open questions and open findings. The review is never edited.
4. **Follow-ups.** What the reviews flagged and nobody fixed is imported into the feature's findings ledger, `doc/plans/<feature>/findings.md`, with the runs from before it. A background session sorts it: related findings are grouped and summarised, repeats merged, and findings the tree or a plan plainly settles are closed with a citation, each reopenable. The `plan.findings_sort` setting makes that automatic (the default), on request, or off. On the Findings page, one finding, a selection or a group can be discussed in chat (the chat opens with it attached and nothing sent), planned as a fix, or dropped; findings can also be reopened and moved between groups. A plan that fixes findings carries a `Resolves: F-12, F-40` line, and they read planned, then done. A finished feature offers "Plan follow-ups" too.

### File mode

`/files/*` browses everything under `doc/`: product spec, metaplan, plans, briefs, run reviews and the knowledge base. It renders Markdown, searches, diffs against `HEAD` or a chat turn, and edits plain documents in an editor that validates a plan before saving. Plans that are running or done, knowledge files and the summary store are read-only. A dot marks documents that changed since you last looked.

### Planning sessions

Each planning session runs in its own tmux server named `loom-plan-<id>`, and `tmux -L <socket> attach -r` watches it read-only. Ctrl-C stops new sessions and waits for running ones to finish writing; a second Ctrl-C exits at once. If the server dies or restarts, messages a session had accepted but not yet confirmed are not replayed into it: they come back as one batch into the composer of the browser that held authoring, so you can read them and decide what to send again (attachments are not carried).

## Hosted Planner

```bash
loom plan --hosted [--host <ADDR>] [--port <PORT>] [--public-url <URL>]
                   [--provider <KIND>] [--trusted-proxy <ADDR-OR-RANGE>]...
                   [--sign-out-url <URL>]
```

`loom plan --hosted` serves one project to a team: every request carries a person, each feature has roles, and the process behaves as a container platform expects. Only the flag selects hosted mode; without it `loom plan` is the solo planner above, whatever address it binds. Hosted mode is supported on Linux. The project folder must be a git checkout (not a loom stage worktree), one hosted planner serves it, and a solo `loom plan` on the same project is refused while it runs. A hosted planner opens no browser and prints no token.

| Flag | Setting | Default |
| --- | --- | --- |
| `--host`, `--port` | `plan.host`, `plan.port` | All interfaces, port 7272, walking up when busy unless a port is set |
| `--public-url` | `plan.public_url` | Whatever address the request reached the proxy at. When set, only that host and origin are accepted |
| `--provider` | `plan.provider` | `none`: an open planner |
| `--trusted-proxy` (repeatable) | `plan.trusted_proxies` | Identity headers accepted from any address, with a warning |
| `--sign-out-url` | `plan.sign_out_url` | The provider kind's standard address |

### Settings

Every setting is a `plan.*` key in loom's configuration: table `[plan]` in `~/.loom/config.toml`, table `[planning]` in the project's `.loom/work/config.toml`. The project file wins key by key, and a file wins over a flag. Use `loom config -k <key> <value>` for the user file and add `--project` for the project file. The dashboard's settings dialog does not show these keys. Settings apply at restart.

At start the planner checks flags and files together and exits with one line per problem.

| Key | Meaning |
| --- | --- |
| `plan.repository` | The checkout to serve (user file only); default the current directory |
| `plan.runtime_dir` | Directory for the planner's records (`<dir>/plan/<project key>`); default under `~/.loom` |
| `plan.superowners` | Comma-separated stable ids or emails of superowners |
| `plan.identity` | `assertion` (signed token) or `headers`; default `assertion` for Pomerium, else `headers` |
| `plan.key_source` | HTTPS URL or `file:<path>` of the assertion keys; Pomerium defaults to its JWKS under the public URL |
| `plan.assertion_header` | Header carrying the signed assertion |
| `plan.id_field`, `plan.name_field`, `plan.email_field`, `plan.avatar_field`, `plan.groups_field` | Claim or header names for the person's id, name, email, avatar and groups |
| `plan.web_fetch_mode`, `plan.web_fetch_hosts` | `ask` (default: a card for every fetch), `listed` (hosts in `plan.web_fetch_hosts` need no card, others ask), `only` (hosts in `plan.web_fetch_hosts` are the only ones fetched, any other is refused), `always` (any public host) or `never`. Hosted planners show the choice read-only in Settings, with the `loom config` commands for the operator to change it |
| `plan.summaries_auto` | Rebuild summaries automatically (default `true`) |
| `plan.version_pause_secs` | Seconds without an edit that close a burst of edits into one version in a document's history (default `45`) |
| `plan.claude_turns` | **Claude turns at once**: how many turns may run across all chats (default `4`; `0` runs as 1 on a hosted planner, with a warning in the log, and as the default on a solo one). Open and idle chats are not counted |
| `plan.inbox_read_days` | Days a read item stays in a person's [inbox](#inbox) (default `30`). Unread items and items waiting on the person stay |

The Claude account or API key is not a loom setting: supply it through the process environment.

### Sign-in providers and trusted proxies

A provider sits in front of the planner and vouches for each request. A request without a valid identity gets "You are not signed in." and nothing else. A request carrying any configured identity header more than once is refused as not signed in. When the provider's session ends, the person's live connections close within 5 minutes.

| `--provider` | Identity | Id / name / email / groups | Default sign-out |
| --- | --- | --- | --- |
| `pomerium` | Signed assertion in `X-Pomerium-Jwt-Assertion` | claims `sub`, `name`, `email`, `groups` | `/.pomerium/sign_out` |
| `entra-app-proxy` | Headers | `X-Entra-User-Id`, `X-Entra-User-Name`, `X-Entra-User-Email`, none | `https://login.microsoftonline.com/common/oauth2/v2.0/logout` |
| `authelia` | Headers | `Remote-User`, `Remote-Name`, `Remote-Email`, `Remote-Groups` | none: `--sign-out-url` is required |
| `traefik-forward-auth` | Headers | `X-Forwarded-User`, none, none, none | `/_oauth/logout` |
| `oauth2-proxy` | Headers | `X-Forwarded-User`, `X-Forwarded-Preferred-Username`, `X-Forwarded-Email`, `X-Forwarded-Groups` | `/oauth2/sign_out` |

Plain headers prove nothing: anyone who can reach the planner around the proxy can type any name into one. Set `--trusted-proxy` to the proxy's addresses so headers are accepted only from there. With a signed assertion, set `--public-url` or `--trusted-proxy`; without either, a token issued for another address of the same provider is accepted. TLS ends at your proxy; loom reads `X-Forwarded-Proto` and `X-Forwarded-Host` under the same trust rule.

Azure's built-in sign-in for App Service and Container Apps ("Easy Auth") is not supported.

#### Microsoft Entra application proxy

Use `--provider entra-app-proxy` and configure Entra's header-based single sign-on to send:

| Header | Entra value |
| --- | --- |
| `X-Entra-User-Id` | `user.objectid` |
| `X-Entra-User-Name` | the display name |
| `X-Entra-User-Email` | the email |

- `--trusted-proxy` must be the connector's address; the planner refuses to start without it.
- Configure in Entra **every** header loom reads, including any you rename or add with the `plan.*_field` keys. A header loom reads that Entra does not set may arrive from the client.
- Superowners, grants and grants to people who have not signed in name the Entra object id, never an email. The email is shown but identifies nobody.
- Groups are optional: send them as a group header and name it in `plan.groups_field`. "Groups assigned to the application" is recommended. A person in more than 150 to 200 groups gets no group header and loses every role held through a group.

##### Entra forgery check

Run this once on every Entra deployment. Loom relies on the connector replacing a header it injects when the client sent one too, and Microsoft does not document that. Sign in through the public URL, open the browser's developer console on the planner page, and send forged headers (use your own names if you renamed them):

```javascript
await fetch("/api/me", {
  headers: {
    "X-Entra-User-Id": "forged-id",
    "X-Entra-User-Name": "Forged Name",
    "X-Entra-User-Email": "forged@example.com",
  },
}).then((r) => r.text());
```

`/api/me` must still name the signed-in person. If it names anyone else, or refuses the request, stop using the planner: the connector does not replace the headers a client sends.

### Superowners and roles

The first person to sign in becomes superowner, unless `plan.superowners` names them up front. Setting it turns the first-sign-in rule off for good, and editing it and restarting is how you restore superowners when all have gone. Set it before an upgrade that clears levels, or the next person to sign in is raised.

Superowners act as owner of every feature and raise others in the **People** dialog (person menu). Superowners and owners may create features. Per feature a person is a viewer, commenter, editor or owner; everyone who signs in views every feature, and owners grant more from the **Roles** button, to people or to the provider's groups. Roles are not a confidentiality boundary: a chat's Claude session reads the whole checkout.

### Open planner

With no provider, **anyone who can reach the planner can join under any name and edit every feature.** People pick a nickname, there are no roles, the log carries a warning and every page shows a banner. Use it only for a small trusted team or a trial, and set `--public-url` so that only that host name is accepted.

### Live editing

In a hosted planner several people, and Claude, edit one document at once. There is no Save button: edits reach the file within about 2 seconds, and the status line shows "Saving…", "Saved" or "Can't write to disk". A change that Claude or git makes to the file on disk is merged into the open document. A browser that was offline sends its unsaved text back, which is merged with what changed meanwhile; overlaps are marked. A restart loses at most the last 2 seconds of typing. The file remains the only copy of the text. A document over 1 MiB cannot be edited.

People see who else is present, each other's pointers and cursors in their own colours, and can follow one another. A person's card (click their avatar) offers Go to, Follow and Mention; a follower moves with the person from one feature to the next. Each person can change their nickname from the account menu, which also holds the pointer switches. Solo mode keeps its own editor and Save button.

### History

Each document's **History** button opens a timeline of its versions: edits, Claude turns, changes from the repository, restores and branch commits. Two versions can be compared, with each changed passage attributed to its last author. Editors and owners can restore a whole version or revert one block.

Versions are git commits on hidden refs under `refs/loom/versions/` in the project repository, so they never appear on your branch. A plain `git push` or clone does not carry them. **`git push --mirror` does publish `refs/loom/versions/`**, including text that was never committed to a branch.

### Chat rooms

A hosted feature can have several chats at once. Each is a Claude session that works as a room: anyone signed in can open it from the chat list and read it live, and nobody holds it. Commenters, editors and owners can post. Claude answers a message that mentions `@claude`, is a slash command, or continues the sender's conversation with Claude without naming anyone, from an editor or owner. It reads the room's messages since its last turn, with each author's name, and answers one addressed message per turn. Further addressed messages queue in the order sent; only the author can withdraw one or take it back. A message can carry files (images, PDFs and text) and project documents through **Attach**; an uploaded file is readable only by the person who uploaded it, and a session sees a copy staged for it alone, never the shared upload store. When as many turns as `plan.claude_turns` allows are already running, the message waits.

A permission prompt belongs to the person whose message started the turn. Once they have left the room, another editor or owner in it can answer. Anyone in the room can **Stop** a turn, which returns queued messages to their authors. A chat keeps running when everyone leaves, and ends when Claude finishes it or an editor or owner chooses **End chat**. After a restart the conversation is kept, a turn that was running shows "interrupted by a restart" and is not repeated, and the next addressed message continues the chat.

A solo planner uses the same rooms for feature chats, with one author: every message goes to Claude, there are no mentions, and only the browser that holds the authoring seat posts, stops, ends or answers prompts. Chats are kept in the project's runtime directory and survive a restart. When the holder stays away for ten minutes, or a pressure test starts, open chats write their notes and pause; the next message continues each.

### Comments and reviews

Commenters, editors and owners start threads on a selected passage, on a whole document or on a summary sentence, and may attach a suggested edit. A thread follows its passage as the text changes and says "Passage removed" when it is gone. Editors and owners accept or reject suggestions; accepting asks first when the passage has changed since the suggestion was written. Editors and owners can take a thread and its comments into a chat with **Add to chat**. Claude does not write in threads.

An owner requests a review of a document that can be settled from named members. Reviewers **Approve** or **Request changes**; commenters and above may also answer without being asked. An approval goes stale as soon as the document, or for a plan its brief, gets a newer version.

**Settling and commits.** **Mark settled** is an owner action. It shows each reviewer's state and the open threads, is not blocked by them, and records them with the settle in the document's history. The settle commit, and the commit made by an owner's **Commit changes** on a feature, name the signed-in person as author. The committer, hooks and signing come from the checkout's git configuration, so that checkout needs a committer identity. A person with no email is written as `<id>@<public URL host>`, or `<id>@loom.invalid` without `plan.public_url`.

Documents that belong to the whole project take no threads.

### Inbox

The header's **Inbox** collects, across features, mentions, replies, review requests and answers, decisions on your suggestions, role and level changes, and Claude prompts that waited while you were away. Review requests and prompts that need your answer are listed first under **Waiting on you**. Read state is kept by the planner, so it is the same in every browser. "What changed since you last looked" is also kept per person: the first visit to a feature marks everything seen, opening a document's changes marks it seen, and **Mark all seen** covers the feature.

On an open planner everyone acts as owner, so an approval nobody requested reaches no inbox.

### Operating it

- **Health checks.** `GET /healthz` answers once the process is up; `GET /readyz` answers 200 once the project is loaded and 503 while loading or stopping. Neither needs an identity.
- **Operator log.** Standard output carries one JSON object per line (`start`, `ready`, `warning`, `refused` with its reason, `stopping`, `stopped`, `note`, `turn_started` and `turn_ended`), with no document or chat text. The turn lines name the person who asked, the feature, the chat, the times and, at the end, the outcome.
- **Stopping.** On SIGTERM browsers show "The planner is restarting", new chats and turns are refused, and running turns are asked to finish. Set terminationGracePeriodSeconds: 30 or more, since the planner exits at most 28 seconds after SIGTERM. A second SIGTERM exits at once. Browsers reconnect by themselves after a restart.
- **Claude and the sandbox.** Without `claude`, its login or the sandbox prerequisites the planner runs without Claude: documents stay editable and the log names what is missing. Chats are also refused when `plan.sandbox` is `false`. Run and pressure-test controls are not offered.
- **Runtime directory.** It holds identities, levels and roles, and must persist across restarts (a persistent volume in a container). An upgrade that changes how one kind of record is kept starts that kind afresh, after copying the database to `records.sqlite.<timestamp>.old`.
- **Backups.** Back up the runtime directory and the repository together.
- **Temporary files.** /tmp must be writable: the planner keeps its save lock there.
- **Nested codebases.** Prefer git submodules of the top repository for them: only submodules record which version of each codebase the project holds. Independent clones that the top repository ignores also work; the planner only reads them.
- **Mirror pushes.** `git push --mirror` publishes `refs/loom/`, which holds the document history under `refs/loom/versions/`; a plain `git push` or clone does not.

### Left to the hosting environment

- The checkout: its branch, pulling, committing, pushing, pull requests and backups.
- TLS certificates, DNS, the reverse proxies and the sign-in provider.
- The Claude account or API key.
- The machine or cluster, running plans with `loom run`, and monitoring beyond the health checks and the log.

## Human Expertise Where It Matters

Writing the plan, in the planner or in Claude Code, is your part of the work. This section is about why it comes first.

Loop engineering presents itself as the end of the story: give an agent a high-level goal, let it try, fail, read the error, and try again until the checks pass, and finished software comes out. It does produce software, at a high price and with little elegance. Every wrong turn is paid for in tokens, and much of what those tokens buy is the rediscovery of something an engineer on the team already knew. A frontier lab can afford that. Most organisations cannot.

Human engineers have a lot to offer: experience, judgment, and a working theory of the system that no loop recovers cheaply. Loom puts that first and spends tokens on the rest:

- **Up front, in the plan.** In the [Feature Planner](#feature-planner) or in Claude Code, you discuss the design, form theories and test them, explore the code, and decide what gets built, how it splits into stages, and what proves each stage is done. `loom plan verify` and `loom pressure` find the weak spots before anything is spent on execution. This is where an hour of your time saves the most tokens.
- **During the run, only when needed.** A stage that needs a person says so: `WaitingForInput` when an agent asks a question, `NeedsHumanReview` when it is escalated, a criteria dispute when an agent believes a check is wrong. Everything else runs unattended.
- **Whenever you choose to look.** The terminal dashboard (`loom status --live`) and the web dashboard (`loom status --web`) show every stage, what it is doing, which models it is running, and how much context it has used. You can open any session, from tmux with `loom attach` or from a terminal in the browser, and watch it or take the keyboard and steer it.

What you hand over comes back checked. Loom verifies every stage's work before it merges, then, in a plan with two or more standard stages, its `integration-verify` stage reviews and tests everything together, so stages that each pass on their own still have to work as one system.

Steering is also teaching. Agents record a human correction as a memory entry before they do anything else, so what you tell one session is distilled into the knowledge base and reaches every later one.

Details: [Human-in-the-loop where it matters](#human-in-the-loop-where-it-matters), [Web Dashboard](#web-dashboard), [Terminal Sessions](#terminal-sessions).

## It Learns From Every Plan

Most agent setups start every session from zero. The same architecture is rediscovered, the same wrong turn is taken, and the same correction is given again. Loom keeps what each session learns and gives it to the next one.

1. **Every session keeps a journal.** As they work, agents record mistakes with a prevention rule, decisions with their rationale, and whatever surprised them about the codebase (`loom memory note`, `decision`, `change`, `question`).
2. **Every plan ends by distilling it.** The `knowledge-distill` stage reads every stage's journal and curates it into `doc/loom/knowledge/`: architecture, entry points, patterns, conventions, stack, concerns, and a mistakes file where each entry says what happened, why, how to prevent it, and how it was fixed.
3. **Every later session starts from it.** A stage's signal carries a Knowledge Brief: the sections retrieval judged relevant to that stage, already quoted. Agents pull anything more with `loom knowledge context --query`, and look code up in a source graph (`loom map`) before they open files.
4. **Wrong knowledge gets corrected.** When the code contradicts the knowledge base, the code wins. The agent records the contradiction and the next distillation applies it.

The knowledge base is plain markdown in your repository, so it is reviewed, versioned, and shared with your team like any other file. It is tiered, so it can keep growing while each session loads only the part it needs.

The effect compounds. The first plan on a project pays for discovery. After a few plans the knowledge base holds the project's structure, its conventions, and the mistakes already made on it, and later plans make far fewer of them: fewer failed verifications, fewer retries, fewer tokens.

Details: [Knowledge System](#knowledge-system).

## How It Works

```mermaid
flowchart LR
    A[Plan] --> B[loom init]
    B --> C[Stages run in parallel worktrees]
    C --> D[Loom verifies]
    D --> E[Merge]
    E --> I[Integration verify]
    I --> F[Distill knowledge]
    F -. read first by the next plan .-> A
```

A plan is a markdown file holding a list of stages, each with its dependencies and the commands that prove it is done.

1. **Init.** `loom init <plan-path>` parses the plan and creates the state for every stage under `.loom/work/`. When the plan names no sandbox network domains, `loom init` prints the registry domains the project needs, the plan YAML that allows them for every run and the command that re-initializes the plan with them; it asks nothing and changes nothing ([Sandbox Configuration](#sandbox-configuration)).
2. **Schedule.** `loom run` starts a daemon and an orchestrator. Every stage whose dependencies are met gets its own worktree (`.worktrees/<stage-id>`, branch `loom/<stage-id>`) and its own Claude Code session, briefed by a signal file: the assignment, the relevant knowledge, and the memory of earlier sessions.
3. **Work.** The plan's units divide the work, the daemon schedules them, and the session's main agent spawns the workers that `loom subagents watch --queue` names (in a stage without units it assigns its own) and records what it learns with `loom memory`.
4. **Verify.** In a session, `loom stage complete` asks the daemon to run the stage's acceptance criteria and the goal-backward checks in a host job; the operator's shell runs them locally. A failure leaves the stage `Executing`, and the agent has to fix the work and try again.
5. **Merge.** A verified stage merges back to the target branch, which frees the stages that depend on it. A conflict confined to the paths a plan lists under `loom.regenerated` is resolved by running the declared commands in a scratch checkout of the merged tree; any other real conflict keeps the resolver session, which works in the stage's own worktree; loom lands the merge without stashing or resetting your checkout's uncommitted work. A tracked change that overlaps the incoming change holds the merge until you commit or revert it. An untracked file in the way whose bytes equal the incoming file is moved into a quarantine directory (`<git dir>/loom-displaced/<stage>-<timestamp>/`) and deleted once the merge lands; a different file blocks the merge and is never deleted.
6. **Integrate.** Once the implementation stages have merged, an `integration-verify` stage reviews the combined work and runs the full suite against it. A plan with one implementation stage has no such stage: the full suite and the review run in that stage.
7. **Distill.** The plan's final `knowledge-distill` stage curates every stage's memory into `doc/loom/knowledge/`, which the next plan's sessions read first.

You follow along with `loom status --live` or `loom status --web`, and step in only when a stage asks for a person: recover, verify, merge, or retry stages as needed with the [stage commands](#stage-commands).

### Stage Lifecycle

```text
WaitingForDeps → Queued → Executing → Completed
```

Everything else is an explicit, inspectable outcome rather than a hang:

| State                   | Meaning                                                                                                                                                                          |
| ----------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Blocked`               | A `before_stage` check or an explicit block stopped the stage                                                                                                                    |
| `NeedsHandoff`          | Context ceiling reached; a handoff was written                                                                                                                                   |
| `WaitingForInput`       | The agent asked a question (raised automatically by the AskUser hooks)                                                                                                           |
| `MergeConflict`         | Auto-merge hit a real conflict; a resolution session works on it in the stage's worktree                                                                                         |
| `MergeBlocked`          | Merge held by an operation in progress in your checkout, the target checked out elsewhere, or overlapping local changes (retried automatically; after ten minutes the daemon tells you with one line and a desktop notification); a quarantine directory left by a merge that could not put files back holds the stage until you move them back and delete it; other failures get a resolver   |
| `CompletedWithFailures` | Work finished but acceptance did not pass                                                                                                                                        |
| `NeedsHumanReview`      | Escalated to a person                                                                                                                                                            |
| `NeedsAdjudication`     | A dispute is awaiting a verdict, or a verdict changed nothing and the daemon's completion job is running                                                                         |
| `Skipped`               | Explicitly skipped                                                                                                                                                               |

## Feature Tour

Everything loom does, one line each, grouped by what you are doing at the time. Each line links to the section that documents it.

**Plan**

- Draft a plan interactively with the `/loom-plan-writer` skill. ([Write a plan](#2-write-a-plan))
- Plan a feature in the browser with `loom plan`: vision, product spec, metaplan and plans, each written in a chat with a planning session. ([Feature Planner](#feature-planner))
- Read any planning document as a summary that opens, sentence by sentence, down to the source passage it rests on, and settle the ones you agree with. ([Feature Planner](#feature-planner))
- Trace spec headings to the plans and stages that cover them in a Coverage ledger. ([Feature Planner](#feature-planner))
- Pressure-test a plan, start its run and open the dashboard from the planner's Run panel. ([Feature Planner](#feature-planner))
- Turn a run review's open findings into follow-up plans through a Findings ledger. ([Feature Planner](#feature-planner))
- Browse, search, diff and edit everything under `doc/` in file mode. ([Feature Planner](#feature-planner))
- Validate a plan with no side effects: schema, sandbox limits, and worker-ownership overlaps. ([Plan Commands](#plan-commands))
- Harden a plan through adversarial review rounds from two model families. ([Primary Commands](#primary-commands))
- Give each stage a type: `knowledge`, `standard`, `integration-verify`, or `knowledge-distill`, each with its own verification rules. ([Stage Type Behavior](#stage-type-behavior))
- Amend a stage's criteria mid-run through an audited path that snapshots the plan and logs the change. ([Disputes, Adjudication, and Amendments](#disputes-adjudication-and-amendments))

**Run**

- Schedule independent stages across a dependency DAG, each in its own git worktree. ([Parallel execution and progressive merge](#parallel-execution-and-progressive-merge))
- Merge finished stages back progressively, spawning a dedicated session on a real conflict. ([Parallel execution and progressive merge](#parallel-execution-and-progressive-merge))
- Run every session in its own detached tmux server, usable over SSH and WSL. ([Terminal Sessions](#terminal-sessions))
- Delegate implementation to Claude, Codex or agy lanes, chosen per piece. ([Model Allocation](#model-allocation))
- Use subagents for concrete file-level tasks and an agent team for work that needs discussion across agents. ([Agent Teams (Experimental)](#agent-teams-experimental))
- Write a context handoff before a session's token ceiling forces a restart. ([Other Commands](#other-commands))
- Detect crashed or hung sessions and retry or escalate them automatically. ([Crash recovery and liveness](#crash-recovery-and-liveness))
- Complete a stage only when the daemon's own host job verifies the committed tree. ([Crash recovery and liveness](#crash-recovery-and-liveness))

**Verify**

- Run every acceptance criterion itself before letting a stage finish. ([Verification Is Enforced, Not Self-Reported](#verification-is-enforced-not-self-reported))
- Check that the outcome actually exists: real artifacts, live wiring, passing wiring tests, no dead code. ([Verification Model](#verification-model))
- Gate a stage before spawn and after acceptance with `before_stage`/`after_stage` checks. ([Verification Model](#verification-model))
- Require a regression test on any stage marked as a bug fix. ([Bug-Fix Stages](#bug-fix-stages))
- Let an agent dispute a wrong criterion instead of weakening it, through adjudication to a verdict. ([Disputes, Adjudication, and Amendments](#disputes-adjudication-and-amendments))
- Reserve the verification bypass flags for a one-time, operator-only proof. ([Verification Is Enforced, Not Self-Reported](#verification-is-enforced-not-self-reported))
- Skip re-running a criterion whose pass is already cached for an identical tree. ([Verification Is Enforced, Not Self-Reported](#verification-is-enforced-not-self-reported))

**Learn**

- Journal notes, decisions, and mistakes to a per-stage memory as work happens. ([Knowledge System](#knowledge-system))
- Distill every stage's memory into permanent, tiered knowledge at the end of a plan. ([Knowledge System](#knowledge-system))
- Pull a token-budgeted, quoted context pack for one specific question on demand. ([Knowledge System](#knowledge-system))
- Query a source graph of the code's own symbols for outlines, impact, and callers. ([Knowledge / Memory](#knowledge--memory))

**Observe**

- Follow the run in a live terminal dashboard, one row per stage with its state, models, activity, context use, and merge status. ([Primary Commands](#primary-commands))
- Watch the same ledger and a dependency graph in the browser, with settings and remote access. ([Web Dashboard](#web-dashboard))
- Take control of a stage's live session from a browser terminal. ([Web Dashboard Terminals](#web-dashboard-terminals))
- See Claude, Codex and Agy quota bars with reset countdowns wherever the ledger renders; Agy appears only once it has a reading. ([Web Dashboard](#web-dashboard))
- Report what a run actually spent per provider, and compare a policy change against paired runs. ([Other Commands](#other-commands))
- List and attach to any live session by stage or session ID. ([Other Commands](#other-commands))

**Contain**

- Confine each session's filesystem reads/writes and network domains by plan and per-stage rules. ([Sandbox Configuration](#sandbox-configuration))
- Rebuild a minimal, allowlisted environment for every command loom runs from your plan. ([Command Confinement](#command-confinement))
- Deny a session write access to loom's own state, hooks, and config, relaying the rare legitimate exception through the daemon. ([Session State Confinement](#session-state-confinement))
- Sign every stage and merge commit with your own git signing setup, although sessions cannot reach your keys. ([Signed Commits](#signed-commits))
- Enforce commit discipline, worktree boundaries, and subagent limits from shell hooks. ([Deterministic guardrails](#deterministic-guardrails))
- Run stages in `auto` permission mode by default and tighten it per plan or per stage; `bypass-permissions` is rejected. ([Permission Mode](#permission-mode))
- Enable Claude Code remote control on spawned sessions automatically when its prerequisites are met. ([Remote Control](#remote-control))

**Operate**

- Hold, release, skip, retry, reset, or hand a stuck stage to a human. ([Stage Commands](#stage-commands))
- Park a stalled or never-started stage for a person, with its reason and a desktop notification. ([Startup Checks and Stalled Stages](#startup-checks-and-stalled-stages))
- Diagnose and repair a broken install or missing hook wiring. ([Other Commands](#other-commands))
- Clear worktrees, sessions, or state selectively without touching the rest. ([Other Commands](#other-commands))
- Check for and install a newer loom release. ([Other Commands](#other-commands))
- Install shell tab-completion for bash, zsh, or fish. ([Shell Completions](#shell-completions))

**Spend**

- Run each stage's main agent at its stage type's configured model and effort. ([Model Allocation](#model-allocation))
- Override the model or effort for one stage explicitly, without touching the rest of the plan. ([Stage Fields](#stage-fields))
- Keep each signal's prefix byte-identical across sessions, so the large doctrine block is a cache hit. ([Cost control by construction](#cost-control-by-construction))
- Inject at most 5 matched skills per stage out of 76 installed; 10 core skills are always loaded and the other 66 load on demand. ([Cost control by construction](#cost-control-by-construction))

## Contents

- [Why Loom](#why-loom)
- [Quick Start](#quick-start)
- [Feature Planner](#feature-planner)
- [Hosted Planner](#hosted-planner)
- [Human Expertise Where It Matters](#human-expertise-where-it-matters)
- [It Learns From Every Plan](#it-learns-from-every-plan)
- [How It Works](#how-it-works)
- [Feature Tour](#feature-tour)
- [What Loom Solves](#what-loom-solves)
- [Key Capabilities](#key-capabilities)
- [Installation](#installation)
- [CLI Reference](#cli-reference)
- [Configuration](#configuration)
- [Web Dashboard](#web-dashboard)
- [Plan Format](#plan-format)
- [Verification Model](#verification-model)
- [Knowledge System](#knowledge-system)
- [Model Allocation](#model-allocation)
- [Sandbox Configuration](#sandbox-configuration)
- [Terminal Sessions](#terminal-sessions)
- [Agent Teams (Experimental)](#agent-teams-experimental)
- [State Layout](#state-layout)
- [Shell Completions](#shell-completions)
- [License](#license)

## What Loom Solves

Autonomous agent work fails in a small number of predictable ways. Loom answers each with a mechanism, not a paragraph of prompt.

| Failure mode                            | What actually happens                                                                | Loom's answer                                                                                                                                                                                          |
| --------------------------------------- | ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **False completion**                    | Tests were never run, the module was written but never imported, the fix is a `TODO` | Loom runs the acceptance criteria itself, then checks artifacts for stubs, wiring for real integration, and dead-code patterns for orphaned work. The bypass flags need a token the agent cannot read. |
| **Instruction drift**                   | Rules decay the moment they scroll out of attention                                  | Shell hooks enforce the rules that matter deterministically — commit discipline, staging scope, worktree boundaries, subagent limits — outside the model's control.                                    |
| **Amnesia**                             | Every session rediscovers the same architecture and repeats the same mistakes        | A per-stage memory journal feeds a distillation stage that curates permanent, tiered knowledge; later sessions read it before touching code.                                                           |
| **Cost scaling with tokens, not value** | Expensive models doing cheap work; re-reading everything, every time                 | Judgment stays on an orchestrator; bulk implementation is delegated to cheap subagents. Signals are laid out for KV-cache reuse and knowledge is tiered, so agents load only what they need.           |
| **Context exhaustion**                  | The session degrades into an expensive compaction loop                               | Context budgets are monitored per stage; a handoff is written _before_ compaction and the resumed session is re-anchored to its assignment.                                                            |
| **Lost runs**                           | A crashed or hung session takes the work with it                                     | All state is files under `.loom/work/`. The daemon detects dead and hung sessions, classifies the failure, and retries or escalates.                                                                   |
| **Serialization**                       | Multi-stage work runs one-at-a-time, or collides on the same files                   | A dependency DAG schedules independent stages concurrently in separate worktrees, with progressive auto-merge and dedicated conflict-resolution sessions.                                              |

## Key Capabilities

### Deterministic guardrails

The rules that matter are not left to the model. Loom installs Claude Code hooks, a Codex-native hook subset, and a git `pre-commit` hook that fire regardless of what an agent intends:

- `loom-relay-stop.sh` blocks an unattended stop of an `Executing` stage session, and of a contract writer that has not frozen its contracts, that has nothing pending (no live subagent, worker or host job), up to three times and once per tool call, and tells it to finish, dispute or block (a contract writer: to freeze or block)
- `git-add-guard` blocks `git add -A` / `git add .`; `git-pre-commit-hook.sh` blocks commits containing `.loom/work` or `.worktrees`
- `worktree-isolation` / `worktree-file-guard.sh` block cross-worktree writes, reads, and path traversal, and `worktree-isolation` blocks an absolute path into the main checkout from a stage session (loom's own state, the stage's worktree and its scratch directory stay reachable)
- `commit-filter` blocks subagent git operations (a subagent commit loses the main agent's work) and blocks AI attribution in commit messages
- `pre-compact.sh` blocks compaction, writes a handoff, then allows it; `session-start.sh` re-anchors the resumed agent to its signal file
- `plans-path-guard.sh` keeps plans in `doc/plans/` where loom and git can see them

A name without an extension is a guard built into the binary. The guards that decide whether a Bash command runs are registered as `<absolute loom path> hook run <name>`, share one shell lexer, and a blocking guard refuses a command it cannot parse, with exit 2 and a `[<name>/unparsed]` line, only when the command can reach one of that guard's blocks; `worktree-isolation` and the advisory guards allow it. A name ending in `.sh` is a script. After moving or upgrading the binary, `loom repair --fix` rewrites the registrations.

Subagent detection is a live process-tree ancestry check, not a PPID comparison. See [Implementers Do Not Verify](#implementers-do-not-verify).

### Verification that outlives the agent's opinion

`loom stage complete` is not a self-report. Loom executes the stage's acceptance criteria in a daemon host job and refuses completion on failure, leaving the stage `Executing` so the agent must fix and retry. On top of that, goal-backward verification asks whether the _outcome_ exists:

- **`artifacts`** — files exist and contain real implementation (stub detection rejects a `TODO` or `FIXME` comment marker and a placeholder body such as `todo!()` or `raise NotImplementedError`; a marker word in a string or identifier does not count)
- **`wiring`** — regex proof that new code is actually referenced: module registered, route mounted, component rendered
- **`wiring_tests`** — runtime commands proving the integration behaves
- **`dead_code_check`** — command output patterns catching code that exists but is never called
- **`before_stage` / `after_stage`** — pre-spawn and post-acceptance gates; a failed pre-check blocks the stage before a session is even spawned

The escape hatches (`--no-verify`, `--force-unsafe`, `--assume-merged`) require a one-time proof bound to the project, stage, action, and exact flag set. The command derives it from the daemon token, which the operator can read and a sandboxed agent cannot; the proof cannot be reused for another action.

### Knowledge capture and distillation

Loom treats what agents learn as a durable artifact with a pipeline behind it, rather than a scratch file.

1. **Capture** — during execution, agents record to a per-stage journal: `loom memory note` (gotchas, mistakes-with-prevention), `decision` (with rationale), `change`, `question`. The journal is injected into the _recitation_ section at the end of the next signal, where model attention is highest.
2. **Distill** — a `knowledge-distill` stage runs at the end of a plan, reads every stage memory, and curates it into permanent knowledge — mistakes rewritten as actionable prevention rules, decisions with their rationale, reusable patterns and conventions.
3. **Retrieve** — the result is a **tiered** base under `doc/loom/knowledge/`: a generated `INDEX.md`, seven tier-1 summaries, and tier-2 topic files. Inside a stage, the per-stage Knowledge Brief comes first. Otherwise, agents read `INDEX.md` for orientation, then the tier-1 summary for their area, then only the topics they touch; a specific question is pulled with `loom knowledge context --query`, which returns the matching sections quoted — so the base can grow without every session paying to load it.

Knowledge lives in `doc/loom/knowledge/`; agents write it through loom, and `loom knowledge sync` refreshes `INDEX.md` and rebuilds the derived retrieval artifacts after the tree changes. Details: [Knowledge System](#knowledge-system).

### Cost control by construction

Loom's savings come from **delegation, not downgrade**:

- **Orchestration's model and effort come from the stage type's default** — every stage's main agent plans, decomposes, fixes what the gate reports, and commits, the judgment-heavy work that is worst to economize on — and both are overridable, in `[models]` in either config file or per stage; see [Model Allocation](#model-allocation).
- **Delegation is a cost decision, tokens times model tier.** A stage's main agent makes a change itself only when it is at most 20 lines in at most 2 files it has already read, needs no further exploration, and one command proves it; a Fable main session delegates even those. A stage main session that edits past that limit gets a one-time advisory from the PostToolUse hook; it warns and never blocks. Sessions that assign their own workers spawn by agent type at the cheapest capable tier. `loom-software-developer` runs on Haiku at effort `high` and is the default for a brief that settles every decision. Pass `effort: medium` for mechanical edits. `loom-software-engineer` runs on Sonnet at effort `medium` for pieces that need open-ended exploration or are too large to brief in detail. Pass `effort: high` to debug or converge failing tests. `Explore` runs at `effort: medium`, on Haiku to locate (the default when no model is passed) and on `model: sonnet` to read behaviour. Main sessions on Opus or Fable delegate codebase sweeps. Pass Fable explicitly for visual or UI design and extremely challenging algorithmic design. Opus at effort `medium` handles architecture across modules, new algorithms, concurrency and distributed systems, security-sensitive code, and bugs of unknown cause. Outside the queue, a failed Opus attempt can be respawned at `effort: high` with every attempt in the brief. Route visual or CSS fixes and mainstream feature code to a cheaper tier. Outside the queue, review fixes return to the Sonnet or Haiku tier that wrote the code and escalate after a failed fix. A Claude fix worker handles review fixes on code a native worker wrote. A fix request starts on Sonnet, or on Haiku with `--mechanical`. Codex and agy are lanes a plan names per unit, never a default or first choice: Claude keeps open-ended exploration across modules, unknown-cause debugging, failing-test convergence, verification, review and planning, and a native lane takes straightforward, well-specified implementation, including a bounded exploratory piece: one that explores an unfamiliar path inside the files it owns, using the navigation kit, with pinned interfaces, an equivalent sandbox and mechanical acceptance. GPT-6.1 Terra takes implementation, integration tests, boilerplate, scaffolding and simple unit tests; GPT-6.2 Sol takes a substantial well-specified unit; GPT-6 Luna takes mechanical work only; GPT-6.3 Astra runs when the lower tiers fail the piece, or when the user or the plan asks. A top-rung unit moved to agy starts on gemini-4-carbon; one moved to Codex starts on Sol. The daemon starts every unit on its lane; the stage's main agent never starts a native worker. The codex tiers are licensed only on stages listing codex in `implementers` (the list order carries no routing meaning), and require the `codex` CLI and a qualified worker boundary. If Codex workers are unavailable, `loom run` prints an advisory warning and continues. The daemon places a first attempt on an unavailable lane on another licensed provider with room, on Claude when none can, and a retried unit straight on Claude; a unit waits while Claude has no room. `loom usage --quota` prints each provider's fresh quota windows under `## Model Budget`; the daemon moves new eligible units to another licensed provider when a window passes `ceilings.shift_percent` (see [Admission and ceilings](#admission-and-ceilings)).
- **The gate runs itself.** In a `standard` stage the daemon starts the gate when the last worker returns; after a fix only the checks that failed run again, and a check that passed is not run again in the stage attempt. The orchestrator reads it with `loom check <stage-id>`, which runs nothing on an unchanged tree (`--rerun` runs every check); the check prints a per-criterion summary, the failing output and the recorded causes that match it, and writes full logs to files. `loom check <stage-id> --criterion <n>` selects criteria and `--static` runs the tree-reading gates alone. The orchestrator delegates the fixes and commits. An `integration-verify` stage keeps its own gate, which the daemon starts with the session.
- **Signals are built for cache reuse.** Each signal is a four-section layout with a per-stage-type stable prefix that is byte-identical across sessions, so the large doctrine block is a cache hit rather than a re-read.
- **The orchestrator's rulebook loads when it is needed.** Delegation, briefs, file ownership, waiting on subagents and commit timing live in the `loom-orchestration` core skill, which a session loads before it fans out; the installed `CLAUDE.md` keeps the hard stops and a pointer. The `SubagentStart` hook delivers the subagent preamble to every typed subagent, so an orchestrator no longer pastes it.
- **Context budgets prevent compaction**, which is the expensive failure: an uncached re-read that costs more and produces worse work.
- **Tiered knowledge and a skill index** keep the working set small — at most 5 matched skills are injected per stage, out of 76 installed.
- **Worker queue and manual waits.** In a stage with units, `loom subagents watch --queue` names the Claude units the session spawns. Exit 7 means the queue is drained. Integration verification and knowledge sessions that assign their own workers can use foreground `Agent` calls or one background `loom subagents watch` with a `--worker claude:<agent-id>` selector per background worker. A worker whose transcript records `SubagentHandback` counts as finished even when its stop record never arrived. The poll guard counts repeated `loom subagents list` calls. A whole-file read that another agent of the session already requested is advised once, from the session's ledger of requested reads, which records an attempt and proves no delivery. An agent's first whole read of a large file is denied once with an outline (the [read gate](#read-gate), switchable with `[hooks] read_gate = false`).
- **Consumption is measured, not assumed.** `loom usage` reports Claude, Codex and agy separately, from provider-native telemetry and loom's own journal of agy workers, and `loom usage --compare` judges a candidate policy offline against paired runs. A token-proxy gain alone never counts as a subscription saving, and any quality regression, or a latency regression beyond a declared tolerance, rejects the candidate; see [the evaluation contract](doc/loom/knowledge/architecture/token-accounting-and-receipts.md#offline-comparison-loom-usage---compare).

Per-stage `model`, `reasoning_effort`, and `ultracode` fields let you override any of this explicitly.

### Parallel execution and progressive merge

Stages form a dependency DAG; everything independent runs at once, each in its own worktree (`.worktrees/<stage-id>`, branch `loom/<stage-id>`). Completed stages merge back progressively under a file lock, and a conflict confined to regenerated paths is resolved by running the declared commands in a scratch checkout, and any other real conflict starts a resolution session in the stage's worktree rather than stalling the run. Loom never merges inside your checkout: it computes the merge off to the side and only fast-forwards the target branch, keeping your uncommitted changes unless they overlap what the merge touches.

### Crash recovery and liveness

All orchestration state is plain files in `.loom/work/`, so nothing is lost when a process dies. The daemon polls every 5s, tracks PID liveness and per-session heartbeats, flags hung sessions after 300s and parks stalled stages for a person (see [Startup Checks and Stalled Stages](#startup-checks-and-stalled-stages)), and classifies failures across ten types into retryable (exponential backoff) and needs-diagnosis. Tool-call telemetry drives a stuck-session signal when a session's recent calls are overwhelmingly failures. Orphaned sessions are recovered on daemon restart.

A stage completes only when the daemon's host job verifies the committed tree and the daemon applies the result; a session's own report is never the evidence. A passing run from a session that is no longer running is rejected and a failing one ignored, so the successor session runs its own completion. Each session records why it exited — completed, crashed, context ceiling, stalled, operator stop, criteria blocked, or replaced — and `loom status`, `loom status --live`, and the web dashboard surface a completion-pending or blocked state with that reason ahead of generic activity.

### Sandboxing and plan hardening

Plan-level defaults and per-stage overrides control filesystem reads/writes, network domains, and permission mode for the agent session, and commands loom runs from your plan get a rebuilt, allowlisted environment so they cannot read ambient credentials ([Sandbox Configuration](#sandbox-configuration)). Before you spend anything, `loom plan verify` validates a plan with no side effects — running the same sandbox validation that would otherwise only fail at `loom init` — and `loom pressure` hardens it through adversarial review rounds run by two different model families. A sandboxed session's own writes are confined the same way: it cannot touch loom's state, hooks, or config directly, and the handful of legitimate exceptions go through a one-shot request the daemon applies ([Session State Confinement](#session-state-confinement)).

### Human-in-the-loop where it matters

Thirteen stage states make "needs a person" an explicit outcome rather than a hang: `WaitingForInput` (raised automatically when an agent asks a question), `NeedsHumanReview` (including a v2 contract freeze refused four times), `Blocked`, `MergeConflict`. Operators get `loom stage hold/release/skip/retry/human-review`, and an agent that believes a criterion is wrong can escalate with `loom stage dispute-criteria` instead of quietly weakening it.

## Installation

Loom is under active development. Signed binaries are published for Linux x86_64 and macOS Apple Silicon; every other platform builds from source with the Rust toolchain installed.

### Prerequisites

| Tool                       | Needed for                                                          | Required?                                                                               |
| -------------------------- | ------------------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| Rust toolchain (`cargo`)   | building the `loom` binary                                          | only when building from source                                                          |
| `git`                      | worktrees, merges, crash reports                                    | yes, 2.40 or newer; `loom run` refuses older versions                                   |
| `claude` (Claude Code CLI) | every orchestrated session                                          | yes                                                                                     |
| `jq`                       | loom's shell hooks parse the Claude Code hook payload with it       | yes; `install.sh` and `loom run` refuse to proceed without it, `loom repair` reports it |
| `minisign`                 | verifies downloaded release binaries before execution               | required for release downloads; install with `brew install minisign` or `sudo apt install minisign` |
| `rg` (ripgrep) and `fd`    | the installed CLAUDE.md steers agents to these over `grep`/`find`   | recommended; `install.sh` and `loom run` warn when missing                              |
| `tmux`                     | every orchestrated session runs in a detached tmux server           | yes; `loom run` refuses to start without it, `loom init <plan>` warns                   |
| `sccache`                  | shared dependency compiles across stage worktrees                   | optional                                                                                |
| `codex` CLI                | the codex implementer lane and the second review of `loom pressure` | optional                                                                                |
| `agy` (Antigravity CLI)    | the agy implementer lane, the agy review of `loom pressure`, and the agy backend of `loom ask` | optional; sign loom in once with `loom agy login` |

### Signing in

`loom run`, the planner and `loom knowledge bootstrap` work with every way Claude Code signs in: a claude.ai login, an API key or token in the environment (`ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN`) or a cloud provider. The key reaches `claude` and not the commands an agent runs in the sandbox. Where a login works without the variables, sessions use the login. Restart `loom run` after changing the login or rotating a key.

### Install script

```bash
curl -fsSL https://raw.githubusercontent.com/cosmix/loom/main/install.sh | bash
```

This downloads the signed release binary for your platform to `~/.local/bin/loom`, then installs Loom's agents, skills, commands, hooks, and orchestration rules into `~/.claude/`, `~/.codex/` and `~/.gemini/` (agy, the Google Antigravity CLI) from the assets embedded in that binary. Codex asks you to review new or changed non-managed hooks with `/hooks` before they run.

The installer requires an independently installed `minisign` and verifies the release against its pinned public key before executing it. It validates the staged executable before atomically replacing `loom`, retaining the previous executable at `~/.local/bin/loom.previous` for recovery.

### Build from source

Required on Linux ARM64 and for development; run tests with `/usr/bin/python3 scripts/run-rust-tests.py` as described in [the testing guide](doc/testing.md):

```bash
git clone https://github.com/cosmix/loom.git
cd loom
bash ./dev-install.sh
```

`dev-install.sh` builds an optimized development binary (`cargo build --release`) with LTO disabled, 16 codegen units, incremental compilation, and one Cargo job per available CPU. Set `CARGO_BUILD_JOBS=4 bash ./dev-install.sh` to limit concurrency. These settings apply only to this script; ordinary release builds retain fat LTO and one codegen unit. The first dev install rebuilds affected artifacts; subsequent builds reuse the incremental cache.

It then runs `install.sh`, which installs `loom-*` prefixed agents and skills (non-destructively, preserving user customizations), hooks, and configuration into `~/.claude/` and the CLI binary to `~/.local/bin/loom`. Orchestration rules are written directly to `~/.claude/CLAUDE.md` (existing file is backed up).

`install.sh` takes an optional `--skills core|all` flag (default `core`): `core` installs a small set of always-loaded core skills to `~/.claude/skills/` and catalogs the rest under `~/.claude/loom-skill-catalog/`, loaded on demand; `all` installs every loom skill directly to `~/.claude/skills/`. Codex gets the same split under `~/.codex/`, and agy under `~/.gemini/config/skills/` and `~/.gemini/loom-skill-catalog/`.

### Project hook wiring

`loom init` installs and configures project hook wiring automatically. For an existing repo that is missing Claude Code hook setup, run `loom repair --fix`.

### Platform Support

- Linux x86_64: primary development and full CI test runs; signed release binary
- macOS (Apple Silicon): supported for build/terminal integration; native Codex workers run under a Seatbelt boundary when the host passes their qualification probes (see [Native Codex workers](#native-codex-workers)); the agy lane is measured on Linux only and untested on macOS; CI does build-only verification; signed release binary
- macOS (Intel): builds from source; no release binary is published
- Windows via WSL2: supported — WSL2 runs the Linux x86_64 binary unmodified. Install tmux inside WSL — see [Running under WSL](#running-under-wsl). Native Windows, outside WSL, is unsupported.
- Linux ARM64: builds from source; no release binary is published yet
- Headless (SSH, no terminal emulator): supported, since every session runs in a detached tmux server — see [Terminal Sessions](#terminal-sessions)

### What Gets Installed

| Location                               | Contents                                                                          |
| -------------------------------------- | --------------------------------------------------------------------------------- |
| `~/.claude/agents/loom-*.md`           | 7 specialized subagents (per-item, non-destructive)                               |
| `~/.claude/skills/loom-*/`             | 10 core domain knowledge modules, always loaded (per-item, non-destructive)       |
| `~/.claude/loom-skill-catalog/loom-*/` | 66 more domain knowledge modules, loaded on demand (`--skills core`, the default) |
| `~/.claude/commands/*.md`              | Loom slash commands (`/pressure`, `/address`, `/distill`)                         |
| `~/.claude/hooks/loom/`                | Embedded lifecycle and guardrail hooks + shared libraries                         |
| `~/.claude/CLAUDE.md`                  | Orchestration rules                                                               |
| `~/.codex/skills/pressure/`            | Codex pressure-testing skill (`$pressure`)                                        |
| `~/.codex/hooks/loom/`                 | Loom hook assets used by Codex-native registrations                               |
| `~/.codex/hooks.json`                  | Non-destructively merged Codex hook registrations                                 |
| `~/.codex/skills/loom-*/`              | Core skills and the slash commands as skills (`$loom-address`, `$loom-distill`)   |
| `~/.codex/loom-skill-catalog/loom-*/`  | Domain skills for Codex, loaded on demand                                         |
| `~/.codex/AGENTS.md`                   | Codex navigation and execution doctrine                                           |
| `~/.gemini/config/skills/loom-*/`      | Core skills and the slash commands as skills for agy                              |
| `~/.gemini/loom-skill-catalog/loom-*/` | Domain skills for agy, loaded on demand                                           |
| `~/.gemini/GEMINI.md`                  | The same doctrine for agy                                                         |
| `~/.local/bin/loom`                    | Loom CLI                                                                          |

## CLI Reference

### Primary Commands

```bash
loom init <plan-path> [--clean]
loom run [--manual] [--max-parallel N] [--foreground] [--watch] [--no-merge]
loom status [--live] [--compact] [--verbose] [--web [PORT] [--host HOST] [--terminals]]
loom stop
loom resume <stage-id>
loom check <stage-id> [--suggest] [--no-cache] [--rerun] [--criterion <n>]...   # without --criterion, a frozen standard stage also runs its contracts after the goal-backward checks; the results of a version 2 standard or integration-verify stage's gate are recorded for the stage attempt, and a --criterion re-check replaces only the results it ran; --rerun runs every check again
loom check <stage-id> --contracts [--replacement <frozen-file>=<path>]...   # Plan version 2: run the stage's contracts; with --replacement, trial an edited copy of a frozen file
loom check <stage-id> --static   # Run only the gates that read the tree (wiring, reachable, unwired files, duplicate symbols, knowledge, frozen-file hashes, test integrity); exempt from the check timing refusal; exits non-zero on a gap
loom check <stage-id> --criterion <n> --at-base   # run the criterion against the stage's base commit as a host job and record the result as base evidence (needs --criterion; not with --contracts)
loom test [--timeout-secs <n>] -- <command>...   # Run one test command as a host job in the stage worktree, under the gate's confinement; prints what the gate would read
loom pressure <plan-path> [--rounds N] [--claude-model M] [--claude-effort E] [--codex-model M] [--codex-effort E] [--agy-model M] [--agy-effort E] [--address-model M] [--address-effort E] [--dry-run]
```

When `loom run` stops — every stage settled, or interrupted by `loom stop` — it prints stages by outcome: `Completed`; `Failed` (`Blocked`, `MergeConflict`, `CompletedWithFailures`, `MergeBlocked`, `NeedsHumanReview` — terminal, needing intervention); `Unfinished` (`WaitingForDeps`, `Queued`, `Executing`, `WaitingForInput`, `NeedsAdjudication` — still in progress when the run stopped); and `Needs Handoff`. The run succeeds only when `Failed`, `Unfinished`, and `Needs Handoff` are all empty.

`loom pressure` hardens a plan before you run it by combining two external agents over `--rounds` rounds (default 1, or `pressure.rounds`). Each round runs both pressure-tests in parallel: Claude `/pressure` edits the plan in place in the foreground (you watch it live), while Codex `$pressure` writes an independent review next to it (`codex-<plan>.md`) in the background (its output is captured to a temp log to keep the terminal clean). Once both finish, Claude `/address` folds the review back in. Claude stays interactive and auto-closes when done; Codex runs from the repo root. A Claude step or Codex review that shows no progress for `pressure.step_timeout_secs` seconds (default 1800; Claude transcript growth, Codex log growth and terminal input count as progress, so a session you are using is never stopped) is killed, the run exits non-zero, no `## Pressure tests` record is written, and running `loom pressure <plan>` again resumes. Requires the `claude` CLI on PATH. The agy review runs when the agy lane is available (the agy CLI is found, `loom agy login` is done and the native worker boundary qualifies on the host) and the plan file is inside the repository; for a plan outside the repository the run prints `agy review skipped: <reason>`, and on a host without the agy lane it prints no agy line. `/address` runs when at least one of the Codex and agy reviews was written. When neither Codex (the `codex` CLI or its pressure skill in `~/.codex/skills/pressure/` is missing) nor agy runs, the run is Claude-only: each round is `/pressure` alone, no `/address` runs, and the terminal, the dry run and the record say so. When a reviewer runs but leaves no review, for example because its model is unavailable to the account, `/address` is skipped for that round only if no reviewer wrote one, and the record names the round. `--dry-run` prints the exact commands without spawning anything.

Each of the three steps spawns with an independently selectable model and reasoning effort: `--claude-model`/`--claude-effort` for `/pressure` (model accepts `haiku`, `sonnet`, `opus`, or `fable`; effort accepts `low`, `medium`, `high`, `xhigh`, or `max`), `--address-model`/`--address-effort` for `/address` (same value sets), and `--codex-model`/`--codex-effort` for `$pressure` (model accepts `gpt-6.3-astra`, `gpt-6.2-sol`, `gpt-6.1-terra`, or `gpt-6-luna`; effort accepts `low`, `medium`, `high`, or `xhigh` — no `max`, that value is Claude-only). Absent a flag, each key falls back independently: the project config's `.loom/work/config.toml` `[pressure]` section first (if it sets that key), then `~/.loom/config.toml` (`loom config -k pressure.claude_model <value>`), then its built-in default. Both pressure review steps default to effort `high`. `--rounds` resolves the same way: the flag, then the project `[pressure] rounds`, then `~/.loom/config.toml` (`loom config -k pressure.rounds <n>`, at least 1), then 1. `[pressure]` resolves per key, so a project section that sets only `claude_model` still lets `codex_effort` fall through to your user config. `--agy-model`/`--agy-effort` select the agy review's model (`gemini-helium`, `gemini-4-neon` or `gemini-4-carbon`) and effort (`low`, `medium`, `high` or `xhigh`; `gemini-4-carbon` stops at `high`) and resolve the same way through `pressure.agy_model` and `pressure.agy_effort`. The agy review runs read-only inside loom's worker boundary; loom saves its answer to `agy-<plan file name>` in the plan's directory, beside the Codex review's `codex-<plan file name>`, and `/address` folds in whichever review exists.

When the codex model is unavailable to the account (codex rejects it as not supported or not found), `loom pressure` retries with the same family's nearest newer version first and then the nearest older one, never another tier; every listed family currently has one model, so no fallback is tried. The fallback notice prints after the Claude session ends. When no model in the family is available, the terminal names the model, the round continues without a Codex review, and its `/address` is skipped unless an agy review was written.

A run that finishes all its rounds appends one line to a `## Pressure tests` section of the plan (created after the plan's `END loom METADATA` marker when missing): the date, the Claude model, the Codex model that wrote each round's review, the round count, and whether the review was addressed. A Claude-only run records `Claude review only (Codex not installed)` in place of the Codex model. A stopped or failed run writes no record, and neither does a run whose plan moved or was replaced while it ran. The planning app's pressure dialog runs the same pipeline and writes the same record.

| Key                       | Default       |
| ------------------------- | ------------- |
| `pressure.claude_model`   | `opus`        |
| `pressure.claude_effort`  | `high`       |
| `pressure.codex_model`    | `gpt-6.2-sol` |
| `pressure.codex_effort`   | `high`       |
| `pressure.agy_model`      | `gemini-4-carbon` |
| `pressure.agy_effort`     | `high`       |
| `pressure.address_model`  | `opus`        |
| `pressure.address_effort` | `high`        |

`loom status --live` renders a live ledger dashboard: one row per stage across nine columns (STATE, STAGE, DEPENDS ON, MODELS, ACTIVITY, CONTEXT, TOKENS, TIME, MERGE), all shown from 132 cells wide. MODELS lists the orchestrator's own model first, then the models any subagents it spawned ran on. Columns drop in priority order as the terminal narrows; below a 64x16 (columns x rows) terminal a notice replaces the dashboard entirely. Press `?` to toggle a legend overlay explaining every state icon, and `t` to toggle a per-agent token pane. When Claude or Codex quota data is available, a footer line above the legend shows a percent bar and reset countdown for each, and for agy once it has a reading.

**Token flow.** A daemon thread reads the transcripts of stage sessions, Claude subagents and native Codex workers, and loom's own journal of native agy workers, every 5 seconds and tracks how many tokens the run spends. "Fresh" tokens are input plus cache writes plus output; cache reads count only in the cache-hit percentage. Totals are also kept per model and reasoning effort. The web dashboard shows a TOKENS rail in the header (fresh per minute, plan total and cache hit, with no sparkline), a Token flow panel with a by-model pie, legend and totals table, a TOKENS column in the ledger, a trace on each stage card and a Tokens section in the stage dialog whose chips each carry a 30-minute trend. In that section, a subagent spawned by another subagent is indented under it and names it ("spawned by"), and the spawning lane shows "team of N", its direct members; the terminal ledger has the TOKENS column, a plan summary in the header and the `t` pane, which ends in a by-model block. Beside the Claude five-hour quota meter, a label such as "~2h07m left" or "lasts to reset" estimates when the window runs out at the last 30 minutes' pace. The numbers come from local transcripts, so they are a lower bound: compaction and auxiliary calls may be missing. On macOS, the tracker fills in a Codex worker's past minutes after its rollout reaches the host sessions directory.

**Finished plan.** When every stage is done, the daemon counts the run's last token usage, archives one statistics record under `~/.loom/stats/plans/<plan id>.json` (kept by `loom clean`; `LOOM_HOME` moves it) and the live view switches to a PLAN COMPLETE screen: wall and execution time, token totals, a per-stage phase timeline (contract, executing, adjudication, retry, waiting) and a per-model table. It also totals the time spent in the verification gate, with the number of gate runs and how many failed; the web timeline's tooltip gives each stage's figure and its slowest criteria. Gate runs cut off by a daemon stop or restart are not counted. Scroll it with the arrow keys (or `j` and `k`); `q` leaves. After the daemon exits, `loom status --live` shows the saved report from the top. The web dashboard shows the same report as a dialog over the shell, with the timeline described in text for screen readers.

**Statistics export.** `loom stats export --out <file>` writes one JSON file from the archive of finished plans: the loom version, the operating system family, the ceilings in force, and per plan its stage counts by type, durations, gate counters, review rounds, workers by lane and tier and detected languages. Every label comes from a fixed list; the file holds no plan, stage or project name, path, command or time of day. It never replaces an existing file, and loom sends nothing: you send the file if you choose.

`loom status --web [PORT] [--host HOST] [--terminals]` serves the same ledger in the browser, alongside a dependency-graph view of the plan and a statistics view over every finished plan on the machine — see [Web Dashboard](#web-dashboard).

### Plan Commands

```bash
loom plan [--port <PORT>] [--host <HOST>] [--no-open]    # Serve the feature planner for this repository; see Feature Planner
loom plan --hosted [OPTIONS]                              # Serve it to a team; see Hosted Planner
loom plan verify <plan-path> [--strict] [--json] [--no-color] [--dry-run]
loom plan check [--json]
loom plan refs <path>[#anchor] [--json]
loom plan hook <event> --session-dir <dir>              # Hidden internal PreToolUse path guard run by Claude Code for planning sessions; not run by hand
loom plan summary brief <IDS>... [--note <NOTE>]         # Claim summaries and print rebuild briefs
loom plan summary seal <ID> [--force]                    # Validate and save a draft
loom plan summary status [--json]                        # List summary states
loom plan summary release <IDS>...                       # Release claims
loom plan findings set --feature <f> --ids F-1,F-2 --status open|dropped|closed [--reason <text>]    # Reopen, drop or close findings; closed needs a reason
loom plan findings add --feature <f> --text <text> [--where <path[:line]>] [--importance high|normal|low]    # Record a new finding and print its id
```

Bare `loom plan` starts the planning app for the current git repository and prints a URL with an access token. It opens the URL in a browser unless `--no-open` is given, the session is over SSH, or Linux has no display. By default it binds to `127.0.0.1`, starting at port 7272 and trying the next port if that one is in use. `--host` selects the bind address; `--port` binds exactly the given port, with `0` asking the OS for a free port.

File mode in the planning app browses the repository's `doc/` tree: it renders Markdown documents (raw HTML is shown as text and images as links), searches them, shows diffs against `HEAD` or a chat turn, and edits and saves plain `doc/` documents in a CodeMirror editor. Saving needs the authoring seat, refuses a document that changed since you opened it (you merge the current text), and validates a plan before it writes unless you choose "Save with errors". Plans that are running or done, knowledge files and the summary store are read-only.

Concept mode is the reading view over the summaries in `doc/loom/summaries/`. The Product spec group (`/product`) opens on a product overview: a colour-keyed row of document chips, then the overview's sentences, each marked with the colour of the document it cites. The Plans group opens the metaplan page (`/metaplan`); `/engineering` and `/run` redirect there. A chip opens that document's summary page (`/product/<doc>`, `/engineering/<slug>`). Opening a sentence expands it in place to the summary sentences it cites, and opening one of those shows the source passages it rests on; a passage header links into file mode, and Fold all or folding a run closes what you opened. A summary whose sources changed since it was built shows dashed marks at once and refreshes where you stand: an open run stays open when the source sections it rests on survive, and leaves a note where it had to fold. Open runs are kept for the browser session, not in the URL. Keys: `j`/`k` or the arrows move between sentences, `Enter` or `→` opens the focused sentence, `Esc` or `←` folds the innermost run, `f` opens file mode at the first source section, `d` opens the summary page of the sentence's first document, `a` attaches the focused sentence to the next chat message, `g p` opens the product overview and `g e` opens the metaplan. The "build" and "start" offers on empty pages start a chat; see the next paragraph.

The chat panel is the conversation with the planning Claude Code session. It sits beside the page on wide windows and opens as a sheet on narrow ones; `c` moves focus to the message box. On a feature, an offer on an empty page or the New chat control starts another chat beside the ones listed, and End chat closes one; ended chats stay readable. Elsewhere the panel holds one session, and New chat asks before it replaces a running one. Sending, interrupting, stopping and ending need the authoring seat. Attach a passage or a summary sentence to the next message (up to ten); each attachment shows as a chip, is cut to 2,000 characters and is marked changed when the document changed after you selected it. A message may be up to 100,000 bytes with its attachments. An idle chat that is waiting on background agents or shells shows "Waiting on N background tasks" under its title, and a button opens the list with each task's state, time and, for agents, model and token rate. Typing `/` opens a list of the session's skills and commands; commands that only work in the terminal are shown disabled with the reason, and the rest are sent as typed. Each chat's draft and attachments are kept in this browser's local storage, per project. When Claude asks for permission, a card appears in the panel; `y` and `n` answer while the pinned card has focus. Each turn lists the documents it changed. Restore writes a file back to its text from before the turn through the same save path as the editor, so it refuses while a turn runs, for a file that two overlapping turns both changed, and when the turn created or deleted the file, and if you edited the file after the turn it opens the editor so you can merge. A viewer without the seat can use Send to author on a selected passage: the holder gets a card to attach or dismiss, at most 20 wait at once, and they are dropped when the seat changes hands. A document that changed since you last looked is marked with a dot in the tree and on its chips, and the header lists them; compare against a commit or ref, or mark everything seen. That checkpoint is also kept in local storage.

The planning server rebuilds out-of-date summaries itself, one summary session at a time. Up to five summaries rebuild without asking; when more are out of date, the header's summary status opens a "Rebuild all?" question and starts nothing until you answer. "Not now" remembers the declined summaries until a rebuild button for them is pressed or they are current again. Nothing starts during an authoring turn or in read-only mode, and a summary that a session leaves unsealed twice is marked failed instead of rebuilding forever. The summary panel in the header lists the running rebuild and shows the last rebuild's token cost, token totals for today and the last seven days, and the shared quota meters; the cost of each rebuild is appended to `summary-cost.jsonl` in the runtime directory, and the estimate before a rebuild comes from that log, falling back to fixed starting figures until it has lines. With `plan.summary_backend` set to `codex`, each batch runs as one background `codex exec` job in the workspace-write sandbox, which can write outside the project only to `drafts/` and `claims/` in the runtime directory; the running rebuild shows the job's log path in place of a tmux attach link, and the job records no cost.

Only one planning server runs per project. A second invocation exits non-zero and prints the running server's URL, or asks you to retry if it is still starting. Runtime state lives under `~/.loom/plan/<project-key>/`; no `loom init` is needed. If tmux, Claude Code, its login, or the Linux sandbox prerequisites are missing, the app starts read-only and reports how to fix them.

Each Claude Code session of the planning app runs in its own tmux server named `loom-plan-<id>` (the chat names it), and you can watch it read-only with `tmux -L <socket> attach -r`. The server runs in the foreground after browser tabs close. The first Ctrl-C stops new sessions and messages and waits for running sessions to finish writing; a second Ctrl-C exits at once.

`loom plan verify` validates a plan file without touching `.loom/work/` or requiring a git repo. It runs the same fatal validation as `loom init` (schema errors, unknown or retired fields at every nested policy layer, duplicate IDs, unknown dependencies, path safety) plus advisory warnings (structural issues, a stage without a `summary`, a missing knowledge-bootstrap stage when the repository's knowledge tree is missing or holds only the scaffold, sandbox gaps). A retired top-level `truths` block is rejected; move behavioral commands to `acceptance`. It additionally rejects requirements a sandboxed stage cannot satisfy — an `allow_write` grant under `/tmp`, or one missing on the host that loom does not create when it starts the stage (a file, a loom or Claude Code control surface, a path with an unset variable, a directory you may not create), a `TMPDIR=<absolute path>` override, a hardcoded `/tmp/` path, and a `mkdir`, `touch` or output redirect aimed outside the worktree in `acceptance`, `setup`, `wiring_tests`, `before_stage` or `after_stage` commands — because the stage sandbox already provides a writable `$TMPDIR`. It rejects commands that cannot mean what they say inside a sandbox — an exit status masked by a final `|| true`, `|| :`, `|| exit 0` or `; true`, `HOME` assigned from a variable or substitution, and a bare `mktemp -d` — and warns on network tools, reads of `doc/plans/`, `rg -r`, and hardcoded `/tmp/` paths. A single `rg` or `grep` acceptance criterion that already passes at `HEAD` earns a `baseline` warning, since it cannot tell a stage that did its work from one that did nothing. A stage's `skills:` list is checked against the skill index: an empty, duplicate or unknown name is an error. It also checks each stage's claims against the tree: a backticked path holding a `/` must exist at the base, sit under a unit's `owns`, or be a declared contract, harness or regenerated path; a unit's `creates` symbols must be new and its `changes` symbols must exist; every tracked file that holds a changed symbol must be owned by a unit or listed under the stage's `waive` with a reason, and a `consumers` bucket lists those files for each changed symbol. Short common names are written qualified (`store.load_store`, `store::load_store`, `Store#load`). At stage start the daemon checks the claims again and holds a unit that fails; `loom stage units amend` corrects it. It prints the plan's shape: the number of implementation stages, the depth, the width of each level, the `loom run -p` value that runs the widest level at once, and the `files:` entries each dependency edge shares; the last line counts units on the floor lanes and units above them. A unit above the floor lanes with a blank `why`, or one whose facts say settled with risk none, and a `codex luna` unit without `mechanical: true` are warnings. A stage that depends on a stage that itself depends on an implementation stage needs a reason for that edge in its `dependency_why` key; a missing or blank reason, and a key that is no dependency of the stage, are warnings, and the shape block prints each reason beside its edge. `--dry-run` additionally runs the plan's `provision` entries in a checkout of HEAD, then every acceptance, after_stage and wiring_tests command once in that checkout under each stage's confinement and timeout; it needs a shell where loom can confine commands. It reports environment failures, timeouts, and refused binds on confined macOS runs without loopback (naming `sandbox.network.allow_local_binding`) as errors, an empty test selection as a note, a criterion that already passes as a note (a warning only when every acceptance criterion of a standard stage with no dependencies passes), and a plain failure as a note. It also warns when a `standard` stage's test command executed at least half of the tests that integration-verify's whole-suite run of the same runner and directory executed, for suites of 200 tests or more. A wiring pattern that starts with a definition keyword is an error in a version 2 plan and a warning in version 1. Exits 0 on success, non-zero on fatal errors; `--strict` promotes warnings to errors.

`loom plan check` prints the six-step checklist, current step, offers, and convention problems. It reads only files and needs no server. It exits 0 when there are no problems, 1 when there are problems, and 2 on an error such as running outside a repository. `--json` outputs the schema used by the planning app and sessions.

`loom plan refs <path>[#anchor]` lists the documents that link to a planning document or heading, name it in `Covers:` or `Implements:`, or hold its stub.

`loom plan summary` stores drafts and claims under `~/.loom/plan/<project-key>/` and needs no server. Seal refuses a summary claimed by another session. The commands exit 0 on success, 1 for a rejected seal, claimed brief, or refused release, and 2 for other errors.

### Stage Commands

```bash
loom stage complete <stage-id> [--session <id>] [--no-verify] [--force-unsafe --assume-merged] [--no-cache]   # --no-cache: run every criterion again and store the verified passes; LOOM_ACCEPTANCE_CACHE=0 bypasses the cache
loom stage block <stage-id> <reason>
loom stage commit <stage-id> -m <message>                                   # Relay the staged index for the daemon to commit and sign; wait with `loom request status <id> --wait 90`; outside a session it commits in-process only from a shell that can read `.loom/work/user.token`
loom stage reset <stage-id> [--hard] [--kill-session]
loom stage waiting <stage-id>
loom stage resume <stage-id>
loom stage hold <stage-id>
loom stage release <stage-id>
loom stage skip <stage-id> [--reason <text>]
loom stage retry <stage-id> [--force] [--context <message>]
loom stage merge [stage-id] [--resolved]
loom stage human-review <stage-id> [--approve|--force-complete|--reject <reason>]
loom stage units show <stage-id>                                              # Print the stage's unit claims record
loom stage units amend <stage-id> <unit-id> [--owns <path>]... [--creates <symbol>]... [--changes <symbol>]...   # Stage session: replace a held unit's claims; each flag replaces that whole list
loom stage dispute-criteria <stage-id> [--field acceptance|wiring|wiring-tests|artifacts|reachable] --criterion-index N --reason <text> [--evidence-commit <sha>] [--failure-output <path>]
loom stage dispute-findings <stage-id> --finding <id>... --reason <text>       # Plan version 2: challenge open review findings
loom stage dispute-contract <stage-id> [--contract <id>...] [--replacement <frozen-file>=<path>]... --reason <text>  # Plan version 2: challenge frozen contracts; --contract is required only when no --replacement is given, and loom adds every other contract a replaced file holds; one filing names every contract with the same cause; each --replacement pairs a frozen file with an edited copy outside the worktree (max 32 KiB each) that an accept writes in; a replacement is filed only after `loom check <stage-id> --contracts --replacement <frozen-file>=<path>` passed for the same bytes at the worktree's head
loom stage dispute-integrity <stage-id> --event <id>... --reason <text>       # Plan version 2: challenge a test-integrity event
loom stage dispute-criteria <stage-id> --field impact-tests --test <id>... --reason <text>  # Plan version 2: challenge failing impact-selected tests the stage did not cause
loom stage verdict <stage-id> --wait <secs>   # 1 to 540; run in the foreground with a longer shell-call timeout. After filing, wait for the filings to reach the daemon and for every open dispute of the stage to have an applied verdict; report a refused filing with the command to rerun, then print each ruling, the feedback and every amended criterion or re-frozen contract; prints `pending` at the timeout
loom stage adjudicate --stage <stage-id> --dispute <n> --verdict-file <path>
loom stage contracts freeze <stage-id> [--test <id>=<identifier>]... [--runner <id>=<adapter>]... [--cwd <id>=<dir>]...   # Plan version 2: freeze (contract writer); each flag repeats
loom stage contracts show <stage-id>                                          # Plan version 2: inspect the frozen contracts
loom stage contracts restore <stage-id> [--contract <id>]                     # Plan version 2: restore frozen contract files
loom stage review status|integrity <stage-id>                                 # Plan version 2: review rounds and open findings; the files due for review; the review budget; test-integrity events
loom stage admin-proof [stage-id] [--daemon-stop] [--no-verify] [--force-unsafe] [--assume-merged]
loom stage amend <stage-id> --field acceptance|wiring|wiring-tests|contracts|harness|artifacts|reachable --op replace|insert|delete --index N [--value <yaml|glob>] [--reason <text>]   # --value: a YAML body for every field except harness and artifacts, which take a plain glob verbatim (trimmed, never parsed as YAML, so do not quote it); an operator command, refused inside a stage session (`LOOM_WORKTREE_PATH` set): a stage disputes a wrong check instead
```

`loom stage human-review <stage-id> --force-complete` lands a stage parked in `NeedsHumanReview` without acceptance checks: it records the committed tip of `loom/<stage-id>` as the completion commit, replacing any earlier one, and merges it; it refuses a missing or zero-commit branch. `loom stage complete --force-unsafe` without `--assume-merged` records the same tip and leaves the stage unmerged: with auto-merge on (the default) a running daemon lands it, otherwise `loom run` does, and `loom stage merge <stage-id>` from the stage worktree is the manual route; the command prints which applies. `--no-verify` adds nothing to it.

`loom stage dispute-criteria` is the sanctioned way for an agent to challenge a criterion it believes is wrong or impossible, instead of quietly weakening it. The daemon writes `request.md` and moves the stage to `NeedsAdjudication`; the verdict is daemon-written and never authored by the agent. `loom stage adjudicate` records that verdict from the adjudication session; `loom stage admin-proof` mints a one-time proof for a privileged action, to hand to another process through `LOOM_ADMIN_PROOF` (operators' own commands authorize themselves); `loom stage amend` is the audited, operator-facing way to edit a stage's `acceptance`, `wiring`, `wiring_tests`, `contracts`, `harness`, `artifacts` or `reachable` array directly. See [Disputes, Adjudication, and Amendments](#disputes-adjudication-and-amendments).

### Stage Outputs

```bash
loom stage output set <stage-id> <key> <value> [--description <text>]
loom stage output get <stage-id> <key>
loom stage output list <stage-id>
loom stage output remove <stage-id> <key>
```

### Knowledge / Memory

```bash
loom map [--outline <path>] [--find-all <symbol|id>] [--impact <symbol|path|id>] [--callers <symbol|id>] [--callees <symbol|id>] [--references <symbol|id>]
         [--window <id>] [--window-lines <n>] [--limit <n>] [--path <prefix>] [--lang <dialect>] [--evidence <classes>] [--json] [--timings]
                                                                # Query the derived source graph: outlines, symbol lookup, impact, direct callers/callees/references with call sites, exact source windows
loom map --census [--root <dir>]...                             # Report what the graph can and cannot see: eligible, excluded, vendored, generated and unsupported files, coverage by dialect
loom map --eval-edges <dir> [--thresholds <file>] [--json]      # Score labelled corpora against the published edge-quality thresholds (exit 1 on a failing threshold)
loom knowledge context --query <text> [--stage <id>] [--budget-tokens <n>] [--explain] [--json]  # Token-budgeted context pack for a question
loom knowledge update <file> [content]                        # Append a section to a tier-1 file or tier-2 topic (<category>/<slug>)
loom knowledge replace-section <file> <heading> [content]      # Rewrite one section's body in place, at whatever level it's found
loom knowledge delete-section <file> <heading>                # Remove a section and its nested subsections (a heading rename is delete-section then update)
loom knowledge annotate <target> [--state <s>] [--section <heading>] [--source <path>]... [--verified <rev|HEAD>] [--alias <name>]... [--blurb <text>]
                                                                # Set lifecycle state (whole file, or one `##` section), evidence sources, verified revision, aliases, or a topic's blurb
loom knowledge telemetry [--stage <id>] [--json]                # Summarise recorded context delivery, prompt briefs, abstentions and pulls
loom knowledge sync [--structural-only] [--json]              # Rebuild derived retrieval artifacts after editing knowledge
loom knowledge check [--strict] [--strict-evidence] [--baseline <file>] [--json]  # Report knowledge-base diagnostics (read-only; never opens the context store); --strict-evidence also fails on changed or unassessable declared sources; --baseline makes --strict fail only on structural issues the file does not record
loom knowledge check --write-baseline <file>                  # Record every current structural issue in <file> and exit 0, to adopt the size limits on a tree that cannot clear them yet

loom memory note <text> [--stage <id>]
loom memory decision <text> [--context <why>] [--stage <id>]
loom memory change <text> [--stage <id>]
loom memory question <text> [--stage <id>]
loom memory query <search> [--stage <id>]
loom memory list [--stage <id>] [--entry-type <type>]
loom memory show [--stage <id>] [--all]
loom memory resolve <event-id> --outcome <promoted|merged|discarded|deferred> [--target <file#heading>] [--reason <text>]
                                                                # Record how a captured note/decision/question was processed
loom memory pending [--stage <id>] [--group] [--strict] [--json]  # List notes, decisions, and questions that have no receipt; --group prints corrections (by target file and heading), mistakes, decisions, other
```

A plan's `.loom/work/` state is archived to `<main>/.loom/memory/archive/<plan-id>-<timestamp>/` when the plan completes; `loom clean`/`loom init --clean` are what actually delete it.

Plan completion, `loom clean` and `loom init --clean` copy `memory/` and `telemetry/` into the archive first. When archiving fails while the memory directory holds journals, `loom clean` and `loom init --clean` stop with an error naming the archive path and leave the state directory in place. Plan completion stops before the `DONE-` rename: the plan stays `IN_PROGRESS` with its state in place. A foreground `loom run` returns the error; under the daemon the run is reported as failed with `Finalization failure: <error>`. Fix the cause (the error names the path), then run the command again; for plan completion, run `loom run` again, which finds every stage merged and retries the completion step.

To distill a failed run, start the new plan with `loom init`, then, before `loom run`, copy the archived journals into its state directory: `cp <main>/.loom/memory/archive/<plan-id>-<timestamp>/memory/*.md .loom/work/memory/`. The new plan's knowledge-distill stage lists them in `loom memory pending --group` and curates them with its own; `loom memory pending --strict` then requires a receipt for each. Journals are named by stage id, so an archived journal whose name matches a stage of the new plan (`integration-verify.md`, say) becomes that stage's journal, and the stage's signal recites its entries.

See [Knowledge System](#knowledge-system) for how these fit together.

### Other Commands

```bash
loom review [--ai-summary]                                                   # Generate a code-review doc from stage memories; --ai-summary uses headless `claude -p`
loom usage [--since <duration|date|rfc3339>] [--until <rfc3339>] [--provider claude|codex|agy|all] [--project <path> | --all] [--stage <id>] [--plan <name>] [--windows 5h|week] [--json]
                                                                             # Report what agent sessions actually consumed, per provider (Claude and Codex are never summed), including peak resident context by scope in a `peaks` section (main vs subagent p50/p90/max, share above 250k and 400k tokens)
loom usage [--claude-root <dir>] [--codex-root <dir>] [--receipts-root <dir>] [--forward-receipts-root <dir>]
                                                                             # Read explicit telemetry roots. A supplied root never falls back.
                                                                             # --forward-receipts-root names the selected project's Loom state root containing native worker records and conflicts with --all.
loom usage --quota                                                           # Print each provider's fresh 5h and 7d quota windows; plan authors read it when choosing lanes
loom usage --compare <artifact.json> [--json]                                # Offline paired evaluation: exit 0 supported, 1 rejected, 2 inconclusive (doc/loom/knowledge/architecture/token-accounting-and-receipts.md)
loom usage --run-evidence <declaration.json> --project <dir> --since <rfc3339> --until <rfc3339> [--claude-root <dir>] [--codex-root <dir>]
                                                                             # Print one run's RunEvidence for --compare
loom stats export --out <file>                                               # Write one JSON file of anonymous statistics from the archive of finished plans; never replaces an existing file; loom sends nothing
loom ask --question <Q> --paths <P>... [--backend claude|codex|agy] [--model <M>] [--timeout-secs <N>] [--json]
loom ask --eval <cases.json> [--backend claude|codex|agy] [--model <M>] [--timeout-secs <N>]
                                                                             # Evaluation only: one-shot worker answers a question about named files; --eval scores a backend against a cases file (exit 0 at 90% accuracy)
loom subagents list | harvest [--id <id>] [--json]                           # One-shot diagnostics only: list shows liveness and, in its PARENT column and the --json rows' parent field, the agent that spawned each subagent (`-` in the table and null in JSON for one the main session spawned); harvest prints a terminal report (optionally one agent's); watch below waits for completion
loom subagents watch --queue [--timeout <secs>] [--json]
                                                                             # The stage session's wait on its unit queue, inside a loom stage only: exit 0 units are admitted (each is printed with the exact spawn values); 2 deadline; 4 another wait of the session exists; 5 no readable queue; 7 queue drained; 8 an entry needs a decision (a unit that is exhausted, undecided, cannot be started or is held)
loom subagents watch --worker <kind>:<id> [--worker <kind>:<id> ...] [--session <claude-parent-uuid>] --timeout <secs> [--json]
                                                                             # One owned wait, inside a loom stage only (needs LOOM_STAGE_ID/LOOM_SESSION_ID/LOOM_WORK_DIR): exit 0 all bound workers have fresh correlated success (a recorded `SubagentHandback` counts); 2 deadline passed; 3 worker failed/cancelled
                                                                             # kind is claude (spawned agent ID), codex or agy (a native unit id); exit 4 AlreadyWaiting/Busy (no second monitor)
                                                                             # Exit 5 identity/evidence unknown; --dir or no --worker is rejected with migration guidance; exit 6 bound worker hung: no Claude transcript growth or native provider progress past the stall budget
loom subagents start --unit-id <unit> --brief <absolute path> [--mechanical] [--check <command>]...
                                                                             # Stage main agent only. Asks for a fix on Claude; the id of an exhausted, undecided or cannot-start unit takes that unit over. Read the verdict with loom request status <id> --wait 90.
loom subagents probe --provider codex|agy                                    # The daemon runs it by itself at a provider's first unit; the user runs it again by hand, outside a stage session: it starts one short native worker with subagents enabled and records whether the provider reports what its children did and cost
loom subagents message --worker codex|agy:<unit> --invocation <id> --delivery steer|next-turn --message-id <id> (--text <text> | --file <path>)
                                                                             # Relays a steer or next-turn message to a running worker
loom subagents cancel --worker codex|agy:<unit> --invocation <id> --reason <text>
                                                                             # Relays a cancel inside a stage. An operator outside a session passes --stage <stage> in place of --invocation.
loom subagents status --worker codex|agy:<unit> [--stage <stage>] [--json]       # One-shot state of the unit's newest worker
loom subagents result --worker codex|agy:<unit> [--stage <stage>] [--full] [--json]
                                                                             # The worker's final report once it has ended
loom subagents release --stage <stage> --invocation <id>                     # Operator only. Records that a worker's processes are gone after an unverified stop
loom attach [stage-id]                                                       # omit the id for a tiled overview
loom sessions list
loom sessions kill <session-id...> | --stage <stage-id>
loom handoff [--stage <id>] [--session <id>] [--trigger <type>] [--message <text>]
                                                                             # Capture session state to a handoff file; stage and session default to $LOOM_STAGE_ID/$LOOM_SESSION_ID, --trigger defaults to manual
loom worktree list
loom worktree remove <stage-id>
loom graph
loom project detect [PATH] [--json]                                          # Per package: language kinds, the test runner loom would use (or unsupported), and the matching skills
loom hook user-prompt                                                        # UserPromptSubmit entry point; invoked by loom's hooks
loom hook run <name>                                                         # Run one built-in PreToolUse guard on the payload on stdin; invoked by loom's hook registrations
loom hook blocks [--since-hours N] [--by-rule]                               # Summarize the guard block ledgers in $LOOM_WORK_DIR/heartbeat (default 168 h): the 20 newest blocks, or with --by-rule counts per guard/rule by role
loom request status <id> [--session <id>] [--wait <secs>]                    # Plumbing: has the daemon applied a request relayed through the sandbox? <id> is printed after the originating command
loom skill-index                                                             # Plumbing: rebuild the skill keyword index the skill-trigger hook reads
loom repair [--fix]
loom clean [--all|--worktrees|--sessions|--state]                            # runs from any subdirectory of the main checkout, refuses inside a stage worktree; --state and --all refuse while the target branch is held (see loom target)
loom target status                                                           # Accepted tip, current tip, attestation state, hold reasons and the review and restore commands
loom target accept --to <commit>                                             # Accept the target's current tip after review; refuses inside a loom session
loom update
loom config [-k <key> [<value> [--project]] | --list | --print]              # Read or write loom's configuration; bare in a terminal it opens the settings screen (see Configuration)
loom docs show                                                               # The docs root in force, the step that chose it and the docs.root preference (see Docs root)
loom docs move <root>                                                        # Rename the docs tree to another top-level directory and stage the move; never commits (see Docs root)
loom install-assets [--skills core|all]  # Install loom's agents, skills, commands, hooks and doctrine files into ~/.claude, ~/.codex and ~/.gemini; see Install script below for what --skills core|all installs where
loom completions [<shell>] [--install]
```

`loom usage` also prints an **Attribution** section: an estimate, per session, of where cost went by what entered the context (`read:skill`, `read:knowledge`, `read:source-other`, `bash:*`, agent reports, and so on), the startup context each agent type begins with, and a residual that is reported rather than hidden. It is an estimate from transcripts, not a provider measurement, and it overstates rows in sessions that compacted. Together with the `reads` section it is how the read gate and the `loom-software-developer` agent are judged (see [Read gate](#read-gate)).

`loom usage` prints a **Retrieval** section (`retrieval` in `--json`) that shows how often agents ask the source graph and the knowledge retriever compared with raw search. Each tool call falls in one class: `loom_map` (a command segment running `loom map`), `knowledge_context` (`loom knowledge context`), `raw_search` (`rg`, `grep`, `fd`, `find`, `ls`, `cat`, `head`, `tail`, `sed -n`, or the Grep and Glob tools) or `file_read` (the Read tool). A Bash call with several segments takes the first class in that order that any segment matches, and classification follows the program a segment runs, so `rg -n 'loom map' src/` is a raw search. Groups split by main or subagent scope, whether the transcript belongs to a stage worktree, and agent type. `lookups_per_100` is `100 * (loom_map + knowledge_context)` over all four classes, `0` when none occurred; `agents_without_lookup` counts the agents with at least one classified call and no `loom_map` or `knowledge_context` call.

`loom usage` reads the spawning agent of each subagent from Claude Code's `agent-<id>.meta.json` sidecar. Its **Teams** block (`agents.teams` in `--json`) lists every agent that spawned subagents, and every `loom-lead-engineer` even when it spawned none, as `<type> / <agent id>: <n> members`, with the member types, the lead's own S2 cost, the team's input, output and S2, and the stage. A team counts direct and indirect members once each and leaves out the lead's own requests. `parent_model` compares each subagent's model with the agent that spawned it: the main session for a top-level subagent, the lead for a member of its team. A parent counts only within the member's own session and project directory, and an agent on a parent cycle belongs to no team.

`loom ask` is an **evaluation instrument**, not a tool for agents. It starts one worker with no tools, no settings and no project instructions, hands it the named files (400,000 bytes at most; credential files, symlinks and paths outside the project are refused) and prints its answer with a usage line. `loom ask --eval` runs a JSON cases file and reports accuracy, worker tokens, latency and what reading the files directly would have cost. The Claude lane is the default; the Codex lane is experimental until an isolation probe passes against the real provider. `--backend agy` asks agy in one print-mode call inside loom's worker boundary: `gemini-helium` by default, `--model` picks another agy model, the effort is `low` unless `ask.agy_effort` sets another. `ask.codex_effort` (default `low`) and `ask.claude_effort` (default `default`, which passes no `--effort`) do the same for the other two lanes. Nothing in loom's agents, skills or hooks tells an agent to call it, and none should until the evaluation and replays show a saving.

`loom usage --project` also reads the transcripts of the project's removed stage worktrees. Each provider reports `measured` or `partial` with reasons such as unreadable records or transcripts, unparseable lines, ambiguous rows, or a native worker thread with a missing rollout. Project-scoped Codex usage matches rollouts to threads in the project's native worker records. Use `--all` to include every Codex rollout. Project-scoped agy usage comes from the same native worker records, one row per answered prompt, attributed to its stage; `--all` reads no project records, so it reports agy as a missing root. `--run-evidence` takes the run identities from the declaration (the fields of the artifact contract, minus the measured ones) and measures tokens, retries, fixes, the critical path and the open review findings of the stages that started inside the `--since`/`--until` window; both bounds must be RFC3339, and a stage straddling either bound aborts the producer. It refuses usage from a provider the declaration does not assign. Review severities critical, major, minor and unspecified map to critical, high, medium and low. An artifact may declare `"token_rule": "net-total"` and `"latency_tolerance_ms"`. Produced evidence always carries `notification_latency_ms: null`, so a comparison of produced runs reads `missing-latency-evidence` unless the artifact declares `latency_tolerance_ms`; produced evidence needs that declaration to reach `supported-candidate`.

`loom handoff` writes the document a successor session resumes from, under `.loom/work/handoffs/`. Loom's `pre-compact` hook calls it automatically before a compaction, and an agent that reaches its context ceiling calls it explicitly with `--trigger ceiling`.

`loom target` is the operator side of the target guard. Loom records the last tip of the target branch (`[plan] base_branch`, normally `main`) it accepted, and a git `reference-transaction` hook installed by `loom init` and `loom repair --fix` attests moves made by host-side git. A move loom did not make that rewrites history, touches a merge-gate control path, carries unmerged `loom/*` stage work, or (with attestation on) has no hook record holds every merge into the target and shows a warning in `loom status`; running stages continue, and new worktrees start at the accepted tip. Loom never restores the ref: review the move with `loom target status`, then either run `loom target accept --to <commit>` or restore the ref with the command `status` prints. `loom clean --state|--all` and `loom init --clean` refuse while a target is held, because deleting the record would let the next run trust an unreviewed move. Git runs hooks from `core.hooksPath` when it is set. Loom installs there only when the directory is inside the repository and untracked. Where it is outside the repository or git tracks it (husky and similar), attestation is off, and only the history, control-path and stage-work checks apply.

`loom request status` and `loom skill-index` are plumbing for loom's own hooks and its sandbox relay rather than commands a plan author types; they are listed so hook output that names them is traceable.

## Configuration

Loom keeps its settings in two TOML files. A project file overrides the user file, and an explicit per-invocation value (a stage's own `model` field in the plan, a `loom pressure` flag) overrides both:

| Tier      | File                            | Applies to                      |
| --------- | ------------------------------- | ------------------------------- |
| `user`    | `~/.loom/config.toml`           | Every workspace on this machine |
| `project` | `<repo>/.loom/work/config.toml` | This workspace only             |

Neither file needs to exist: every key has a built-in default. `LOOM_HOME` relocates the user file (`$LOOM_HOME/config.toml`).

A key in the user file with an invalid value (wrong type, a value outside its allowed set, a number out of range) is ignored on its own: that key reads as unset, so its built-in default applies, and every other key in the file still applies. Loom logs a warning for each ignored key, `loom config` prints `warning: <path>: <key>: <reason>; the key is ignored` on stderr and still runs, the settings screen opens with the problems in its status line, and the dashboard shows the reason beside the key. Setting the key again repairs it. A file that is not valid TOML cannot be read key by key: loom logs a warning and runs on the built-in defaults, and `loom config` refuses it with `failed to parse`.

There are three ways to change a setting:

1. **`loom config`.** Run bare in a terminal it opens a settings screen; with flags it is scriptable. `loom config -k <key>` prints one key's effective value, `loom config -k <key> <value>` writes it to the user file, or to the project file with `--project` (validated against the key's type and value set), `loom config --list` prints every key with its value, which file it came from and, for a key with a waiting figure (`ceilings.check_commands`, `ceilings.max_parallel`, `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers`, `ceilings.shift_percent`), how long gate jobs waited for a slot (or ready stages or workers waited, or units shifted providers) over the last 20 plans of the project, and `loom config --print` prints the effective config as TOML. Reads resolve the project file over the user file. The settings screen edits each row by its type: `↑↓`/`k`/`j` move, `←→`/`h`/`l`/space cycle an enum's variants or toggle a bool, `Enter` opens a text editor for a number or free-text key (and steps a bool/enum forward otherwise, so no keystroke opens a text field on a closed vocabulary), `s` saves, `Esc`/`q` quits, `*` marks a pending change. The inspector of a key with a waiting figure shows it under the help text.
2. **Edit the files.** Both files use the same `[section]` / `key = value` layout as the table below, except `plan.*` keys use `[plan]` in the user file and `[planning]` in the project file; project sections may be partial. `loom init` writes a `[context]` section into the project file, everything else is opt-in.
3. **The dashboard.** `loom status --web` has a settings dialog that edits both files, one key at a time, with the resolution shown per key ([Web Dashboard Settings](#web-dashboard-settings)).

The keys, with their built-in defaults:

| Key                                | Default       | Values                                                                   | Project tier  |
| ---------------------------------- | ------------- | ------------------------------------------------------------------------ | ------------- |
| `update.check`                     | `true`        | `true`, `false`                                                          | no            |
| `update.check_interval_hours`      | `24`          | integer                                                                  | no            |
| `context.ceiling_tokens`           | `800000`      | integer                                                                  | whole section |
| `pressure.claude_model`            | `opus`        | `haiku`, `sonnet`, `opus`, `fable`                                       | per key       |
| `pressure.claude_effort`           | `high`       | `low`, `medium`, `high`, `xhigh`, `max`                                  | per key       |
| `pressure.codex_model`             | `gpt-6.2-sol` | `gpt-6.3-astra`, `gpt-6.2-sol`, `gpt-6.1-terra`, `gpt-6-luna`            | per key       |
| `pressure.codex_effort`            | `high`       | `low`, `medium`, `high`, `xhigh`                                         | per key       |
| `pressure.agy_model`               | `gemini-4-carbon` | `gemini-helium`, `gemini-4-neon`, `gemini-4-carbon`                 | per key       |
| `pressure.agy_effort`              | `high`       | `low`, `medium`, `high`, `xhigh` (`gemini-4-carbon`: up to `high`)       | per key       |
| `pressure.address_model`           | `opus`        | `haiku`, `sonnet`, `opus`, `fable`                                       | per key       |
| `pressure.address_effort`          | `high`        | `low`, `medium`, `high`, `xhigh`, `max`                                  | per key       |
| `pressure.rounds`                  | `1`           | integer, at least 1                                                      | per key       |
| `pressure.step_timeout_secs`       | `1800`        | integer, at least 1                                                      | per key       |
| `plan.document_summary_model`      | `haiku`         | `haiku`, `sonnet`, `opus`, `fable`                                      | per key       |
| `plan.document_summary_effort`     | `high`          | `low`, `medium`, `high`, `xhigh`, `max`                                 | per key       |
| `plan.overview_model`              | `haiku`        | `haiku`, `sonnet`, `opus`, `fable`                                      | per key       |
| `plan.overview_effort`             | `high`          | `low`, `medium`, `high`, `xhigh`, `max`                                 | per key       |
| `plan.summary_backend`             | `claude`        | `claude`, `codex`                                                       | per key       |
| `plan.summary_codex_model`         | `gpt-6.1-terra` | `gpt-6.3-astra`, `gpt-6.2-sol`, `gpt-6.1-terra`, `gpt-6-luna`           | per key       |
| `plan.summary_codex_effort`        | `high`          | `low`, `medium`, `high`, `xhigh`                                        | per key       |
| `plan.spec_authoring_model`        | `opus`          | `haiku`, `sonnet`, `opus`, `fable`                                      | per key       |
| `plan.spec_authoring_effort`       | `medium`        | `low`, `medium`, `high`, `xhigh`, `max`                                 | per key       |
| `plan.plan_authoring_model`        | `opus`          | `haiku`, `sonnet`, `opus`, `fable`                                      | per key       |
| `plan.plan_authoring_effort`       | `medium`          | `low`, `medium`, `high`, `xhigh`, `max`                                 | per key       |
| `plan.sandbox`                     | `true`          | `true`, `false`                                                         | per key       |
| `plan.web_fetch_mode`              | `ask`           | `ask`, `listed`, `only`, `always`, `never`                              | per key       |
| `plan.web_fetch_hosts`             | empty           | comma-separated hosts, used by `listed` and `only`                      | per key       |
| `plan.summaries_auto`              | `true`          | `true`, `false`                                                         | per key       |
| `plan.findings_sort`               | `auto`          | `auto`, `manual`, `off`                                                 | per key       |
| `models.standard_model`            | `sonnet`      | `haiku`, `sonnet`, `opus`, `fable`                                       | per key       |
| `models.standard_effort`           | `medium`        | `low`, `medium`, `high`, `xhigh`, `max`                                  | per key       |
| `models.knowledge_model`           | `opus`          | `haiku`, `sonnet`, `opus`, `fable`                                       | per key       |
| `models.knowledge_effort`          | `medium`      | `low`, `medium`, `high`, `xhigh`, `max`                                  | per key       |
| `models.knowledge_distill_model`   | `sonnet`      | `haiku`, `sonnet`, `opus`, `fable`                                       | per key       |
| `models.knowledge_distill_effort`  | `medium`        | `low`, `medium`, `high`, `xhigh`, `max`                                  | per key       |
| `models.integration_verify_model`  | `opus`          | `haiku`, `sonnet`, `opus`, `fable`                                       | per key       |
| `models.integration_verify_effort` | `high`       | `low`, `medium`, `high`, `xhigh`, `max`                                  | per key       |
| `models.code_reviewer_model`       | `opus`        | `haiku`, `sonnet`, `opus`, `fable`                                       | per key       |
| `models.code_reviewer_followup_model` | `sonnet` | `haiku`, `sonnet`, `opus`, `fable` | per key |
| `models.code_reviewer_effort`      | `high`        | `low`, `medium`, `high`, `xhigh`, `max`                                  | per key       |
| `models.contract_writer_model`     | `opus`          | `haiku`, `sonnet`, `opus`, `fable`                                       | per key       |
| `models.contract_writer_effort`    | `high`          | `low`, `medium`, `high`, `xhigh`, `max`                                  | per key       |
| `models.adjudication_model` | `opus` | `haiku`, `sonnet`, `opus`, `fable`<br>Model a dispute adjudication session runs on | per key |
| `models.adjudication_effort` | `high` | `low`, `medium`, `high`, `xhigh`, `max`<br>Reasoning effort of a dispute adjudication session | per key |
| `models.adjudication_edit_model` | `sonnet` | `haiku`, `sonnet`, `opus`, `fable`<br>Model that adjudicates an integrity dispute made only of assertion edits and a contract dispute whose replacements keep every assertion statement | per key |
| `models.adjudication_edit_effort` | `medium` | `low`, `medium`, `high`, `xhigh`, `max`<br>Reasoning effort for an integrity dispute made only of assertion edits and a contract dispute whose replacements keep every assertion statement | per key |
| `models.merge_model` | `sonnet` | `haiku`, `sonnet`, `opus`, `fable`<br>Model a merge conflict resolver starts on | per key |
| `models.merge_effort` | `medium` | `low`, `medium`, `high`, `xhigh`, `max`<br>Reasoning effort a merge conflict resolver starts on | per key |
| `models.standard_code_reviewer_model` | unset (uses `models.code_reviewer_model`) | `haiku`, `sonnet`, `opus`, `fable`<br>Model of the first review round in a standard stage; unset uses models.code_reviewer_model | per key |
| `models.code_reviewer_followup_effort` | `high` | `low`, `medium`, `high`, `xhigh`, `max`<br>Effort of a follow-up review round; unset uses `models.code_reviewer_effort` | per key |
| `models.standard_code_reviewer_effort` | `high` | `low`, `medium`, `high`, `xhigh`, `max`<br>Effort of the first review round in a standard stage; unset uses `models.code_reviewer_effort` | per key |
| `docs.root`                        | `doc`         | one directory name, see [Docs root](#docs-root)                          | per key       |
| `guard.sensitive_files_extra`      | empty         | comma-separated globs of more files to close; `dir/` closes a directory  | user file only |
| `guard.sensitive_files_allow`      | empty         | comma-separated globs, see [Sensitive files](#sensitive-files)           | user file only |
| `ceilings.max_parallel` | `6` | Maximum concurrent stage sessions. Set a positive integer with `loom config -k ceilings.max_parallel 8`. The daemon reads it again on every tick, so a change applies to a running plan within one tick. `loom run -p N` overrides both files for that run. | per key |
| `ceilings.check_commands` | `4` | an integer from 1 to 256: how many check commands of the project run at once; `loom config --list` shows how long gate jobs waited for a slot, see [Verification Model](#verification-model) | per key |
| `lanes.haiku_effort` | `high` | `low`, `medium`, `high`, `xhigh`, `max`<br>Unset runs a mechanical unit at `medium` | per key |
| `lanes.sonnet_effort` | `medium` | `low`, `medium`, `high`, `xhigh`, `max` | per key |
| `lanes.opus_effort` | `medium` | `low`, `medium`, `high`, `xhigh`, `max` | per key |
| `lanes.codex_luna_effort` | `medium` | `low`, `medium`, `high`, `xhigh` | per key |
| `lanes.codex_terra_effort` | `high` | `low`, `medium`, `high`, `xhigh`<br>Unset runs a mechanical unit at `medium` | per key |
| `lanes.codex_sol_effort` | `high` | `low`, `medium`, `high`, `xhigh` | per key |
| `lanes.codex_astra_effort` | `high` | `low`, `medium`, `high`, `xhigh` | per key |
| `lanes.agy_helium_effort` | `high` | `low`, `medium`, `high`, `xhigh`<br>Unset runs a mechanical unit at `medium` | per key |
| `lanes.agy_neon_effort` | `medium` | `low`, `medium`, `high`, `xhigh` | per key |
| `lanes.agy_carbon_effort` | `high` | `low`, `medium`, `high` | per key |
| `lanes.exception_effort` | `high` | `low`, `medium`, `high`, `xhigh`, `max`<br>Effort of the Claude opus exception entry queued after a top-rung failure | per key |
| `ask.claude_effort` | `default` | `default`, `low`, `medium`, `high`, `xhigh`, `max`<br>`default` passes no `--effort` | per key |
| `ask.codex_effort` | `low` | `low`, `medium`, `high`, `xhigh` | per key |
| `ask.agy_effort` | `low` | `low`, `medium`, `high`, `xhigh`<br>`loom ask --backend agy` | per key |

A codex model key also accepts an older version of a listed family (for example an earlier `astra`); it is read as that family's newest listed model. An id of an unlisted family, or newer than every listed one, is rejected.

"Whole section" means a project `[context]` section replaces the user tier's section outright, so a key it omits takes the built-in. "Per key" means a project `[pressure]`, `[planning]`, `[models]`, `[docs]`, `[ceilings]`, `[lanes]`, or `[ask]` section overrides only the keys it names and the rest fall through to the user file. The `pressure.*` keys are explained under [Primary Commands](#primary-commands), the `models.*` keys under [Model Allocation](#model-allocation).

The `lanes.*` keys set the effort a unit worker runs at. A unit's own `effort` in the plan comes first, then the lane's key, then the built-in value in the table. A unit's `effort` applies only on the lane the plan named: after an escalation or a move to another lane, that lane's key or built-in applies.

`plan.findings_sort` decides when `loom plan` sorts a feature's findings: `auto` (when someone who may triage opens the feature with unsorted findings, on Sort now, and as a recheck when a plan of the feature completes), `manual` (Sort now and that recheck only) or `off` (never). The sort is a Claude session on the `plan.overview_model` and `plan.overview_effort` settings, whatever `plan.summary_backend` says.

`plan.sandbox` decides whether the planning sessions (the authoring chat, summary runs, findings sorts and pressure runs) run under Claude Code's OS sandbox. Set it to `false` and the sandbox is dropped for them: their shell commands can write anywhere you can and reach the network, and bubblewrap and socat are no longer required on the host. The permission rules and the guard hook that screens file tools stay in force. The plan server reads it once when it starts, so a change applies from the next `loom plan` start.

`plan.web_fetch_mode` and `plan.web_fetch_hosts` hold the planner's web fetch policy, and `plan.summaries_auto` its automatic summary rebuilds. The mode is `ask` (a decision card for every fetch), `listed` (a host in `plan.web_fetch_hosts`, or under it, is fetched without a card and any other host asks), `only` (a listed host is fetched without a card and every other host is refused without one, whatever a chat allowed), `always` (any public host is fetched without a card; an IP address, `localhost` or a name under it, or a single-label host still shows a decision card, and only the holder's click allows it) or `never`; `plan.web_fetch_hosts` is read in `listed` and `only` and ignored in the other three. An unknown mode makes a hosted planner refuse to start. Settings in the planner edits them in solo mode; on a hosted planner Settings shows the policy read-only, headed "Chosen by whoever runs this planner", with the `loom config --key plan.web_fetch_mode <ask|listed|only|always|never>` and `loom config --key plan.web_fetch_hosts "example.com,docs.example.org"` commands the operator runs to change it. The dashboard's settings dialog does not show them. The other `plan.*` keys in the [Hosted Planner](#hosted-planner) settings apply only to hosted mode.

### Admission and ceilings

The daemon applies the ladder. It starts every unit on its lane, and no provider has a count bound by default: every ready unit starts. A unit whose own attempt fails its check is queued again one rung up on its own provider (Claude: haiku, sonnet, opus; Codex: luna, terra, sol, astra; agy: helium, neon, carbon), with every attempt and its evidence in the new brief. A first attempt moves to another licensed provider when its own has no room or shows the shift signal; a later attempt waits for room, and goes straight to Claude when its lane is unavailable, waiting there if Claude is full. A move is to the equivalent rung, never at codex astra; a top-rung unit moved to agy starts on gemini-4-carbon. A failure at the top rung becomes an exception that the daemon queues on Claude Opus, and only if that fails does the watch report the unit exhausted. A failing check that names another unit's file queues a lead for both. A lead entry has no higher rung: its own failure makes it exhausted. A `codex luna` unit not marked `mechanical` starts on terra. A fix of returned work goes to Claude. The daemon holds work back only on a signal of the provider itself: a rate-limit, quota or overload response backs that provider off, and it grows back as workers end cleanly and doubles after each quiet hold period; a unit whose attempt a provider throttle ended is started again after 60 s, and after 120 s when a throttle ends it a second time. A quota window past `ceilings.shift_percent` (default 75) moves new eligible units to another licensed provider with headroom and stops nothing. A ceiling on a provider's running workers is the user's to set (`ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers`; 0 is none). Loom sets no bound for the machine.

| Key | Default | Meaning |
| --- | --- | --- |
| `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers` | `0` | The most workers of that provider running at once over the stages one daemon runs. `0` is no ceiling. |
| `ceilings.shift_percent` | `75` | The used share of a quota window past which new eligible units move to another licensed provider with headroom (1 to 100). |
| `native.codex_subagents` | `true` | Lets Codex workers use subagents of their own once the probe passed. It never turns a failing provider on. Set to `false`, loom also stops probing it. |
| `native.agy_subagents` | `true` | The same for agy. While the installed agy has no subagent reporting the state reads `not reported by agy <version>; their tokens count in the worker's total`: agy may still use subagents and cannot switch them off. |

The three worker ceilings, `ceilings.shift_percent` and `ceilings.max_parallel` have a project tier, and the daemon reads them again on every tick, so a change applies to a running plan within one tick; `ceilings.max_parallel` has no effect on a run started with `loom run -p`. The two `native.*` keys are set in the user file only. Next to each ceiling the settings screen shows the seconds ready workers waited in recent runs and whether a back-off or the ceiling held them; next to `ceilings.shift_percent` it shows the units shifted to another provider and why.

### Docs root

Loom keeps plans, product docs, the knowledge base and summaries under one first-level directory, `doc/` by default. `docs.root` renames it for a project whose convention is `docs/`. The value is one directory name of ASCII letters, digits, `.`, `_` and `-`; it may not start with `-`, contain `..`, end with `.`, or be `.git`, `.loom`, `.worktrees`, `.claude`, `.codex`, `plans`, `product` or `loom`. Set it with `loom config -k docs.root docs` (user file) or add `--project` (the project file exists only between `loom init` and `loom init --clean`).

A loom tree already in the repository wins over the setting, because the tree is committed and the setting is not. Loom picks the root in this order:

1. The one first-level directory holding `<root>/loom/knowledge`. Two such directories are an error that names both.
2. The `docs.root` setting, when that directory exists.
3. With no setting, the one existing `doc/` or `docs/` directory (`loom init` prints a note when it adopts one).
4. The `docs.root` setting, or `doc`.

A root, `<root>/loom` or `<root>/loom/knowledge` that is a symlink or a file is refused. `loom docs show` prints the root, the step that chose it and the setting; when a tree wins over a different setting it also prints the `loom docs move` command that reconciles them. `loom init` and `loom run` print the same line.

`loom docs move <root>` renames an existing tree and stages the result without committing. It refuses, before changing anything, when the target is invalid, equals the current root (or differs only by letter case), or when the current root holds no loom tree. It also refuses inside a linked worktree, while the daemon or a planner server runs, while a plan is in progress (`loom clean` first), while `.worktrees/` holds anything, when git shows uncommitted changes under either root or in `.gitignore`, when the target is a symlink or a file, or when an entry of the old root already exists in the target. The move rewrites `.gitignore` patterns, `[retrieval] prose_roots` in `.loom/config.toml`, the `of:`, `bundle:` and `cites:` paths in summary front matter, and stale knowledge rules in `.claude/settings.local.json`; a failure after the rename puts every file and the tree back. It then lists up to 20 tracked files that still mention the old root, which it does not rewrite. Commit the move before `loom run`, since stage worktrees are cut from HEAD, then run `loom knowledge sync`.

Agents read the root from `LOOM_DOCS_ROOT`, which loom exports to its sessions; hooks outside a loom session find it from the directory layout. Skills, agents and `CLAUDE.md` keep the literal `doc/`: when the root is not `doc`, loom adds a one-line remap to session context and to every signal.

### Read gate

Inside a live stage, an agent's first whole read of a file over 400 lines is denied once with the file's `loom map --outline` (a Markdown file gets a heading outline directly), and the agent's next whole read of that file passes. The key is the agent and the absolute path, so a `Read` and a Bash `cat` share one denial. Outside a stage the same message is only a warning. The gate is on by default. Hook changes take effect only after install, and installed hooks apply to every checkout at once, so install only when no other loom run is active.

The gate is an operator decision with no replay behind it. After install, compare the `reads` section and the Attribution `read:*` rows for 14 days before and after, and count the rows under `.loom/work/hooks/read-denials/`. Each row is a denied call that cost one request, and `same_transcript_rereads` counts the retry. Turn the gate off unless the `read:*` cost falls by more than those denied calls cost, about 15K units each at 150K resident.

To turn it off, set `read_gate = false` under `[hooks]` in `.loom/work/config.toml` after `loom init` and before `loom run`. `loom clean` and `loom init --clean` drop the setting, `loom config` does not manage it, and editing the file during a host job fails that job with `verification policy changed`.

### Graph answers on search

`loom map --outline` and `--find-all` read the persisted source graph and patch files changed since it was built in memory (at most 200; past that the answer says so). They never rebuild the graph or write under `.loom`, so they answer in a stage session, where `.loom` is write-denied. When no graph is persisted they fall back to the full path. `--impact`, `--json` and the other views still build.

The `graph-answer` hook runs on Bash and Grep calls. When an `rg` or `grep` command, or a Grep call, searches for one identifier that the graph defines in 1 to 8 places, it prints those definition sites once per symbol per agent. The search still runs, nothing is blocked, and the lookup is bounded at 1 s, after which the hook stays silent. Hook changes take effect after install. Read the effect in the `retrieval` section of `loom usage`.

## Web Dashboard

```bash
loom status --web [PORT] [--host HOST] [--terminals]
```

The dashboard binds to `127.0.0.1` by default and serves the live ledger over a WebSocket in the browser; see [Web Dashboard Remote Access](#web-dashboard-remote-access) for `--host`. It has three views. Two show the current run from the same data: the graph draws the plan as a dependency graph colored by stage state, and `/ledger` puts one row per stage in a table with the same columns as `loom status --live`. Both carry a "needs attention" panel naming the stages that need a person, with a suggested command for each.

The third, `/statistics`, covers every project on the machine. It reads what loom keeps under `~/.loom` (`LOOM_HOME` moves it): the archive of finished plans, the quota history and the planner's summary costs. Pick days, weekdays, hours, projects and a lane, and every figure follows: activity per day, agent time and parallelism, tokens by model and kind, time per stage phase, subscription headroom, and each plan with its breakdown. The selection is kept in the URL. Cost is shown at rates you enter, which stay in the browser; loom ships no price table. The archive records tokens per stage, so token figures for part of a plan are estimates. Running plans appear only once they finish.

The live **Agents working** sidebar compares the current count with the average and peak for the run so far. The illuminated arc shows the current count relative to the run peak. The diamond marks the average over active intervals. The stacked chart below shows the recent window and when its own peak occurred.

**Token flow** shows fresh tokens in 30-second bars stacked by stage. Under **By type**, each rate is in tokens per minute. Each of the 100 tiles represents one percentage point of estimated cost. Split tiles show fractional shares. Loom calculates shares using relative weights of 1 for uncached input, 1.25 for cache writes, 5 for output, and 0.1 for cache reads.

The completion sheet shows peak and average concurrent agents. Statistics shows these figures under “Agents working at the same time” as “Peak” and “Usual while working”. Loom counts stage sessions, Claude, Codex and Agy workers from recorded token activity. The average excludes intervals with no active agents. The completion sheet uses the plan’s recorded intervals. Statistics combines the selected plans in five-minute intervals, so the estimates can differ. A dash indicates missing history or an undefined average.

A daemon poller checks Claude and Codex quota roughly every 180 seconds; whenever either has data, the dashboard's sticky footer shows a percent bar and reset countdown for each, and for agy once it has a reading, the same meter drawn above the legend in `loom status --live`.

Without `PORT`, it starts at port 7373 and automatically tries the next available port when a candidate is occupied. Supplying a nonzero `PORT` requests that exact port; `PORT` 0 asks the OS for any free port. It works without the daemon by polling `.loom/work/` files directly when the daemon socket is unreachable. Besides the ledger, it exposes a settings dialog for editing loom's configuration and, with `--terminals`, a way to open a stage's terminal from the browser.

### Web Dashboard Remote Access

```bash
loom status --web --host 0.0.0.0        # every interface
loom status --web --host 192.168.1.5    # one concrete address
loom status --web --host ::             # every interface, IPv6
```

`--host` accepts an IPv4/IPv6 literal or the exact alias `localhost`; it rejects DNS names, URLs, and anything carrying its own port (`--web` already owns the port). Left unset it binds `127.0.0.1`, which keeps the dashboard's original behavior exactly.

Any bind that is not loopback — a concrete address or a wildcard (`0.0.0.0`/`::`) — turns on remote mode: loom mints one process token and prints a URL containing it at startup. Opening the printed URL once exchanges the token for a cookie; a wrong token gets refused. The cookie is required to change settings, to use terminals and to read the statistics view, which names every project and plan on the machine. The current run's views (graph, ledger, status and the settings listing) are readable by anyone who can reach the address. Each request's `Host` must name the connection's own accepted socket address exactly, and a supplied `Origin` must match it too, so a DNS name, wrong port, or a proxy that rewrites `Host` all get refused.

Limits:

- Plain HTTP, no TLS — anyone who observes the token or cookie on the network gets dashboard and settings access, and terminal control if `--terminals` is also set. Use it only on trusted networks, or tunnel a loopback bind instead: `ssh -L 7373:127.0.0.1:7373 host`. A tunnel may map any local port (`ssh -L 8080:127.0.0.1:7373 host`): on a loopback bind the `Host` header must be a loopback name with any port, and a supplied `Origin` must be `http://` or `https://` plus that same `Host`, so a page served from another local port is still refused.
- No reverse-proxy support: a proxy that rewrites `Host` to a DNS name is refused.
- No DNS hostnames for `--host`, and no config key for the bind host — it is a CLI flag only.
- The token is per process; restarting the dashboard invalidates every existing cookie.

### Web Dashboard Settings

The dashboard header has a settings button; opening it (or navigating to `?settings=1`) edits loom's configuration in place, so the browser's back button closes the dialog. Each row shows all three tiers — built-in, user, project — side by side as table columns, or as one card per row below 700px wide. The dashboard edits fifty-seven base configuration keys across `update`, `context`, `pressure`, `models`, `plan`, `docs`, `guard`, `native`, and `ceilings`: `update.check` / `update.check_interval_hours` (loom's self-update check), `context.ceiling_tokens` (see [Plan-Level Context Fields](#plan-level-context-fields)), the eight `pressure.*` model and effort picks described under [Primary Commands](#primary-commands) plus `pressure.rounds` and `pressure.step_timeout_secs`, the twenty `models.*` model and effort picks described under [Model Allocation](#model-allocation), the eleven `plan.*` model, effort and summary-backend keys plus `plan.sandbox` and `plan.findings_sort`, `docs.root` (see [Docs root](#docs-root); its row shows a note when the project's tree and the setting disagree), `guard.sensitive_files_extra` and `guard.sensitive_files_allow` (see [Sensitive files](#sensitive-files)), the two `native.*` keys (`native.codex_subagents` and `native.agy_subagents`), `ceilings.max_parallel` (stage sessions per run), `ceilings.claude_workers`, `ceilings.codex_workers` and `ceilings.agy_workers` (concurrent workers per provider per daemon, `0` for no ceiling), `ceilings.shift_percent` (quota threshold that shifts new eligible units), and `ceilings.check_commands` (how many check commands of the project run at once, see [Verification Model](#verification-model); its row shows how long gate jobs waited for a slot, as the same line under its help text). `loom config --list` prints every key with its current value and origin, including the hosted planner keys. Every control here writes immediately on change, one key at a time; there is no separate Save step, and validation errors from the server surface next to the control that triggered them.

Above that config table sits a **dashboard** section that never touches those files — two preferences kept entirely in the browser's `localStorage`: a theme picker (Ledger, Harbor, Aubergine, Graphite, Midnight, Obsidian, Indigo Night, each drawn as a miniature of the stage graph in that theme's own colors) and a desktop-notification switch that raises an OS notification when a stage needs a human, needs a handoff, or the whole run finishes. The section renders even when `/api/config` is unreachable, and stays visible under any filter that matches it. Desktop notifications need a secure context — `https`, `localhost`, or a loopback address — so the switch disables itself and explains why when the dashboard is served over plain HTTP to a non-loopback host.

Two scopes:

| Scope     | File                            | Applies to                      |
| --------- | ------------------------------- | ------------------------------- |
| `user`    | `~/.loom/config.toml`           | Every workspace on this machine |
| `project` | `<repo>/.loom/work/config.toml` | This workspace only             |

67 of the 71 keys have a project tier, including `context.ceiling_tokens` and every `pressure.*`, `models.*`, `plan.*`, `ceilings.*`, `lanes.*`, and `ask.*` key. The dialog marks the two `update.*` keys and the two `native.*` keys as machine-wide. A key's effective value resolves **project → user → built-in default**, and each row shows which tier is currently in force plus what clearing an override would fall back to.

The fallback is not uniform across sections. For `[pressure]` and `[models]`, the project tier resolves **per key** — a project section that sets only one key still lets every other key in that section fall through to your user config. For `[context]`, a project override still replaces the whole `.loom/work/config.toml` section, not just one key: clearing the override removes the key and, if that empties the section, the section too — but if a sibling key is still in there (as with `[context]`, since `loom init` writes `ceiling_tokens` alongside `subagent_ceiling_tokens`), the section still wins as a whole and the value resolves to the built-in default rather than falling through to your user setting. The dialog reports each case accurately; for `[context]` that section-level fallback just may not be what you expected.

On the default loopback bind, the dashboard stays an unauthenticated tool for the person running it — the settings endpoint adds no login. On a remote (`--host`) bind, every route including settings requires the startup-token cookie in addition to the checks below. Writes are gated by the same `Host` check as the rest of the dashboard, plus a strict `Origin` check (loopback: must be present and loopback; remote: must equal the connection's own address exactly) and a per-process CSRF token issued on load.

### Web Dashboard Terminals

`loom status --web --terminals` adds a "Take control" view to each stage's detail dialog: an xterm.js terminal opens right in the browser, attached to that stage's live tmux session. It starts in a read-only View mode; switching to Control sends every keystroke to the running agent. Enabling `--terminals` mints a one-time token and prints it in the startup URL — open that exact link once to set an auth cookie for the dashboard; a plain `--web` link never gets the "Take control" option. With a non-loopback `--host`, the same startup token already covers the dashboard cookie; the cookie alone still never grants "Take control" — that capability comes only from passing `--terminals`.

**Scrolling and replay.** In View mode a full-screen program (tmux's alternate screen) scrolls by gesture: a wheel gesture needs a short lead (a quarter of the screen, at least three lines) for its first page, then a full screen per page, at most three pages per gesture, and a pause of 250 ms starts a new gesture; a touch swipe pages one screen at a time. A stopped session's terminal is saved when its tmux server ends and the stage dialog replays it read-only. A session that ran a full-screen program has no scrollback, so loom samples its visible screen on every monitor poll and saves the last frame instead, labelled as the last screen.

## Plan Format

Plans live in `doc/plans/` with metadata in fenced YAML between loom markers.

````markdown
# PLAN-0001: Feature Name

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  sandbox:
    enabled: true
  stages:
    - id: implement-api
      name: Implement API
      summary: Adds the endpoint and its tests.
      description: Add endpoint + tests
      working_dir: "."
      stage_type: standard
      dependencies: []
      acceptance:
        # Scoped to this stage; Rust shown. TypeScript: `bunx vitest run <path>`, Python: `uv run pytest <file>`, Go: `go test ./<pkg>/...`
        - "cargo test api_integration::"
        - command: "cargo test api_integration::returns_200"
          stdout_contains: ["test result: ok"]
      files:
        - "loom/src/**/*.rs"
      artifacts:
        - "loom/src/api/*.rs"
      wiring:
        - source: "loom/src/main.rs"
          pattern: "mod api;"
          description: "API module registered"
      execution_mode: team

    - id: integration-verify
      name: Integration Verify
      working_dir: "."
      stage_type: integration-verify
      dependencies: ["implement-api"]
      acceptance:
        # The whole suite, unscoped; Rust shown. TypeScript: `bunx vitest run`, Python: `uv run pytest`, Go: `go test ./...`
        - "cargo test --all-targets"
        - command: "cargo test api_integration::returns_200"
          stdout_contains: ["test result: ok"]
```

<!-- END loom METADATA -->
````

### Plan-Level Context Fields

Set in the `loom:` block alongside `version` and `stages`, these supply the
default ceiling for every stage that does not declare its own. Both are
absolute resident-token counts with a minimum of 60000, and both are persisted
into `.loom/work/config.toml`'s `[context]` section at `loom init`.

| Field                     | Required | Notes                                                                                                                                                                                             |
| ------------------------- | -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `context_ceiling_tokens`  | No       | Default ceiling for a stage's main agent session (default 800000)                                                                                                                                 |
| `subagent_ceiling_tokens` | No       | Ceiling for subagents spawned by a stage session (default 800000); never read from a stage                                                                                                        |
| `auto_merge`              | No       | Plan-wide default for automatic merge on completion; a stage's own `auto_merge` overrides it, and both fall back to the orchestrator's own setting (`loom run --no-merge` disables it) when unset |

### Stage Fields

| Field                              | Required               | Notes                                                                                                                                                                                                                                |
| ---------------------------------- | ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `id`                               | Yes                    | Stage identifier                                                                                                                                                                                                                     |
| `name`                             | Yes                    | Human-readable title                                                                                                                                                                                                                 |
| `working_dir`                      | Yes                    | Relative execution directory (`.` allowed)                                                                                                                                                                                           |
| `description`                      | No                     | Task brief for the agent: the full spec its session works from                                                                                                                                                                       |
| `summary`                          | No                     | 1-3 sentences for a human on what the stage delivers; the web dashboard shows it instead of `description`. `loom plan verify` warns on a stage without one                                                                           |
| `dependencies`                     | No                     | Upstream stage IDs                                                                                                                                                                                                                   |
| `dependency_why`                   | No                     | Map from a dependency's id to one sentence naming what this stage needs from that stage's finished work (behaviour its tests call, or output its text quotes); required for an edge that makes the plan deeper than two. `loom plan verify` warns on a missing or blank reason and on a key that is no dependency |
| `parallel_group`                   | No                     | Optional label grouping related stages; the dependency graph alone still decides scheduling order                                                                                                                                    |
| `auto_merge`                       | No                     | Per-stage override for automatic merge on completion; takes priority over the plan-level and orchestrator defaults                                                                                                                   |
| `acceptance`                       | Conditionally required | Shell criteria (strings or extended objects with stdout_contains etc.)                                                                                                                                                               |
| `setup`                            | No                     | Setup commands                                                                                                                                                                                                                       |
| `files`                            | No                     | File glob scope                                                                                                                                                                                                                      |
| `stage_type`                       | No                     | `standard` (default), `knowledge`, `integration-verify`, `knowledge-distill`                                                                                                                                                         |
| `artifacts` / `wiring`             | Conditionally required | Required for `standard` and `integration-verify` (acceptance OR goal-backward)                                                                                                                                                       |
| `wiring_tests` / `dead_code_check` | No                     | Extended verification                                                                                                                                                                                                                |
| `before_stage`                     | No                     | Pre-spawn checks (TruthCheck list); stage → Blocked if any fail                                                                                                                                                                      |
| `after_stage`                      | No                     | Post-acceptance checks (TruthCheck list); completion fails if any fail                                                                                                                                                               |
| `code_review`                      | No                     | `integration-verify`, or a sole standard stage (required): `dimensions` (list), `require_all` (bool); signal checklist                                                                                                                  |
| `bug_fix`                          | No                     | Marks this stage as a bug fix; requires `regression_test` ([Bug-Fix Stages](#bug-fix-stages))                                                                                                                                        |
| `regression_test`                  | Conditionally required | Required when `bug_fix` is `true`: `file` (test path, relative to `working_dir`) plus optional `must_contain` patterns                                                                                                               |
| `model`                            | No                     | Model for this stage's main agent; one of `haiku`, `sonnet`, `opus`, `fable` (any other value fails when the plan is parsed); omit to use the stage type's configured default ([Model Allocation](#model-allocation)), overridable via `[models]` in either config file, or set here as a deliberate per-stage override         |
| `reasoning_effort`                 | No                     | `low`, `medium`, `high`, `xhigh`, `max`; omit to use the stage type's configured default ([Model Allocation](#model-allocation)), overridable the same way                                                                           |
| `implementers`                     | No                     | Licensed agent lanes as a list of `claude`, `codex` and `agy`, such as `["claude", "codex"]`; list order means nothing and lanes can be mixed. Default `["claude"]`. Listing a lane makes it available, not mandatory. The plan names a lane per unit, and a stage without units has no native lane                                 |
| `ultracode`                        | No                     | License this stage for large multi-agent fan-out; per-stage opt-in (default `false`)                                                                                                                                                 |
| `skills`                           | No                     | Skills this stage's agents need, by catalog name (`["loom-rust", "loom-debugging"]`). `loom plan verify` rejects an empty, duplicate or unknown name; the signal lists each as a skill to load before the detected ones, and a subagent's brief names them|
| `consumer_deferred`                | No                     | One line (at most 300 bytes) saying why no consumer of the stage's new units exists in the plan; satisfies the wiring-coverage warning and the version 1 leaf rule for a stage with artifacts and no wiring, and waives nothing else |
| `subagent_timeout_secs`            | No                     | Seconds of silence before the monitor warns `appears hung` (default 300). The monitor kills a session that stays silent for three budgets, writes a stall handoff and re-queues the stage; after two such recoveries the stage parks for a person, and a session that never made a tool call parks after one budget. A running host job, a growing foreground command, a native Codex worker or a recorded completion blocker holds the kill back. Never the `--timeout` on the single owned `loom subagents watch --worker ... --timeout 3600` call |
| `context_ceiling_tokens`           | No                     | Absolute resident-token ceiling for this stage's session (minimum 60000). Resolved stage value → plan-level `context_ceiling_tokens` → 800000. The session hook warns at 80% and blocks at 100%; the daemon forces a handoff at 125% |
| `plan_overview`                    | No                     | Set `false` to suppress the embedded plan overview in this stage's signal                                                                                                                                                            |
| `sandbox`                          | No                     | Per-stage sandbox override                                                                                                                                                                                                           |
| `sandbox.permission_mode`          | No                     | `auto` (default), `accept-edits`, `plan`, `default` — resolves stage > plan > stage-type default; `bypass-permissions` is rejected at init                                                                                           |
| `execution_mode`                   | No                     | `single` (default) or `team` hint                                                                                                                                                                                                    |

### Stage Type Behavior

- `knowledge`: knowledge/bootstrap work, different verification expectations
- `standard`: implementation stage; must define goal-backward checks
- `integration-verify`: final quality gate combining code review and functional verification; must define goal-backward checks. Define `code_review.dimensions` to render a checklist of review dimensions in the agent's signal. Required with two or more `standard` stages; a plan with exactly one carries none, and that stage lists the whole-suite command (`cargo test`, `uv run pytest`, `go test ./...`, `bun test`) as an `exclusive: true` acceptance criterion and carries `code_review.dimensions`.
- `knowledge-distill`: final stage; curates stage memories into permanent knowledge files

### Plan Version 2

`version: 2` turns on stricter verification; `version: 1` keeps the rules above unchanged, and a v1 plan that uses a v2-only field is rejected (`` `<field>` requires `version: 2` ``). The v2 fields:

| Field | On | Notes |
| ----- | -- | ----- |
| `contracts` | stage | Tests a contract writer writes beside the implementers and loom freezes: `id`, `file`, `test`, optional `runner`, `scenario`, and `rejects` (the plausible wrong implementation the test must fail on). Every `standard` stage of a v2 plan needs at least one; `knowledge`, `knowledge-distill` and `integration-verify` stages take none |
| `units` | stage | The stage's workers: id, owns, creates, changes, brief, after, lane, facts, check, why. One owner per path, except units ordered through `after`; the lane starts at the floor and above it a non-empty why states the open decision. Example: a unit with check `pytest tests/store/test_load.py`, `go test ./store/...`, `bun test store/load.test.ts` or `cargo test --lib store::load`. |
| `waive` | stage | Tracked files that hold a changed symbol and need no unit, each with a reason (a changelog entry, a fixture). |
| `harness` | stage | Globs of extra test-only files the contract writer may edit. Every matched file is frozen with the contracts, so do not glob production files. Module declarations a Rust contract needs are derived by loom (scaffold) and are not frozen. |
| `reachable` | stage | `symbol`, `from`, `description`, optional `min_confidence`: the new unit must be reachable from an entry point in the source graph |
| `literal: true`, glob `source` | `wiring` entry | Match the pattern as literal text; let `source` be a glob (`*`, `?`, `[`). A pattern that matches only a definition of a name defined in that file is rejected, so point it at a consumer |
| `ratchet_files` | plan | Exact paths of baseline or ledger files a stage could loosen; a change that loosens one raises a test-integrity event |
| `regenerated` | plan | Paths (globs) a command rebuilds, with the command and its working_dir; no unit owns them, and they force no dependency edge. Examples: `web/dist/**` by `bun run build`, `clients/python/**` by an openapi generator, `Cargo.lock` by `cargo generate-lockfile`, `uv.lock` by `uv lock`. |
| `provision` | plan | Host commands that prepare each worktree (for example a dependency install), each with a `working_dir` and a `command`. `loom init` snapshots the entries into the work directory's `config.toml`; the daemon runs that snapshot, never the plan file, on the host in each worktree after the `before_stage` checks and before the session spawns. A failing entry blocks the stage. Entries must be idempotent, and `loom plan verify` rejects an install without the hardening flags and a JS package with no entry |

```yaml
loom:
  version: 2
  ratchet_files: ["loom/maintainability-baseline.txt"]
  stages:
    - id: implement-api
      stage_type: standard
      contracts:
        - id: rejects-empty-name
          file: "tests/api_contract.rs"
          test: "rejects_empty_name"
          scenario: "POST /users with an empty name"
          rejects: "an implementation that stores the empty name"
      reachable:
        - symbol: "create_user"
          from: "dispatch"
          description: "the handler is reachable from the request dispatcher"
```

In a `version: 2` plan, `loom plan verify` rejects a plan that does not have exactly one `knowledge-distill` stage, a distill stage that another stage depends on, a stage that is not an ancestor of the distill stage, and, in a plan with two or more standard stages, a `standard` stage that is not an ancestor of an `integration-verify` stage (a plan with exactly one standard stage has no `integration-verify` stage); a version-1 plan gets each of these as a warning. Stage types are resolved as the plan runs them, so an omitted `stage_type` counts by the stage's id and name.

A v2 standard stage starts its contract writer beside the stage session, in the same worktree. The writer is a companion session of its own: it writes the contract tests, runs them red and ends with `loom stage contracts freeze`, while the implementers work. The stage session never writes a contract or harness path (before the freeze a commit that touches one is refused; after it, one that changes a frozen file is, and the unchanged frozen files are committed with the stage's work), and completion before the freeze is refused. A contract for a stage that depends on a standard stage must build and fail at its base (a Rust test that links the base's crate, a pytest module that imports its package, a go test whose package compiles); a stage with no standard dependency keeps a build failure as red. The writer names each contract's test on that command (and, where the plan leaves them open, the runner and directory), and the freeze also runs the stage's lint and search checks over what the writer wrote. Where neither names a directory, a contract runs from the nearest runner config above its file, then (for the JavaScript runners) the nearest package that uses that runner, then the stage's `working_dir`; a JavaScript red in which no test ran because a package did not resolve is refused. `loom project detect` shows which test runner loom will use for each package. Runners without an adapter fall back to running the contract's `test` string and judging its exit code.

The contract phase is visible wherever `loom status` renders: a magenta `contracts` tag next to the stage's `[model]` tag (added to the legend while such a stage exists), the live TUI's activity cell reading `writing contract tests` or, once stale, `contract writer idle <duration>`, and on the web dashboard a violet tone on the stage node, the same activity text, a `writing contracts` chip in the state key and a `... · contract phase` stage-strip label. The phase shows while a live contract writer works beside the stage session.

While the daemon runs the frozen contracts as a host job, the writer is blocked and silent, so every surface says so instead: the static tag and the live TUI's activity cell read `contracts written, testing 9/11 · 6m12s` (`contracts written, waiting to test` while the run is queued), the dashboard shows the same text with a `... · testing contracts` stage-strip label, a separate `testing contracts` chip in the state key and a `contract testing` row in the stage dialog, and the stage line drops its idle marker. An orphaned or crashed writer keeps its own state.

A refused freeze — a contract not reported red, a lint or search check of the stage that fails on a file the writer wrote, or (checked by the daemon) a FIFO, socket or device node left in the worktree — does not park the stage. The following come back to the live writer session with the failing output: a static refusal (a format, lint or search check that fails on a file the writer wrote), a contract that does not build at the stage's base, a contract file changed during the run, the run's time limit, an unavailable base checkout and an interrupted run. They share one count, and only the third in one session, or five quiet minutes after one, files the dispute. Loom files it as a `freeze-refusal` dispute and an independent adjudicator decides. Any other refusal is filed: at once when the daemon made it, and after five quiet minutes with no running subagent when the writer's own pre-check recorded it. `reject` starts a fresh contract writer with the adjudicator's instructions; `accept` amends `contracts` or `harness`, or replaces a format criterion, with a cited reason; `needs-more-evidence` is answered by the writer through `loom memory note` and a re-freeze. The fourth refusal escalates to `NeedsHumanReview`. Agents never file this dispute; only loom does. A writer that stops before its first freeze attempt is not disputed.

Completion runs a Rust contract by test name, so the freeze and completion also prove that the frozen file is the one compiled under that name. The module declarations a contract file needs are derived from the stage base, and the writer adds exactly those. Loom then walks the `mod` chain from a libtest test target root to the file and refuses `#[path]`, `#[cfg_attr]`, any `cfg` other than `#[cfg(test)]` on a chain `mod` item or as an inner attribute of a chain file, inline modules, a target with `test = false`, `harness = false` or `required-features`, a chain no test target compiles, and a run directory whose `Cargo.toml` does not select the contract's package (a workspace root whose `default-members` leave it out). A contract that needs one of these belongs in a `tests/` file. `cargo` runner overrides in `.cargo/config.toml`, `build.rs` and code elsewhere in the same test binary can still change a run; the check does not see them.

## Verification Model

`loom check <stage-id>` validates outcomes, not just compilation/tests. In a `standard` stage the daemon starts the gate when the last worker returns; after a fix only the checks that failed run again, and `loom check <stage-id>` returns the gate's result and runs nothing on an unchanged tree (`--rerun` runs every check); `--criterion <n>` (0-based, repeatable, plus the lint and format criteria) selects criteria. It checks:

- `acceptance`: shell criteria (simple strings or extended objects with `stdout_contains`, `exit_code`, `exclusive`, etc.; an extended criterion without `timeout_secs` runs for up to 300 s, while `before_stage`, `after_stage` and `wiring_tests` commands keep 30 s)
- `artifacts`: real implementation files exist
- `wiring`: critical integration links exist
- `wiring_tests`: runtime integration checks
- `dead_code_check`: detect unused code via command output patterns

For `standard` and `integration-verify` stages, acceptance criteria or at least one goal-backward check must be defined.

A `standard` stage's acceptance commands run at the same time. They share the stage's checkout and whatever the project's tools keep there (a build directory, a cache, a lock), and `setup` prefixes each criterion, so it runs several times at once. A check that needs a shared service (a database, a port, a device) is written in the extended form with `exclusive: true`, as `pytest tests/test_store.py`, `go test ./store/...` or `bun test store.test.ts` would be: it waits for every check slot and runs alone. At most `ceilings.check_commands` commands run at once (default 4, set with `loom config`); an `integration-verify` stage's checks run one at a time, each holding every slot. A wait for a slot counts against no timeout.

In a version 2 plan, `loom stage complete` also runs the contract check (every frozen contract file unchanged, every contract test passing), test integrity (fewer test declarations or assertions, removed or changed assertion statements, or a loosened `ratchet_files` entry each raise an event that must be fixed or accepted through an adjudicated dispute; a reflow, a multi-line rewrap, a test moved to a file the runner still collects and a tightened ratchet raise nothing, and every final code review sees the stage's events in a brief loom computes), the tests reached from the changed code in the source graph, and the review gate. A criterion that runs a recognised test runner and selects zero tests fails. The gate fails until every changed file is covered by a `loom-code-reviewer` round at the file's current content, one unscoped round is recorded and every finding is fixed or ruled on; editing a file after the round that covered it, formatting included, makes it due for review again, while committing changes nothing. Two kinds of file are never due: unprotected prose markdown (a `.md` file outside the `skills`, `agents`, `commands`, `loom-hooks`, `.claude`, `.codex`, `tests`, `fixtures` and `guidance` directories whose name does not start with `CLAUDE` or `AGENTS`), and an intact frozen file while the latest unscoped round is on the current merge base. Scope a re-review to the files due and the open findings' files; if the stage does not change one of them, run it unscoped. A reviewer can cover part of the change by adding a `scope` list of changed files to its `loom-review` block: such a round covers the files it lists, its findings count like any other, and `loom stage review status` lists the files still due. The gates that only read the tree run before acceptance, so a gap fails the completion at once; `loom check <stage-id> --static` runs them alone. The loom daemon that owns the worktree computes the change fingerprint, once, for both the round a review records and the completion that checks it; a session runs no check locally: its `loom stage complete` relays the request, and the daemon runs test integrity and the review gate before it queues the run and again when it applies a passing one. Integration-verify re-checks every stage's `reachable` and wiring on the merged tree and lists the full test command.

In a version 2 plan, `loom check <stage-id> --contracts` runs the stage's frozen contracts the way completion does and prints one outcome per contract (`contract:<id>`): in a session as a host job the daemon runs, from the operator's shell locally. A plain `loom check <stage-id>` on a `standard` stage whose contracts are frozen runs them too, after the goal-backward checks, so the gate run before `loom stage complete` shows a failing contract. Every contract runs inside loom's confinement, at freeze and at completion: no network, writes only inside the worktree and `TMPDIR`, and no nested OS sandbox, so a test that starts `sandbox-exec`, `bwrap` or a confined loom command cannot start there. The freeze refuses a red whose output shows such an environment failure. A contract that fails for a reason no implementation can change is disputed at once: add `--replacement <frozen-file>=<path>` (repeatable, one per file) to run an edited copy of the frozen file in place of it, after the format and static gates. A trial runs only as a host job requested from the stage's session; the operator's shell refuses it. A passing trial leaves a receipt for the head commit and the replacement's bytes, and `loom stage dispute-contract` refuses a replacement without one. The adjudicator sees the trial result and the assertions the replacement drops or changes.

### Verification Is Enforced, Not Self-Reported

`loom stage complete` is the only way a stage finishes, and it runs the acceptance criteria itself before doing anything else. If they fail, the stage stays `Executing` — the agent must fix the work and re-run, and the failed run is counted toward the stage's run limit (eight; see Run limits), so repeated failures surface rather than accumulate silently. `after_stage` checks then run post-acceptance, and goal-backward verification runs before the progressive merge. A passing criterion is cached against an exact fingerprint of its command and the tree's content, so an unchanged criterion is not re-run on the next attempt, including the completion that follows a commit of the tree `loom check` passed (in a `standard` stage); `--no-cache` on `loom check`, or on `loom stage complete` from the operator's shell, forces a real run regardless and still stores its passes. A stage attempt records each check's latest result, pass or fail, with the tree it ran on. A check that passed is not run again in the attempt; after a fix only the checks that failed or have no result run, a failed test-runner command runs only its failed tests by name where its output names every failure, and `loom check --rerun` or `loom stage complete --no-cache` runs every check. For eight runners (`rspec`, `gradle`, `maven`, `sbt`, `phpunit`, `pest`, `swift-test`, `mix-test`) loom reads the failed tests from a parser written from the runner's documented output and not yet proven against it; the report's line for a check rerun by name on one ends `(rerun by name, unproven parser)`, and `loom check <stage-id> --rerun` runs the whole command. Completion is such a run on the committed tree, followed by the completion checks, which always run. An `integration-verify` stage confirms once: when it completes after a change since a run that executed every check, one run executes every check on the final tree. The only standard stage of a one-stage plan also confirms once on its final tree.

Checks for the same session, commit and tree join a running job when it covers the requested criteria. An uncovered selection waits behind it; waiting selections are combined, so a waiting reviewer can see failures from criteria another reviewer requested. Repeated calls follow their job until it finishes.

Artifact verification treats a stub as a failure: a file that exists but carries a `TODO` or `FIXME` comment marker or a placeholder body such as `todo!()` or `raise NotImplementedError` does not count as delivered. A file type with no scanner gets no stub check.

Normal stage completion crosses a narrow control boundary. The stage runs one exact pinned
`loom stage complete <stage-id>` command, which relays a non-extensible request to the daemon; the
request cannot carry commands, paths, or bypass flags. The daemon runs the criteria in a host job
under Loom's confinement and completes the stage itself. The command's first line is
`Host job: <state>`: `requested` and `pending` (exit 0) are not results, so run it again; `completed`
exits 0; `failed`, `rejected` and `refused` exit 1; `stopped` exits 4, also run again.

The three bypass flags — `--no-verify`, `--force-unsafe`, `--assume-merged` — are the operator's, and
cost the operator nothing: `loom stage complete <stage> --no-verify` just works from your shell. It
authorizes itself against `.loom/work/admin.token`, which you can already read and a sandboxed agent
cannot (the sandbox binds the whole process tree, so a `loom` an agent spawns is denied the same
read). The proof is still bound to the project, stage, action, and exact flag set, and consumed on
first use — you simply never handle it.

The same applies to `loom stop`. Nothing asks a human to mint a credential they already hold; making
them carry an HMAC between two commands added ceremony, not security.

`loom stage admin-proof` remains for the case it was actually built for: minting a
narrowly-scoped capability for another process, which receives it through `LOOM_ADMIN_PROOF`. It takes the secret through `LOOM_ADMIN_TOKEN` and
never reads the token file, so a caller that can invoke loom but cannot read that file gains nothing.

An agent that genuinely believes a criterion is wrong or impossible has a sanctioned path — `loom stage dispute-criteria` — rather than an incentive to weaken it.

### Implementers Do Not Verify

In an orchestrated Loom stage, an implementing subagent compiles the files it wrote freely (`cargo check`, `go build ./...`, `tsc --noEmit`, `<pm> run build`) and tests the code it wrote with `loom test -- <command>` (`loom test -- pytest tests/test_orders.py`, `loom test -- go test ./orders/... -run TestPrice`, `loom test -- bun test orders.test.ts`), never the whole suite. Full test suites, lint runs (`cargo clippy`, `bunx eslint .`, `uv run ruff check .`, `go vet ./...`), every formatter form (`cargo fmt`, `prettier`, `ruff format`, `gofmt`) and repo-wide lint or typecheck runs belong to the stage's gate. In a `standard` stage the daemon starts the gate when the last worker returns, and an `integration-verify` stage is exempt: its orchestrator and build/test verifier run the full suite through `loom check integration-verify [--criterion <n>]`. The orchestrator acts on the result: it delegates the fixes and commits.

`loom test` runs the command as a host job in the stage's worktree, with the confinement, network, cache and `setup` prefix a criterion of that stage gets, so a test that passes there passes at the gate. The words after `--` reach the command as written; shell syntax needs `sh -c '<script>'`. One call waits about 100 s and prints `Test job: exited <code>` (or `exited without an exit code`, `timed out after <secs> s`, `refused: <reason>`, `cancelled: <reason>`, `pending (<id>)`), the seconds it waited for a check slot, the failure output as the gate would record it and the path of the full log; it exits with the command's code (1 when the command ended without one, 124 on a timeout, 125 when refused or cancelled, 75 while pending: run the same command again). 124, 125 and 75 are also codes a project's command may return, so a caller reads the first line of the output (`Test job: exited <code>`, `Test job: exited without an exit code`, `Test job: timed out after <secs> s`, `Test job: refused: <reason>`, `Test job: cancelled: <reason>`, or `Test job: pending (<id>)`) and never the exit code alone. It is refused when the stage's commands run unconfined (`command_confinement: inherit`), when 12 test jobs of the stage are queued or running and, in a `standard` stage, for a command an adapter recognises as the whole suite; the full suite runs in `integration-verify`, or, in a plan with exactly one standard stage, as an `exclusive: true` acceptance criterion of that stage. The request travels as a file in `.loom-test/` at the top of the worktree, so typed subagents, Codex units and agy units make the same call, and a test job never joins or counts against the stage's gate: a check you ask for starts beside it, while the check the daemon starts by itself waits until the stage's test jobs have ended. A handoff or any other takedown of the stage's agents cancels its test jobs. Nothing polices a worker's own shell: the gate runs every check again.

Outside an orchestrated stage, operators and contributors run the native checks appropriate to their work; no Loom stage is required for verification.

One thing worth knowing:

- **One carve-out: `integration-verify` stages.** That stage type is exempt from the test rule: its orchestrator and verifier may run the full suite, always through `loom check integration-verify [--criterion <n>]`, never a bare runner.

### Bug-Fix Stages

A stage with `bug_fix: true` requires a `regression_test` block naming the test that pins the fix: `file` (path to the test, relative to `working_dir`) and optional `must_contain` (patterns the file's content must include). Verification checks the file exists and carries those patterns, so a bug-fix stage cannot complete on a fix with no test guarding the regression.

### Disputes, Adjudication, and Amendments

`loom stage dispute-criteria` is how an agent challenges a criterion instead of quietly weakening it; `--field wiring`, `--field wiring-tests`, `--field artifacts` or `--field reachable` makes the index point into those lists instead of `acceptance`; `loom stage complete` labels a failure `[criterion n]`, `[wiring n]`, `[wiring_tests n]`, `[artifact n]` or `[reachable n]`, and `n` is the index to file. When the `wiring` or `reachable` entries of several stages fail integration-verify for one cause, one filing names each as `--criterion <stage>:<n>` (repeated) in place of `--criterion-index` and `--owner-stage`. The daemon moves the stage to `NeedsAdjudication` and spawns a real session — with the full tool surface, running the disputed criterion itself — to judge it; `loom stage adjudicate` records that session's verdict, and a stage's own worktree session is refused so it can never judge its own dispute.

A criterion that fails only because of where completion runs (no network, unreadable git metadata, the command timeout, a sandbox denial) is disputed, never blocked: `--criterion-index` repeats, so one filing names every such criterion. After filing, the session runs `loom stage verdict <stage-id> --wait 540` once, in the foreground, with a shell-call timeout longer than the wait. It waits for the filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict (again while it prints `pending`); the session continues with what it prints. A credential, a host install or a decision only a person can make is not a dispute, and loom refuses a block while the latest `loom stage complete` shows a failing criterion; the agent runs `loom stage block <stage-id> "<what is needed and why>"`. A block, the agent's or the operator's, retires the stage's live session, so the agent's later exit is not filed as a crash, and shows the reason in `loom status`.

A repository's own commit hooks run inside `loom stage commit`, and a refusal does not stop a filing. The refusal text tells the session to fix what the hook names (the hook outranks a plan instruction, and lowering or removing a ratchet-file entry is always allowed) and to dispute or block as usual. The verdict notices of one dispute round accumulate in the stage's feedback file for the next session, and the first filing of a later round clears it. An accepted contract replacement is written to the worktree uncommitted; it is then an intact frozen file, which is not due for review while the latest unscoped round is on the current merge base, so the session stages the file and commits. `loom plan verify --strict` fails a criterion that negates a search over another command's output (`! cargo test | rg -q FAILED`), which passes whenever the command dies another way.

A verdict does one of three things: `Accept` patches the disputed list (`acceptance`, `wiring` or `wiring_tests`; an acceptance dispute may also patch `wiring`); `NeedsMoreEvidence` appends the judge's questions to the stage's feedback, up to a capped number of rounds; `Reject` moves the stage to `NeedsHumanReview`. After an `Accept` or `NeedsMoreEvidence` verdict on the last unanswered dispute, a session waiting in `loom stage verdict` goes back to `Executing` in place with its signal regenerated; the stage is re-queued for a fresh session only when no session waits. A verdict that lets the daemon complete the stage keeps the waiting session: a passed completion ends it, and a failed one resumes it with the failures. Every accepted amendment writes a numbered snapshot under `.loom/work/plan_versions/` plus an audit row.

An adjudicator narrows a criterion (replaces it with one that selects fewer tests, or deletes it) only on a failing base run: `loom check <stage-id> --criterion <n> --at-base` runs the criterion against the stage's base commit and records the result, and an amendment without that evidence is refused. A narrowing names every test it leaves out in `plan_patch.leaves_out` (`index`, `tests`, `runs_at`, `reason`); `runs_at` is `integration-verify`, `ci` or `nowhere`. A test the stage itself adds is never narrowed. Each accepted `leaves_out` entry is recorded as a hand-off, and the integration-verify signal lists them under `## Handed-Off Tests` (marked `(unverified)` when the base run did not count the failing tests), followed by `### Amendments` with every amendment of the plan: the full-suite criterion runs the tests that can run there, and a failure among them is the stage's to fix or dispute. The completion summary repeats both: `Adjudicators amended <n> checks in this plan.` and `Tests left out of a stage check:` followed by one line per hand-off.

Version 2 plans add five more dispute kinds, each filed once per review round with several ids: `dispute-findings` (a judge rules each finding `uphold`, `dismiss` or `defer` to a dependent stage that is not yet finished; integration-verify never defers), `dispute-contract` (`--contract <id>` repeats: one filing names every contract with the same cause; each `--replacement` file brings its own contracts, so a filing with replacements names none. Every change to a frozen file travels as a `--replacement <frozen-file>=<path>`, one per file, the complete replacement copied to `$LOOM_SCRATCH_DIR` and edited there, never the frozen file itself. The filing is refused while any frozen file in the worktree is edited, so restore it first with `loom stage contracts restore`. The judge reads each replacement and rules `accept` or `reject` on every contract. An `accept` must change something: a replacement it lets the daemon write (its own file's, or a harness file's), or the judge's `contracts` patch targeting it; a ruling that changes nothing is refused when recorded. A replacement is written into the worktree when every contract in its file is accepted, a harness replacement only when every ruling is accept, and the stage's whole frozen set is then re-frozen at bytes loom vetted: each written file at its replacement, every other recorded file at its frozen copy (put back if the worktree differs, a deleted harness file included), and only a new contract or harness file as the worktree holds it. A `reject` discards the replacement and leaves the worktree unchanged), `dispute-integrity` (`Accept` records the event as accepted at its current count or hash) and `dispute-criteria --field impact-tests` (for a failing impact-selected test selection the stage did not cause; `Accept` records the failure, and completion notes it while it fails no worse). A selection whose tests fail at the stage's merge base with at least as many failures counted is noted without a dispute; a build failure or unreadable output there still fails. The dispute names the ids (`IT-<runner>:<package>`) the last failing `loom stage complete` listed, and the judge reads loom's own record of those failures. `freeze-refusal` is filed by loom itself when a contract freeze is refused (the adjudicator may accept it with `contracts`, `harness` or `acceptance` patches). Each kind has its own budget of three disputes per stage, and a stage files at most six agent-filed disputes across all kinds (`freeze-refusal`, which loom files, is outside the six and keeps its budget of three). A filing past either limit sends the stage to `NeedsHumanReview`, and every dispute command prints what is left.

**Run limits.** A stage parks for a person after eight failed completion or check runs; a `loom check` failure counts only when it repeats the previous one, and the seventh and eighth counted runs print a `Run limit:` notice. It also parks after four counted review rounds over one file with a finding still open (an unscoped round counts for every file, a scoped round for the files it lists), and `loom stage review status` prints the budget and the files due. `loom stage human-review --approve` and `loom stage reset` release every limit; `loom stage retry` releases the run and review limits.

When an accepted `dispute-integrity` or impact-tests dispute, or a findings verdict that upholds nothing, is the stage's last open dispute and the worktree is clean, the stage stays in `NeedsAdjudication`, and a session waiting in `loom stage verdict` stays named. The daemon runs one completion job (`VerdictComplete`) on the committed tree, and `loom status` shows the stage adjudicating with no judge. A pass completes and merges the stage and ends that session. A failure, a cancel, an interrupt or a completion the daemon cannot start resumes the waiting session with the failures in its feedback, and the stage is re-queued for a fresh session only when no session waits. A kept session that dies, or that holds no verdict-wait lease and has a heartbeat older than 660 seconds, is retired, and the stage falls back to the sessionless hold. An operator-held stage is re-queued and stays held.

The plan-level `adjudication.max_amendments_per_stage` field bounds autonomous amendments per stage (default 10), so a multi-fix plan is not sent to a human part-way through. `loom stage amend` gives an operator the same audited path directly: it replaces, inserts, or deletes one element of a stage's `acceptance`, `wiring`, `wiring_tests`, `contracts`, `harness`, `artifacts` or `reachable` array, snapshotting and logging the change the same way. It is an operator command: it refuses to run in a stage session (`LOOM_WORKTREE_PATH` set), since a stage may not change its own checks.

## Knowledge System

Loom's answer to "every session starts from zero" is a three-stage pipeline: capture during execution, distill at the end of a plan, retrieve cheaply forever after.

### 1. Capture — session memory

While a stage runs, its agents journal to `.loom/work/memory/<stage-id>.md`, one journal per stage:

```bash
loom memory note "gotcha: worktree exclude lives at <worktree>/.git/info/exclude, not <dir>/.git/..."
loom memory decision "centralized plan lookup in plan/parser" --context "avoids an orchestrator→commands layering violation"
```

Entries are typed (`note`, `decision`, `change`, `question`). The last ten entries of a stage's own journal are embedded in the _recitation_ section at the end of every later ordinary signal for that stage (a re-spawn, a handoff successor), the position with the highest model attention. A recovery signal, written when a crashed, hung or retried session is recovered, carries the same recitation section; when the journal is empty it says so, while a fresh signal says so only when it resumes a stage from a handoff. A session can also read its journal with `loom memory list --stage <stage-id>`. Another stage's signal lists only the relevant findings of its accepted dependencies, in one capped Dependency Findings section, and its briefs boost the files those dependencies changed. Knowledge-distill curates every journal into `doc/loom/knowledge/`, which later plans read.

Memory is deliberately cheap and disposable. It is a working journal, not the deliverable.

### 2. Distill — memories become knowledge

A `knowledge-distill` stage runs at the end of a plan and performs the reduce step: it reads every stage memory, dedupes, and curates the survivors into permanent knowledge. Mistakes are rewritten as actionable prevention rules rather than anecdotes:

```markdown
## [Short description]

**What happened:** ...
**Why:** [root cause]
**Prevention:** [how to detect it earlier]
**Fix:** [what to do instead]
```

Procedural noise ("spawned agents", "ran tests") and anything recoverable from git history is dropped. The stage starts from `loom memory pending --group`, which prints corrections first, sorted by target file and heading so each one is applied with `replace-section`, then mistakes, decisions and the rest; a mistake that repeats one already in the tree becomes a proposal for a hook or a `loom plan verify` check rather than another paragraph. Every entry ends with a `loom memory resolve` receipt. `loom review` turns the same memories into a human-readable code-review document.

### 3. Retrieve — a tiered base agents can afford to read

Knowledge lives in `doc/loom/knowledge/` and is **tiered**: a generated `INDEX.md` (tier 0) maps the seven curated summary files (tier 1), which link out to per-category topic files (tier 2, e.g. `architecture/merge-flow.md`). Tier-1 files stay navigable summaries; detail lives in topics. The index is regenerated automatically on every knowledge write.

**Reading protocol** — agents read `INDEX.md` first for orientation, then the tier-1 summary for the area they are working in, then only the tier-2 topics they actually touch; a specific question is pulled with `loom knowledge context --query`, which returns the matching sections quoted. Inside a stage, the per-stage Knowledge Brief comes first. Loading the whole base defeats the point of tiering. Every session that starts inside a repository holding `doc/loom/knowledge/INDEX.md` also receives a one-paragraph pointer to it from the `knowledge-orient.sh` SessionStart hook, installed globally by `loom init`/`loom repair --fix`.

**Writing protocol** — when a tier-1 section grows past roughly 40 lines, move its body into a topic with `loom knowledge update <category>/<slug>` and leave a 2-4 line summary plus a relative link behind. Write the link as `[Title](category/slug.md)` in a tier-1 file: that is the tree's convention for references.

There is **no aggregate line budget** across the knowledge base. What matters is per-file size, and `loom knowledge check --strict` enforces it: a tier-1 summary is at most 250 lines with sections of at most 40, a tier-2 topic at most 400 lines with sections of at most 80, and the generated `INDEX.md` at most 16 KB. A tree that cannot clear those yet records its current issues once with `--write-baseline` and gates with `--baseline`, so only new issues fail. `loom memory note` refuses a `mistake:` note without a `Prevention:` and a `stale-knowledge:` note that does not name `<file>#<heading>` and a `Correction:`, so a correction can be applied mechanically.

**Retrieval is deterministic and offline.** `loom knowledge context --query <text>` returns a token-budgeted _context pack_: the tool chunks the curated prose, scores each chunk, fuses the per-channel rankings, and takes whole chunks in order until the budget is spent, always reporting what it left out. There is **no embedding model, no network call and no randomness** — a pack is a pure function of the bytes on disk and the query string, so the same query returns the same pack.

```bash
loom knowledge context --query "how does merge cleanup order work" --budget-tokens 3000
loom knowledge context --query "source graph coverage" --explain   # per-item scores and why each was selected
loom knowledge context --query "sandbox rules" --json              # machine-readable
```

Stage sessions do not have to ask. Signal generation embeds a per-stage **Knowledge Brief** built through the same single entry point, so what a stage receives at spawn and what you get from the CLI are produced identically. Loom records what each recipient was given, so a second retrieval in the same session skips what the first already quoted rather than repeating it.

`--scope` selects which channels to search: `knowledge` searches the curated prose, `source` searches the derived source graph of symbols extracted from the code, and `all` (the default) fuses both. The two are ranked separately — prose over chunk text, symbols over their scope and signature — and then fused, so one pack can mix curated prose with the exact symbols a query names. A symbol whose file the parser could not fully read is still returned, but without a high-confidence claim.

**The source graph maintains itself.** `loom init` and `loom run` publish a base layer for the current revision before anything else starts, and each stage's working-tree overlay is refreshed immediately before its signal is written — so a stage's brief describes the code as that stage will actually find it. Publication is advisory: when it cannot run, loom prints one line and carries on, because a missing graph must degrade retrieval rather than block a run. A base layer is keyed to a revision and so is never published from a dirty tree; there, `loom knowledge sync` builds a working-tree overlay instead and tells you which layer it wrote.

Codex's native `PreToolUse:apply_patch` hook checks every patched path against the file guards, and its `UserPromptSubmit` hooks use the same retrieval entry point and skill suggestions as Claude. Shell-based edits remain outside file-tool hook visibility and are reconciled by the next explicit graph refresh.

Run `loom knowledge sync` after editing knowledge outside the CLI; it reports whether both derived layers are current, naming the source-graph layer it produced — `base`, `local-overlay` or `skipped`, with the reason.

### Bootstrapping and maintenance

Agents populate knowledge during orchestration: a knowledge-bootstrap stage writes CONTENT, while `loom init` scaffolds the directory automatically. `loom knowledge sync` refreshes `INDEX.md` and rebuilds the derived retrieval artifacts.

Knowledge writes are protected by the sandbox defaults: agents update knowledge through `loom knowledge ...`, never by editing the files directly.

### Bootstrapping a repo not managed by loom

`loom knowledge bootstrap [--structural-only] [--refresh] [--dry-run] [--model M] [--effort E]` builds `doc/loom/knowledge/` from scratch for a repository that has no loom plans — retrieval needs the directory to exist before `sync`/`context` can do anything. It runs a deterministic host phase (scaffold the tree, rebuild the catalog and source graph, partition the repo into directory clusters with content digests) followed by an interactive foreground Claude session, run under a loom capsule, that writes knowledge only through `loom knowledge ...` and which is stopped, with no receipt written, when it shows no progress for `pressure.step_timeout_secs` seconds (default 1800), then a host finalization that refreshes the index and writes a receipt. The session needs a host that can confine it; on one that cannot, nothing is started, and `--structural-only` is what runs there. The session reads user and project settings only, so a sign-in set only in `.claude/settings.local.json` does not apply to it.

- `--structural-only` stops after the deterministic phase — no model session is launched.
- `--refresh` narrows the work to clusters whose digest changed since the last receipt, any removed cluster, and any tier-1 file still at its template content; with nothing changed it prints `knowledge is current` and spawns nothing.
- `--dry-run` prints the work plan and the exact `claude` command it would run, without spawning anything. It keeps the session's capsule file and scratch directory, so that the printed command works.
- `--model`/`--effort` pick the model and effort for the semantic session, same values as elsewhere in loom.

The command refuses to run inside a stage session — knowledge stages (`knowledge-bootstrap` and `knowledge-distill`) write knowledge through `loom knowledge update` instead. The committed receipt `doc/loom/knowledge/.bootstrap-receipt.json` records one digest per cluster; commit it alongside the generated knowledge files so `--refresh` reports current across clones, not just locally.

## Model Allocation

Every stage's main agent is an **orchestrator**; the model and effort it runs come from its stage type's default, which the operator can override:

| Stage type           | Default model | Default effort |
| -------------------- | ------------- | -------------- |
| `standard`           | `sonnet`      | `medium`       |
| `knowledge`          | `opus`        | `medium`       |
| `knowledge-distill`  | `sonnet`      | `medium`       |
| `integration-verify` | `opus`        | `high`         |

Configure either default per stage type in the `[models]` section of `~/.loom/config.toml` (user tier) or `<repo>/.loom/work/config.toml` (project tier, resolved per key — a project section that sets only one of these keys still lets the rest fall through to the user config):

```toml
# ~/.loom/config.toml or .loom/work/config.toml
[models]
standard_model = "sonnet"
standard_effort = "medium"
knowledge_model = "opus"
knowledge_effort = "medium"
knowledge_distill_model = "sonnet"
knowledge_distill_effort = "medium"
integration_verify_model = "opus"
integration_verify_effort = "high"
code_reviewer_model = "opus"
code_reviewer_effort = "high"
code_reviewer_followup_model = "sonnet"
contract_writer_model = "opus"
contract_writer_effort = "high"
adjudication_model = "opus"
adjudication_effort = "high"
adjudication_edit_model = "sonnet"
adjudication_edit_effort = "medium"
merge_model = "sonnet"
merge_effort = "medium"
# standard_code_reviewer_model = "opus"  # Omit to use code_reviewer_model.
```

A plan stage's `model` and `reasoning_effort` fields override both config tiers for its main session. The spawn guard refuses a `loom-code-reviewer` spawn whose model or effort differs from the configured reviewer pair of that round, naming the values to re-issue it with. The first review round uses `models.code_reviewer_model`, with `models.standard_code_reviewer_model` taking precedence when set for a standard stage. Follow-up rounds use `models.code_reviewer_followup_model`. `models.standard_code_reviewer_effort` and `models.code_reviewer_followup_effort` set the effort of those two rounds; each falls back to `models.code_reviewer_effort`, which the other rounds use. In integration-verify, the main session coordinates the gate while the prober and first-round reviewers default to Opus through their own settings. The contract test writer session uses `models.contract_writer_model` and `models.contract_writer_effort`.

Merge resolvers start on `models.merge_model` and `models.merge_effort`. Later attempts on the same merge run on at least Opus at effort `high`. When the conflict is confined to the knowledge `INDEX.md` or to paths the plan lists under `loom.regenerated`, loom regenerates them (the index by its own command, the others by the declared command run in a scratch checkout of the merged tree) and starts no resolver session; a failing command leaves the conflict to the resolver.

Adjudication runs on `models.adjudication_model` and `models.adjudication_effort`. An integrity dispute made only of assertion edits and a contract dispute whose replacements keep every assertion statement use `models.adjudication_edit_model` and `models.adjudication_edit_effort`.

The plan divides implementation into units with their own briefs. The daemon schedules them. The orchestrator reads the gate and commits. In a `standard` stage the gate is the one the daemon starts when the last worker returns; `loom check` reads it and runs scoped checks, and in a plan with two or more standard stages the full suite is listed only in the `integration-verify` stage, which keeps its own gate. Either way the orchestrator owns the fixes and the commit. It makes a change itself only when that is cheaper than a spawn: at most 20 changed lines in at most 2 files it has already read, proven by one command; a fable session delegates even those. The orchestrator gives each independent piece its own worker. It spawns Claude workers **by agent type** and the daemon starts native Codex and agy workers from the stage's unit queue, on the lane each unit names.

| Agent                           | Model                                                               | Use for                                                                                                                                                                                                                                                                                                                                          |
| ------------------------------- | ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `loom-software-engineer` | Sonnet (effort medium) | Pieces that need open-ended exploration or are too large to brief in detail. Takes `effort: high` to debug or converge failing tests. |
| `loom-software-developer` | Haiku (effort high) | The default for a brief that settles every decision. Callers pass `effort: medium` for mechanical edits. |
| Native Codex worker             | Codex GPT-6.1 Terra or GPT-6.2 Sol (GPT-6 Luna for mechanical work only; GPT-6.3 Astra after a lower tier failed or on explicit request) | Codex lane, licensed only on stages listing codex in `implementers` and chosen per piece: Terra for well-specified implementation, integration tests, boilerplate, scaffolding and simple unit tests; Sol for a substantial well-specified unit or a Terra unit that failed once; Luna takes mechanical work; Astra only after a lower tier failed or when the user or plan asks                           |
| Native agy worker               | agy gemini-helium or gemini-4-neon (gemini-4-carbon when the lower tiers fail the piece, or when the user or the plan asks) | Agy lane, licensed only on stages listing agy in `implementers`, chosen per piece and run under the Codex lane's rules: helium for well-specified implementation, integration tests, boilerplate, scaffolding and simple unit tests; neon at effort medium for a substantial well-specified unit or a helium unit that failed once; carbon when the lower tiers fail the piece, or when the user or the plan asks |
| `loom-senior-software-engineer` | Opus (effort medium)                                                | Architecture across modules, new algorithms, concurrency and distributed systems, security-sensitive code, bugs of unknown cause; a failed attempt is respawned at `effort: high`                                                                                                                                                                |
| `loom-lead-engineer`            | Opus (effort medium)                                                | Owns one self-contained sub-system whose 2-3 narrow pieces across files share a design decision not yet settled: designs it with a team of at most 3 typed subagents, briefs their pieces and reviews and verifies their work; never a small or single-file change, one hard piece, pieces whose interfaces are already pinned, or reading alone |
| `loom-code-reviewer`            | Opus                                                                | Read-only code, security, and architecture review                                                                                                                                                                                                                                                                                                |
| `loom-logic-prober`             | Opus (effort high)                                                  | Proves the invariants of changed logic and runs scratch-only probes once, beside the queued unscoped review of a logic-risk stage (the first review round without a queue)                                                                                                                                                                        |
| `loom-advisor`                  | Fable                                                               | Diagnosis after an Opus implementer failed — advice returned, nothing written                                                                                                                                                                                                                                                                    |

`loom-software-developer` has the `Skill` tool and loads the skills its brief names. It is a default, not a proven saving: after a run that used it, read the Attribution section for its median first-request resident, then compare its whole cost per transcript with `loom-software-engineer` transcripts (divide each type's `by_agent_model` usage row by that row's `transcripts`, and count any task respawned at a higher tier against it). Route its work back to `loom-software-engineer` if the whole cost does not fall.

Fable-tier work — visual/UI design or extremely challenging algorithmic design — has no dedicated agent type; it is spawned with an explicit model override rather than relying on inheritance.

`loom-lead-engineer` is the one implementer type that spawns subagents. It fits a stage that holds a self-contained sub-system whose 2-3 narrow pieces share a design decision not yet settled; pieces that share none, or whose interfaces the plan or the orchestrator already pinned, go to workers directly, one hard piece to `loom-senior-software-engineer`, and reading to `Explore` at `effort: medium` (Haiku to locate, `model: sonnet` to read behaviour). Outside a daemon-run stage it can coordinate a 2-level hierarchy, with `model: sonnet` when its territory needs no design judgment. Its team members are leaves; the stage's main agent keeps the gate, the review loop and git.

The [native Codex worker](#native-codex-workers) row requires the `codex` CLI and a qualified worker boundary. If either is unavailable, `loom run` warns and continues, and the stage signal names the fallback. The [native agy worker](#native-agy-workers) row needs the `agy` CLI, a qualified worker boundary and loom's own agy sign-in (`loom agy login`), with the same fallback.

This is why savings come from delegation rather than downgrade: an untyped subagent inherits the spawning session's model, so the spawn guard denies it inside a stage and, elsewhere, when it names no `model`. A failure against clear acceptance moves the work up one tier: Haiku to Sonnet, Sonnet to Opus at medium, Opus at medium to Opus at `effort: high`; a native unit whose own attempt fails moves up its own provider's ladder (Codex Luna, Terra, Sol, Astra; agy helium, neon, carbon), leaves the provider on a later attempt only when its lane is unavailable, and at the top rung is an exception the daemon queues on Claude Opus (see [Admission and ceilings](#admission-and-ceilings)). Only after an Opus implementer fails at `effort: high` does `loom-advisor` diagnose, which is rare. `loom usage` attributes every transcript to its stage and every subagent to its requested model, from the worktree directory name and the spawn record when no hook ledger exists, so a misrouting shows in `by_agent_model`.

A stage omits `model` and `reasoning_effort` by default, so the stage type's configured default applies. Set either field only as a deliberate per-stage override (`low`, `medium`, `high`, `xhigh`, `max` for effort). `ultracode: true` licenses a stage for large multi-agent fan-out; it is per-stage opt-in so the cost decision stays explicit.

### Native Codex workers

Loom's daemon starts each worker from the stage's unit queue on the lane its unit names, runs one supervisor per worker, and stores the record under `.loom/work/native-workers/`. The worker runs `codex app-server` in a boundary with a private Codex home and network access through an allowlist proxy to the model provider. Your personal Codex configuration, rules, hooks and MCP servers stay outside that home. The worktree is writable with `.loom`, `.git` and `.claude` read-only. Each worker has a 1500 s deadline; no count of running workers is bounded by default. Inside a gated stage, direct `codex:*` plugin spawns are refused.

```text
loom subagents watch --queue
loom subagents status --worker codex:<unit>
loom subagents result --worker codex:<unit>
loom subagents message --worker codex:<unit> --invocation <id> --delivery steer|next-turn --message-id <id> --text <text>
loom subagents cancel --worker codex:<unit> --invocation <id> --reason <text>
loom subagents start --unit-id <unit> --brief <absolute path>
```

Only the stage's main agent can request a fix, message or cancel a worker, and each of those commands runs alone in its own Bash call. While a worker of the stage runs, or its processes cannot be proven stopped, `loom stage reset`, `retry` (even with `--force`), `skip`, `commit`, `loom check` and `loom stage complete` are refused; an operator checks a worker with `loom subagents status --worker codex:<unit>` and, after inspecting the worktree, clears an unverified one with `loom subagents release --stage <stage> --invocation <id>`.

A worker's own subagents are switched on only after a probe of the provider has passed on this installation. The daemon runs the probe by itself, once per provider and program version, in the background beside the first unit it admits for that provider (the unit starts without subagents and never waits for it); a probe that could not run is tried again after 6 hours, and the user can run one by hand, outside a stage session, with `loom subagents probe --provider codex` (refused while the provider's key is false). A probe starts one short worker with children enabled and records whether the provider's stream reports each child's identity, start, end and tokens. For Codex, off means the worker has no subagent tools. For agy, a version whose program holds no subagent reporting fails the automatic probe without a paid run; agy cannot switch its subagents off, so it may still use them, and their tokens are in the unit's total. `native.codex_subagents` and `native.agy_subagents` (default true) turn a passing provider off and never turn a failing one on. `loom status` and `loom subagents status --worker <provider>:<unit>` show each provider as on, off by the key, off with the reason, or, for an agy without subagent reporting, as not reported. A Claude reviewer reviews what a worker's subagents wrote together with the unit, and their tokens are counted with the unit's in `loom usage`; subagents that reported no token figures are counted in a note of the provider's report, never a silent zero.

Native workers use a bubblewrap PID namespace on Linux. On macOS they run under one Seatbelt profile (`sandbox-exec`): the profile denies by default, grants the worktree and the worker's private temp directory and Codex home, denies writes to `.git`, `.loom` and `.claude`, and hides your own `~/.codex`, `.loom/work` and the Cargo configuration files above the worktree. macOS has no pid namespace, so loom proves a worker's processes gone from the process table (its session, group and environment marker) rather than from a namespace, and a worker's session files move into your Codex sessions directory only after that proof, so its tokens count in the totals after the worker is released rather than while it runs. macOS qualifies the lane with three live probes (`sandbox-exec` runs, a payload is confined, and Codex honours a controlled `CODEX_HOME`); a Codex installed as a script wrapper, or running loom from inside another sandbox, fails them. Known macOS limits: Codex's auth copy is read-only, so a token refresh does not persist; there is no pseudo-terminal grant; worker suites that bind `127.0.0.1` fail by design. If the host fails qualification, the stage signal reports why Codex is unavailable, and the daemon starts a first attempt on another licensed provider with room, on Claude when none can, and a retried unit on Claude. Loom's tests drive the worker with a scripted peer, so on a new host check that `codex --version` is 0.169.0 (the version the protocol was measured against) and run one real job on a disposable worktree, confirming that the report arrives, `git status` shows only the briefed files, and `loom usage` attributes the thread.

### Native agy workers

A stage that lists `agy` in `implementers` may hand well-specified pieces to the Antigravity
CLI (`agy`), started by the daemon from the stage's unit queue on the lane a unit names, and inspected, steered and cancelled through the
same `loom subagents` commands with the selector `agy:<unit>`. Agy units follow the Codex unit
rules: one concern per unit, the 1500 s deadline, a failed unit moves up its own provider's ladder, fixes of returned work go to a Claude worker, and no count of running workers bounded by default. The models are gemini-helium at
effort high, gemini-4-neon at effort medium for a substantial unit or a helium unit that failed
once, and gemini-4-carbon when the lower tiers fail the piece, or when the user or the plan asks. A top-rung unit moved to agy also starts on gemini-4-carbon. Each worker runs inside the same worker boundary as a
Codex worker, with a private agy state directory whose rules file is loom's AGENTS.md doctrine;
agy's own command sandbox adds no network isolation, so the boundary's allowlist proxy is the
only network limit. Its subagents follow the Codex rules above, with `loom subagents probe --provider agy` and `native.agy_subagents`.

Loom keeps its own agy login, apart from the operator's. Sign it in once:

```bash
loom agy login          # runs agy's no-browser sign-in against loom's login home
loom agy status         # CLI found, boundary qualified, login signed in
loom agy status --live  # also runs one small confined prompt
```

When the lane is unavailable, `loom run` warns and the daemon starts a first attempt on another
licensed provider with room, on Claude when none can, and a retried unit on Claude. The lane is measured on Linux; macOS is untested.

## Sandbox Configuration

Loom supports plan-level defaults plus stage-level overrides.

```yaml
loom:
  version: 1
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read:
        - "~/.ssh/**"
        - "~/.aws/**"
      deny_write:
        - "vendor/**"
      allow_write:
        - "src/**"
    network:
      allowed_domains: ["github.com", "crates.io"]
      additional_domains: []
      web_tools: []
      allow_local_binding: false
      allow_unix_sockets: []
```

Note: only `knowledge` and `knowledge-distill` stage sessions and merge sessions are granted writes to `doc/loom/knowledge/**` (`sandbox/config.rs`, `knowledge_access`), because the knowledge CLI runs inside the sandbox; every other session has the directory denied in `denyWrite` and as an `Edit` rule, completion rejects a `standard` or `integration-verify` stage whose diff touches it, and such a stage records a correction with `loom memory`. A plan's own `deny_write` entry for the directory is ignored for the sessions that hold the grant, and `loom plan verify` warns about it. Plan-configured `excluded_commands` are rejected because broad executable exemptions bypass the host sandbox. When sandboxing is enabled, generated settings use host `denyRead` rules for sensitive paths and `failIfUnavailable: true`; failure to write those settings blocks session spawn. Unit tests pin the generated policy and blocked-spawn behavior. Every session capsule also read-denies, for Bash and every command it starts, the common credential files (`~/.netrc`, `~/.npmrc`, `~/.git-credentials`, `~/.pypirc`, and the gh, docker, kube and cargo token files), and `~/.codex/auth.json`. Licensing Codex adds no write access to `~/.codex` or Codex network domains to the stage session. The file tools are outside that list: in a worktree `worktree-file-guard.sh` refuses paths outside it, and `credential-guard.sh` checks file-tool paths against the session capsule's `denyRead` list in every session kind (a single-slash entry is read as an absolute path and as a project path). The capsule also denies the tools that run outside the Bash sandbox: LSP, RemoteTrigger, CronCreate, PushNotification, WebFetch, WebSearch, and Workflow everywhere except the stage session of an `ultracode` stage. WebSearch and `WebFetch(domain:<host>)` are opt-in through `sandbox.network.web_tools`, each host inside the same section's `allowed_domains` or `additional_domains`; while a host is opted in, an unlisted `WebFetch` host is decided by the permission mode. `deny_read` and `deny_write` entries holding `../` never reach the OS sandbox. A credentialed check of these denies against a live Claude Code session is the manual [sandbox release checklist](doc/sandbox-release-checklist.md).

The sandbox ignores an `allow_write` path that does not exist when a session starts. Loom therefore creates the absent directories a stage's `allow_write` names (absolute or `~/`) before it starts the session. End an entry with `/` or `/**` to mark a directory; a plain entry whose name reads as a file (`~/.npmrc`, `~/state/db.sqlite3`, `~/.vault-token`), or is a hidden name directly in your home that loom does not know as a directory (`~/.lesshst`), is not created. For a path loom does not or cannot create, it logs a warning and starts the session without that grant; create the path yourself and retry the stage.

### Sensitive files

In every project, loom keeps agents out of files that hold secrets: `.env` and its variants, private keys and keystores, credential files such as `.netrc`, `credentials.json` and `secrets.yaml`, and state files that carry secrets, such as `terraform.tfstate` and `kubeconfig`. Templates such as `.env.example` stay readable. A built-in hook refuses the call in Claude Code, Codex and agy, for the file tools and for shell commands that would print, copy or overwrite such a file. Native Codex and agy workers load no hooks, so the worker boundary makes the files unreadable there, and planning sessions also deny them to shell commands through the OS sandbox (unless `plan.sandbox` is off).

Handing a file to a program stays allowed (`docker run --env-file .env`, `ssh -i key host`), and so does creating a new `.env`. The hook stops an agent from opening these files; a program the agent runs can still load them.

Two user settings change the list. `guard.sensitive_files_extra` closes more files; `guard.sensitive_files_allow` opens files again and wins over both the built-in names and the extra list:

```bash
loom config -k guard.sensitive_files_extra 'secrets/,*.sql.gz,myproject/config/prod.yaml'
loom config -k guard.sensitive_files_allow 'tests/fixtures/*.pem,ci/dev.env'
```

An entry without `/` matches the file name, one with `/` the end of the path, and one ending in `/` everything below that directory; `~/` is your home. Entries are separated by commas and hold no braces; `loom config -k` sets the whole list. Both settings apply to all projects and can also be edited in `loom config` and on the web settings page. A project cannot set them.

Agents can read, and are refused changes to, what this protection rests on: `~/.loom/config.toml`, the installed hook scripts, their registrations for Claude Code, Codex and agy, and the `loom` binary. In `.claude/settings.json` and `.claude/settings.local.json` they may still edit permissions, but cannot turn hooks off or remove loom's. `loom config` commands that name a `guard.` key are refused to agents too.

### Command Confinement

The `sandbox:` block above bounds the **agent session**. A separate control bounds the commands **loom itself runs from your plan** — every acceptance criterion, setup command, truth check, wiring test and dead-code check:

```yaml
loom:
  version: 1
  sandbox:
    command_confinement: confined # plan-level default; `inherit` to opt out

  stages:
    - id: build
      sandbox:
        command_confinement: inherit # per-stage override
```

| Level      | Behavior                                                                                 |
| ---------- | ---------------------------------------------------------------------------------------- |
| `confined` | **Default.** The child process environment is cleared and rebuilt from a fixed allowlist |
| `inherit`  | The child inherits loom's ambient environment                                            |

Plans are trusted artifacts, but trusted is not privileged: under `confined`, a plan line cannot read `GITHUB_TOKEN`, `AWS_*` or `ANTHROPIC_API_KEY` merely because you started loom from a shell that had them. The allowlist carries what a build toolchain needs to find itself — `HOME`, `PATH`, `USER`, `LOGNAME`, `CARGO_HOME`, `RUSTUP_HOME`, locale and terminal variables, `TMPDIR`, the proxy variables and the CA-bundle _locations_ (`SSL_CERT_FILE`, `SSL_CERT_DIR`, `NIX_SSL_CERT_FILE`). `SSH_AUTH_SOCK` is deliberately withheld, so an acceptance criterion that needs SSH auth fails by design rather than silently borrowing your agent.

> **What confinement adds.** Under `confined`, loom also runs each plan-authored command inside an OS boundary it builds for that command: bubblewrap (`bwrap`, with `--unshare-all`) on Linux, `sandbox-exec` on macOS. Inside that boundary only the working tree, a private scratch directory and the stage's build-cache directory are writable (the scratch holds the command's `TMPDIR` and `CARGO_HOME`; the stage cache, one directory per stage under your user cache directory, holds the Go, npm, pnpm, yarn, bun, uv, pip, Maven, Gradle, ccache and sccache caches and is removed when the stage is merged), the runtime and compiler installation directories, your Go module, Maven, Gradle and ccache caches (read-only seeds) and the toolchains installed under your home directory are readable, and verification commands get no network. On macOS a confined command gets no loopback either unless the plan or stage sets `sandbox.network.allow_local_binding: true`, and a failed run that prints a refused-bind code (`EADDRINUSE`, `FailedToOpenSocket`) carries a note naming that opt-in. A toolchain under your home directory is readable through its `PATH` entry plus, when the parent of that `bin` directory has a recognised install layout (Go, a JDK, Node, Gradle, a CI tool cache) and no project files, the whole install; a `PATH` entry, seed or symlink that leads through a writable directory grants nothing, so one command cannot widen what the next may read. On macOS a confined command cannot run Gradle: even building in-process (loom sets `GRADLE_OPTS=-Xmx1g`), Gradle binds a UDP socket for every cache lock and talks to its workers over loopback TCP, which the boundary denies. Gradle works under bubblewrap on Linux. Verification commands run in a host job the daemon starts, in a boundary loom builds on both platforms. `provision` entries always run in a boundary loom builds, with network so they can fetch dependencies, whatever `command_confinement` says. A host without the facility fails the command before any repository code runs. `command_confinement: inherit` adds no command-level boundary: the command keeps loom's ambient environment and runs inside whatever sandbox the calling process already runs in (the daemon's, for a host job). A stage worktree's `.claude/`, `.loom/` (except `.loom/cache/`) and `.loom-test/` are read-only to every command a host job runs: criteria, setup, contract runs, after_stage checks and `loom test`. A project's own gate commands and tests cannot write under those directories of the stage checkout; a command that does fails with `Read-only file system` (Linux) or `Operation not permitted` (macOS). A `.claude` or `.loom` tracked as a symlink refuses every confined command of the stage until it is a real directory. Every gate checks the policy loom generates; a launched command that is refused is checked by a test that runs in CI and in a developer's shell and skips inside a gate.

### Session State Confinement

Every spawned session — stage, merge, adjudication — launches from a settings capsule that denies writes to `.loom/`, `.claude/`, `.worktrees/`, the hooks directories, git hooks and config, and the git administrative directories of other stage worktrees, regardless of the filesystem rules above.

A handful of commands still need to reach that state from inside a sandboxed session: `loom memory ...`, `loom check`, `loom stage complete`, `loom stage contracts freeze`, `loom stage block`, `loom stage dispute-criteria`, `loom stage commit`, `loom handoff`, `loom stage merge --resolved`, and `loom worktree remove`. Each writes a one-shot ticket instead, picked up by a `PostToolUse` relay hook and applied by the daemon at most once through a per-session ledger. `loom request status <id>` reports whether the daemon has applied a given ticket yet.

The daemon also refuses to merge, or hand to a conflict-resolution session, any branch whose diff touches `.claude/`, `.mcp.json`, `.loom/`, or the in-repo hooks directory — the stage moves to `NeedsHumanReview` naming the offending paths instead.

### Signed Commits

A session does not run `git commit`. It stages its change and runs `loom stage commit <stage-id> -m "<message>"`, which runs the project's `pre-commit` and `commit-msg` hooks inside the sandbox and relays the staged tree to the daemon. The session then waits for the outcome in its own next Bash call with `loom request status <id> --wait 90`. The daemon makes the commit outside the sandbox with plumbing only, using your git configuration, so with `commit.gpgsign` set the commit is signed even though `~/.gnupg` stays unreadable to the session. Loom's own merge commits and the plan-completion commit are signed the same way. Merge-resolution sessions stage the merge with `git merge --no-commit --no-ff <target>` and commit it through the same command. A session whose environment has a session id but no scratch directory is refused, and the in-process commit of the operator's shell needs a readable `.loom/work/user.token`, which no session can read. Clearing the session id does not substitute for it.

The daemon signs unattended, so the signer must work without a prompt:

- **gpg**: run gpg-agent with a cached passphrase or a graphical pinentry. The agent forgets a cached passphrase after `default-cache-ttl` (600 s) of disuse and at most `max-cache-ttl` (7200 s) after first use, so raise both in `gpg-agent.conf` for a long run.
- **ssh**: load the signing key into an ssh-agent reachable through `SSH_AUTH_SOCK`.
- Put `commit.gpgsign` in a git config file, not in `GIT_CONFIG_COUNT` variables or `git -c`, which the daemon's environment does not see.

`loom run` refuses to start when `commit.gpgsign` is true and a probe signature fails, and it runs the probe twice: in your own environment and in the exact environment the daemon runs with. If a stage's commit later fails to sign, the stage is blocked: fix signing, then run `loom stage retry <stage-id>`. If loom's own merge commit fails to sign, the stage parks in `NeedsHumanReview`: fix signing, then `loom stage human-review <stage-id> --approve`.

### Startup Checks and Stalled Stages

`loom run` checks what a run needs before it marks the plan in progress, and refuses with the reason when a check fails. Stage sessions must be logged in: loom runs `claude auth status` in the same stripped environment stage sessions receive, not in your shell, because a login your shell can see through `$USER` or the Keychain may be invisible to a session. A logged-out result refuses the run and says whether your own shell is logged in; an inconclusive probe warns and continues. Other checks cover the sandbox prerequisites, the git version, command confinement, signing (above), and whether the daemon's socket path fits the operating system's limit for Unix socket paths (the repository path must be short enough that `.loom/work/orchestrator.sock` stays under 104 bytes).

A stage whose session stops answering is first re-queued for a continuation session, at most twice. A stage whose session never started work (no tool call and no context recorded within its response budget) is parked at once, because a re-queue would repeat whatever stopped it, and the reason says to run `claude /login` when the login probe reports a logged-out CLI. Either way the stalled stage ends in `NeedsHumanReview` with its reason (the silence, the budget, the last pane lines) and a desktop notification. Fix the cause, then run `loom stage human-review <stage-id> --approve`, which re-queues the stage and releases every budget that parked it: fix attempts, stall recoveries, merge handbacks, contract respawns, each dispute kind and the amendment cap. Raise `subagent_timeout_secs` on a stage that legitimately opens with a long foreground Claude subagent call, since it has no tool heartbeat until that call returns.

### Permission Mode

All stages default to `auto` (agents auto-accept any action their heuristics deem safe, since loom stages run autonomously with no human to answer prompts; the sandbox deny/allow rules are the safety boundary). Override per-plan or per-stage to tighten control:

```yaml
loom:
  version: 1
  sandbox:
    permission_mode: accept-edits # plan-level override

  stages:
    - id: my-stage
      sandbox:
        permission_mode: plan # stage-level override (takes precedence)
```

Valid values: `auto` (default), `accept-edits`, `plan`, `default`. `bypass-permissions` is rejected at init time. Every session capsule also sets `permissions.disableBypassPermissionsMode` to `disable`, so a session cannot switch itself to bypass mode.

### Remote Control

Claude Code's `--remote-control` flag lets the loom orchestrator drive spawned Claude sessions programmatically. Loom enables it automatically when prerequisites are met — no configuration required.

**Prerequisites (preflight check):**

- **Claude version** ≥ 2.1.51
- **Auth**: a claude.ai login, read from `claude auth status --json` run in the environment stage sessions receive. A console (API key) login, a logged-out CLI and an inconclusive probe all disable Remote Control.

The flag exits non-zero when its prerequisites are not met, so loom never passes it blindly. When preflight fails, loom falls back silently to standard mode and prints a one-line advisory at orchestrator startup (e.g. `⚠ Remote Control disabled: <reason>`).

**Configuration** — the `[remote_control]` section of `.loom/work/config.toml` carries a single switch:

```toml
# .loom/work/config.toml
[remote_control]
mode = "auto"   # default: enable whenever preflight passes
# mode = "off"  # never enable, regardless of preflight
```

Toggling `mode` takes effect on the next session spawn — no daemon restart needed.

**Fast crashes** — a session that crashes within 15 seconds of spawn while Remote Control is active disables Remote Control for the rest of that daemon run, logs it once, and retries the stage without the flag. Nothing is written to disk: a daemon restart tries Remote Control again from scratch. Set `mode = "off"` above to stop it from trying at all.

**Session naming** — every spawned session is named after its stage in the Remote Control UI: the stage name for stage sessions, and `Merge: <stage name>` and `Knowledge: <stage name>` for merge and knowledge sessions respectively. Claude binaries whose `--remote-control` flag doesn't accept a name argument automatically fall back to the bare flag — detected via a one-time `claude --help` capability check, no configuration needed.

## Terminal Sessions

Loom runs every orchestrated Claude Code session in its own detached tmux server, so it works the same
locally, over SSH, on a headless Linux box and under WSL. **tmux must be installed and on `PATH`.**
Without it `loom run` (background and `--foreground`) and any direct session spawn fail with
`Loom needs tmux on PATH to start sessions. Install tmux and retry.`; `loom init <plan>` prints the same
text as a warning and finishes. Plan verification, `loom config`, `loom status` and history keep working
without tmux.

There is no terminal selector: `loom init` and `loom run` take no `--backend`, and `loom config` has no
terminal key. A leftover `terminal` section in `~/.loom/config.toml` or `.loom/work/config.toml` is
ignored and can be deleted.

Upgrading from a release that opened native terminal windows: let running native-terminal sessions
finish, stop the old daemon, install tmux, then start the new binary with `loom run`.

### Running under WSL

WSL2 runs the published `loom-linux-x86_64` binary unmodified — it is an ordinary glibc ELF, and git
worktrees, the `.loom/work/` Unix socket and PID liveness checks all behave as they do on native Linux.

A stock WSL install ships no Linux GUI stack, which is fine: sessions run in detached tmux servers.
Install tmux and start the run:

```bash
sudo apt install tmux jq          # both required; ripgrep and fd are recommended
loom init doc/plans/PLAN-<name>.md
loom run
```

You watch the sessions from a Windows Terminal tab:

```bash
loom status --live       # live ledger dashboard
loom status --web        # browser dashboard: starts at 7373, then the next free port
loom attach              # tiled overview of every live session
loom attach <stage-id>   # attach to one stage
```

A run survives closing the window, and `loom attach` reconnects to one already in progress.

Two WSL-specific notes:

- **Keep the repository on the Linux filesystem** (`~/src/…`), not under `/mnt/c`. Loom creates a
  worktree per parallel stage and the daemon polls stage files every 5s; 9p latency across the
  Windows drive makes both crawl.
- **ARM64 Windows** has no published Linux ARM64 binary. Install the Rust toolchain inside WSL and
  build from source.

### One tmux server per session

Loom does **not** put every stage in one shared tmux server. Each session gets its own server on its
own socket, named `loom-<session-id>` under `$TMUX_TMPDIR` (else `/tmp`).

This is deliberate: a wedged or killed server takes down exactly one stage, instead of every stage
running in parallel. Liveness is tracked from PID files rather than by asking tmux, because a tmux
server whose agent process has died still reports the session as existing — which would hide the
crash from loom's monitor and prevent the retry.

### Attaching

```bash
loom attach              # tiled overview of every live session
loom attach <stage-id>   # attach directly to one stage's session
```

With no argument, `loom attach` builds a per-repo viewer window with one pane per live session, tiled.
With a stage id it attaches straight to that stage's session; while a contract writer works beside it, the overview lists the writer as a pane of its own. Both require a real terminal (a TTY). Detach with
the tmux prefix then `d` (default `Ctrl-b d`); re-run `loom attach` to reattach. `loom status --web
--terminals` enables the same view and control from the browser.

Panes in the overview are **live, writable terminals**, not read-only views: keystrokes go to the
agent, and `C-b x` closes that stage's pane. Detach the normal way with `C-b d`.

### Tmux unavailable

If tmux is not on `PATH`, `loom run` refuses to start; if it becomes unavailable mid-run, a spawn
fails with the same error naming the fix.

## Agent Teams (Experimental)

Loom enables agent teams in spawned sessions (`CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`) and injects team-usage guidance into stage signals.

Use teams when work needs coordination/discussion across agents (multi-dimension review, exploratory analysis). Use subagents for independent, concrete file-level tasks.

## State Layout

```text
project/
├── .loom/
│   ├── work/                  # orchestration state (mode 0700)
│   │   ├── config.toml
│   │   ├── stages/
│   │   ├── sessions/
│   │   ├── signals/
│   │   ├── handoffs/
│   │   ├── memory/            # per-stage journals
│   │   ├── archive/
│   │   ├── crashes/
│   │   ├── logs/              # per-session captured stderr
│   │   ├── pids/
│   │   ├── wrappers/
│   │   ├── orchestrator.sock  # daemon IPC socket
│   │   └── orchestrator.pid
│   ├── memory/archive/        # state of completed plans
│   └── cache/                 # derived caches
├── .worktrees/
│   └── <stage-id>/            # one per stage; its .loom/work links to the main one
├── doc/plans/
└── doc/loom/knowledge/
    ├── INDEX.md            # generated tier-0 map
    ├── architecture.md     # tier-1 summaries
    ├── patterns.md
    ├── ...
    └── architecture/       # tier-2 topics, one directory per category
        └── merge-flow.md
```

## Shell Completions

Loom provides context-aware tab completions for all commands, subcommands, flags, and dynamic values (stage IDs, plan files, session IDs, knowledge files).

### Quick Install

```bash
loom completions --install
```

Auto-detects your shell from `$SHELL` and writes completions to the standard location:

| Shell | Install Path                                      |
| ----- | ------------------------------------------------- |
| Bash  | `~/.local/share/bash-completion/completions/loom` |
| Zsh   | `~/.zfunc/_loom`                                  |
| Fish  | `~/.config/fish/completions/loom.fish`            |

Follow the printed post-install instructions to activate (e.g., for zsh, ensure `fpath=(~/.zfunc $fpath)` appears before `compinit` in `~/.zshrc`).

### Manual Setup

You can also write the completion script to a file yourself:

```bash
# bash
loom completions bash > ~/.local/share/bash-completion/completions/loom

# zsh — ensure ~/.zfunc is in fpath (add before compinit in ~/.zshrc):
#   fpath=(~/.zfunc $fpath)
#   autoload -Uz compinit && compinit
mkdir -p ~/.zfunc
loom completions zsh > ~/.zfunc/_loom

# fish
loom completions fish > ~/.config/fish/completions/loom.fish
```

### What's Completed

- Commands and subcommands (`loom stage <TAB>` shows all stage subcommands)
- Flags (`loom run --<TAB>` shows available flags)
- Stage IDs with smart filtering (`loom stage complete <TAB>` shows only executing stages)
- Plan files, session IDs, knowledge files (including aliases like `deps`, `tech`)
- Model names, trigger types, and more

## License

MIT

# 01 — Modes, deployment and identity

Settled: a23b18cf5e09 stub c82c00632c35

Part of the [Planner Collaboration — Product Vision](index.md).

This section defines the planner's two modes, how an operator starts and configures a hosted
planner, how people reach it over the network, and how the planner learns who each person is from
the sign-in provider in front of it. Roles and what each person may do are in
[section 02](section_02.md#roles); presence uses the identity defined here
([section 03](section_03.md)); running a hosted planner over time (repository, Claude account,
restarts, retention) is [section 09](section_09.md). Solo mode is the planner of
[feat-planner](../feat-planner/index.md) unchanged; this section refines feat-planner sections
[02](../feat-planner/section_02.md) and [12](../feat-planner/section_12.md) for hosted mode only.

## Two modes

The planner runs in one of two modes, supported equally:

- **Solo mode** is `loom plan` on a person's own workstation, as today: loopback by
  default, a printed URL carrying a per-process token, the browser opened for the user, browsers
  naming themselves, one authoring browser at a time, and `--host` with its plain-HTTP warning.
  Nothing in this feature adds to it. The one removal is the Share control in the header; the
  printed URL still opens the planner in any browser.
- **Hosted mode** is a planner the system runs on a VM, in a container or in Kubernetes, normally
  behind the organisation's sign-in provider, or as a quick open setup without one
  ([Hosting without a sign-in provider](#hosting-without-a-sign-in-provider)). Teammates reach it
  in their browsers from their own machines. Every collaboration behaviour in this feature (roles, presence, co-editing,
  shared chats, comments, reviews, history, the inbox) exists in hosted mode only.

The mode is chosen once, when the planner starts, and holds for the life of the process. A
browser can tell which mode it is in: hosted mode shows the person's avatar and name in the
header in place of solo mode's self-chosen name, and an open hosted planner also
shows its warning banner.

## Starting a hosted planner

An operator starts hosted mode explicitly, with the `--hosted` flag:

```text
loom plan --hosted [--host <ADDR>] [--port <PORT>] [--public-url <URL>]
                   [--provider <KIND>] [--trusted-proxy <ADDR-OR-RANGE>]...
                   [--sign-out-url <URL>]
```

The main settings can be passed on the command line, and every other setting takes a default, so
a common deployment needs no configuration at all. The full set of settings
([What an operator configures](#what-an-operator-configures)), including the sign-in provider's
details such as its key source and field names, lives in loom's own configuration under `.loom`,
beside all other loom configuration, and is read and changed with `loom config` (its editor or
its command line) like every other loom setting. There are two files, the project's
`.loom/work/config.toml` and `~/.loom/config.toml`, read setting by setting: a setting the
project's file gives wins over the same setting in the user's file. `loom config` can read and
write either file, and shows which file a setting's value comes from. The hosted planner has no
configuration file of its own, so an operator learns one place and one command for all of loom.
Where the file and a flag set the same thing, the file wins.

Without `--hosted`, `loom plan` is solo mode, whatever address it binds; binding a non-loopback
address never turns a planner into a hosted one, and a hosted planner never falls back to solo
behaviour, because a mode guessed from the network setup could silently drop the sign-in
requirement. A hosted planner never opens a browser and never prints a tokenized URL; `--no-open`
is accepted and changes nothing.

Defaults when neither a flag nor the file sets a value. A quick setup works with `--hosted` and
nothing else; each safer choice is a switch the operator turns on, and the planner warns at start
about each one left off:

| Setting | Default |
| --- | --- |
| Listen address (`--host`, `--port`) | All interfaces, on solo mode's default port, so the planner is reachable inside a container or pod. When that port is taken the planner tries successively higher ports until one is free, as solo mode does, and logs the port it bound. |
| Public URL (`--public-url`) | None: the provisioning around the planner decides the public address, and proxies may rewrite it. The planner takes the scheme and host each request reached the proxy with, as the proxy forwards them, and accepts any host name. Setting it pins one address: the planner then accepts only that host name and origin. |
| Sign-in provider (`--provider`) | None: an open planner where people pick a nickname ([Hosting without a sign-in provider](#hosting-without-a-sign-in-provider)). Each provider kind (`pomerium`, `entra-app-proxy`, `authelia`, `traefik-forward-auth`, `oauth2-proxy`) brings that provider's standard assertion or header names and, for Pomerium, its standard key source. |
| Trusted proxies (`--trusted-proxy`) | None: identity headers are accepted from any address, with a warning ([Sign-in providers](#sign-in-providers)). |
| Repository | The folder `loom plan` is started in ([section 09](section_09.md#the-repository)). |
| Runtime directory | The place outside the repository where solo mode keeps its own state for this project. An operator changes it only to put it on a persistent volume, as a container needs ([section 09](section_09.md#records-and-retention)). |
| Other settings | As each row of the table below says when it is left out. |

The planner checks the whole configuration, flags and file together, before it accepts any
request. A missing required setting, an unknown key, an unreachable sign-in provider key source,
or a repository the planner cannot use ([section 09](section_09.md#the-repository)) stops it with
a non-zero exit and one line per problem naming the flag or key. A hosted planner that started half-configured would either refuse
everyone or let in someone it should not.

Hosted mode is supported on Linux, the platform VMs, containers and Kubernetes nodes run, and it
behaves as Kubernetes expects of a workload: health and readiness checks, logs on standard output
and a graceful stop on SIGTERM ([section 09](section_09.md#operating-the-process)). Solo mode
keeps the platforms it has today.

## What an operator configures

A hosted planner's settings, each given by flag where one exists or in loom's configuration file
through `loom config`:

| Setting | What it decides |
| --- | --- |
| Public URL | Optional. The `http://` or `https://` address people open, for example `https://planner.example.com`. When set, the planner accepts requests only for this host name and origin. Unset, the public URL is whatever address the request reached the proxy at. The planner builds every link it shows from the public URL. |
| Listen address | The address and port the planner binds inside its environment, behind the provider or proxy. |
| Sign-in provider | Which kind of provider vouches for people and how its identity reaches the planner (below), with that kind's settings. |
| Sign-out URL | `--sign-out-url`. The provider's sign-out address, behind "Sign out" in the person menu. Optional except with Authelia; otherwise it defaults to the provider kind's standard address ([Requests without an identity](#requests-without-an-identity)). |
| Repository | The checkout the planner works in ([section 09](section_09.md#the-repository)). |
| Runtime directory | Where the planner keeps its records between restarts ([section 09](section_09.md#records-and-retention)). |
| Superowners | Optional. The stable identifiers or emails (stable identifiers only with Entra application proxy, [Sign-in providers](#sign-in-providers)) of the planner's superowners ([section 02](section_02.md#superowners-and-owners)). When set, these people are superowners and the first person to sign in is not raised; when unset, the first person to sign in to a newly installed planner becomes its superowner. The operator restores superowners by changing this setting and restarting. |
| Version pause | Optional, 45 seconds by default. How long nobody may edit a document before the planner makes a version of it ([section 07](section_07.md#when-a-version-is-made)). |
| Inbox read-item period | Optional, 30 days by default. How long a read inbox item stays listed before it leaves the inbox ([section 08](section_08.md#read-unread-and-how-long-items-stay)). |
| Claude turns at once | Optional, 4 by default. The cap on Claude turns running together ([section 09](section_09.md#claude-sessions)). |
| Web fetch rules | Optional. The planner-wide fetch policy (`ask`, `listed`, `only`, `always` or `never`) and the hosts it lists: those every session may fetch without asking in `listed`, the only ones it may fetch in `only` (below, [Planner settings](#planner-settings)). |

The Claude account or API key is not in this file: the operator supplies it through the
planner's environment, as [section 09](section_09.md#claude-sessions) describes. Loom's
configuration file holds no secret the planner would show to anyone, and a hosted planner shows
none of the settings that concern only the operator ([Planner settings](#planner-settings)).

## Reaching a hosted planner

People open the public URL in their browser. A hosted planner works behind the reverse proxies
and load balancers that organisations put in front of internal services: it is reached by host
name, through one or more proxies. The public URL may use `http://` or `https://`: the planner
neither requires HTTPS nor warns about plain HTTP, because securing the traffic is the job of the
provisioning and deployment around it (the provider, the proxies and the network). Where HTTPS is
used it ends at the provider or proxy; the planner treats the scheme and host the proxy forwards
(or the pinned public URL's) as the ones the browser used. This replaces solo mode's refusals of host names, HTTPS and reverse
proxies, which stay as they are in solo mode.

Links are plain addresses under the public URL: a feature, a document or a chat has a link a
person can paste into another tool, and opening it takes a member straight there after signing
in. A link never carries a token or grants access; what a person may do is decided by their role
([section 02](section_02.md)). There is no Share link with a token in hosted mode: access comes
from identity, which the sign-in provider establishes, so a link that leaks reveals only a
location. Revisit if teams need
to share with people outside the sign-in provider.

Live updates (presence, pointers, edits, chat) travel over the same public URL and through the
same proxies as the pages. An operator whose proxy cuts idle connections after 60 seconds or
more needs no special setting; the planner keeps its live connections active within that.

## Sign-in providers

A hosted planner with a sign-in provider has no sign-in screen of its own. The provider sits in front of the planner, signs people in
with the organisation's own accounts, and vouches for each request. Supported providers by name:
Pomerium, Microsoft Entra application proxy, Authelia, Traefik forward-auth and oauth2-proxy. The operator picks one per planner,
since each identity must mean one person. Azure's built-in sign-in for App Service and Container
Apps ("Easy Auth") is not supported: the first Azure deployment is a VM behind Entra application
proxy, and Easy Auth applies only to those hosting services. Revisit when a hosted planner runs on
one of them.

A provider vouches for a person in one of two ways, and the operator names which:

- **Signed assertion.** The provider adds a signed token (as Pomerium's identity assertion does)
  to each request. The planner checks the signature against the keys the operator names and
  accepts only an unexpired token issued for the address the request reached (the pinned public
  URL when one is set).
- **Trusted identity headers.** The provider or proxy adds plain identity headers (as Microsoft
  Entra application proxy, Authelia, Traefik forward-auth and oauth2-proxy can). With Entra
  application proxy the trusted address is that of its connector, the agent inside the
  organisation's network that forwards requests to the planner. Such headers prove nothing on their own: anyone
  who can reach the planner directly, around the proxy, can type any name into one. Listing the
  proxy addresses (`--trusted-proxy`) is the switch that closes this; the planner then accepts
  identity headers only from those addresses. Without the list it accepts them from anyone and
  warns at start, in the operator log: "WARNING: identity headers are accepted from any address.
  Anyone who can reach this planner without going through the proxy can act as any person. Set
  --trusted-proxy to the proxy's address to prevent this." A request that carries any of the
  configured identity headers more than once is treated as not signed in, so a client's copy of a
  header cannot ride beside the proxy's.

  With Microsoft Entra application proxy two stricter rules apply. The proxy is relied on to
  replace any header it injects that the browser also sent, as every such proxy does, though
  Microsoft does not document it; but it can replace only the headers the Entra administrator
  configured, and it can be bypassed. The planner refuses to start
  without `--trusted-proxy`. And the email it receives is shown but never identifies anyone:
  "Superowners" entries, grants and grants to people who have not yet signed in match the Entra
  object id only, so an email header the Entra administrator left unconfigured cannot make anyone
  a superowner or give them a role. The operator guide lists every header to configure in Entra
  and a check, run once on each new deployment, that forged headers sent through the public URL
  are ignored.

For either way the operator names which field carries the person's stable identifier, and
optionally which carry the display name, email, avatar and groups.

## Hosting without a sign-in provider

An operator who wants a quick setup may run a hosted planner with no sign-in provider: an open
planner. It is the irresponsible choice, offered on purpose for small trusted teams and trials.

- Anyone who can open the public URL gets in. On first visit a browser asks for a nickname, as
  solo mode's browsers name themselves; the nickname and a browser cookie are the person's
  identity. A person may change their nickname from the person menu. Nicknames are unique on
  the planner, compared ignoring case and surrounding spaces: a name someone else holds is saved
  with the next free number ("Dana" becomes "Dana 2", then "Dana 3"), so the same person in two
  browsers appears as "Dana" and "Dana 2". The first holder keeps the bare name, a number typed
  onto a held name counts on from it ("Dana 2" typed while "Dana" and "Dana 2" are held is "Dana
  3"), the name is shortened to keep the number within 32 characters, and a rename frees the old
  name. Nothing stops one person picking a name nobody holds that looks like another's.
- The planner prints a warning at start, in the operator log: "WARNING: no sign-in provider.
  Anyone who can reach this planner can join under any name and edit every feature. Set
  --provider to require sign-in." Every page shows a banner that cannot be dismissed: "Open
  planner: anyone with this address can join under any name." The banner stays on every page so
  nobody mistakes an open planner for a signed-in one.
- Every collaboration behaviour still works: presence, co-editing, shared chats, comments,
  reviews, history and the inbox, attributed to nicknames.
- Roles do not apply: everyone in an open planner is an owner of every feature and may create
  features, there is no superowner, and the People dialog and Roles control are not shown. A nickname anyone can
  copy cannot back a permission, so enforcing roles on it would mislead.
- The person menu shows "Change nickname" and no "Sign out". The nickname dialog (also the first
  visit's "Choose a nickname") takes 1 to 32 characters and shows a preview of the name tag the
  others will see: the avatar in the person's colour and the name that will be saved. When
  someone else holds the typed name, the dialog says so and shows the numbered name ("Dana is
  taken here. You will appear as Dana 2."), and the preview takes that name's colour.

The rest of this section describes a planner with a provider; where a rule depends on the
provider, it does not apply to an open planner.

## Identity

In hosted mode a person is who the provider says they are. Nobody chooses or edits their own
identity in the planner, and nobody can act as someone else.

Each person has:

- a **stable identifier**, the provider's subject or user id, which decides who someone is;
- a **display name** from the provider, else the email, else the identifier;
- an **email**, when the provider supplies one;
- an **avatar** from the provider's picture, else the person's initials on their identity colour
  ([section 03](section_03.md));
- the **groups** the provider supplies, if any, used only for roles granted to a group
  ([section 02](section_02.md#granting-roles)). Many providers report none, and the planner works
  fully without them.

The planner refreshes name, email, avatar and groups from each request, so a change made at the
provider shows the next time the person loads a page or reconnects. A changed display name
updates everywhere the person appears, including past comments, messages and versions, because
those record the stable identifier; a name changes when the organisation renames
someone at the provider, never inside the planner. Identity survives restarts: a person keeps their
roles, comments and history across them.

One person is one participant however many browsers, tabs or machines they use: each tab shows
in presence as the same person ([section 03](section_03.md)), and none locks another out. Two
people in one browser are two people, because each signs in through the provider. Names are
labels only; two people with the same display name stay separate, and the planner tells them
apart by email where it shows a list of people.

A person is known to the planner from their first signed-in request. The first person known to a
newly installed planner becomes its superowner unless the operator names the superowners
([section 02](section_02.md#superowners-and-owners)). Granting a role to someone who has never
signed in is [section 02](section_02.md#granting-roles)'s concern.

## Requests without an identity

Every request to a hosted planner, pages and live connections alike, must carry an identity the
provider vouches for. A request without one, with an expired or invalid assertion, or with
identity headers from an address not on the list, is refused and shows one screen: "You are not
signed in. Open <public URL> to sign in." with a link back through the provider. Nothing about
any feature is shown before identity is established.

A live connection stays tied to the identity it opened with. When the provider's session ends,
the planner closes the person's live connections within 5 minutes and shows the same screen;
anything the person had typed into a document is kept, under the timings of
[section 04](section_04.md). Five minutes bounds how long a signed-out person keeps watching,
without asking the provider on every keystroke.

Signing out is the provider's job: the provider holds the sign-in session, so the planner signs
a person out by sending them to the provider's sign-out address. The person menu always shows
"Sign out". It goes to the sign-out URL the operator set, or else to the standard address of the
provider kind on the host the person reached the planner at: `/oauth2/sign_out` for oauth2-proxy, `/.pomerium/sign_out`
for Pomerium and `/_oauth/logout` for Traefik forward-auth. Entra application proxy has no
sign-out address on the planner's host, so its default is Microsoft's common sign-out address,
`https://login.microsoftonline.com/common/oauth2/v2.0/logout`, which ends the person's Entra
session whatever their tenant. Authelia signs out on its own portal
host, so with Authelia the planner refuses to start until the operator sets the sign-out URL.

## Operators inside the planner

The operator configures the planner through flags, `loom config` and the environment and has no
special role inside the app. An operator who also signs in is a person like any other, with the
level and roles the planner gives them. The operator's one say over people is the "Superowners"
setting ([What an operator configures](#what-an-operator-configures)): it names the superowners
up front, so nobody else can become superowner by signing in first, and it restores superowners
when all have gone. Inside the app, superowners manage people
([section 02](section_02.md#superowners-and-owners)); planner settings stay the operator's.

## Planner settings

Every planner setting, in either mode, is stored in loom's configuration file and can be read and
changed with `loom config` and, where one exists, set by a flag. In solo mode the web UI's
Settings also show and edit the planner settings that apply while it runs, the web fetch policy
and automatic summary rebuilds, since the person at the browser is the only user; the rest are
set with `loom config`.

In hosted mode, settings that apply to the whole planner, and so to every feature and person, are
set only by the operator, by flag or through `loom config`. Nobody can change them from a browser; this
includes the web fetch policy and the list of hosts it uses. The policy is `plan.web_fetch_mode`,
one of `ask`, `listed`, `only`, `always` and `never` (feat-planner [section
12](../feat-planner/section_12.md), "Fetch policy"), and `plan.web_fetch_hosts` is the host list
that `listed` lets sessions fetch without asking and that `only` limits them to. A mode the planner
does not know is a startup problem, never `ask`. In hosted mode the app's Settings show read-only
those that tell a member what the planner will do for them. The web fetch pane is headed "Chosen by
whoever runs this planner": it names the mode and what it means, lists the hosts when the mode is
`listed` or `only`, and shows the two `loom config` commands the operator runs to change them, each
with a copy button; a fetch card in a chat offers no "Always allow". Settings that concern only the
operator, such as the listen address or the provider's details, are not shown. Settings that belong to one person
(theme, layout) stay theirs. Choices that bind one feature or one chat are made under the rules
of the section that owns them: a fetch permission granted in a chat is [section 05](section_05.md)'s,
and lasts no longer than that section says. Planner-wide settings stay with the operator even
for superowners, who manage people: a change from a browser would let one person widen what every
session may reach without the operator knowing.

## Help

The planner's Help (the header's Help button, or `?`) has a topic for a hosted planner, **Working
together**, listed after "Chat and sessions". It is written for a person who has just been given a
link and covers: choosing and changing a nickname on an open planner; the colour ring that
identifies each person and the people list; sharing a pointer and showing others' pointers;
following, including across features; the shared chats of a feature, addressing Claude with `@claude` and
`@name`; attaching a file or a project document in a chat; comments and mentions; Request review
and answering from the inbox; the inbox; version history; roles, and that everyone owns every
feature on an open planner; and the operator's web fetch policy. A scene shows a person's card
with Go to, Follow and Mention in chat. The Chat, Findings and Getting around topics say where a
hosted planner differs from a solo one. Help in solo mode shows the same topics; the descriptions
that apply only to hosted mode say so.

## Open questions

- **Does solo mode keep `--host` now that an open hosted planner exists?** Solo mode with
  `--host` gives full access to anyone holding the tokenized URL, with no collaboration
  behaviours and plain HTTP only. An open hosted planner gives every collaboration behaviour
  but lets in anyone who can reach it. Options: keep solo `--host` unchanged; or remove it and
  point people at `--hosted`, which needs a revision of feat-planner sections
  [02](../feat-planner/section_02.md) and [12](../feat-planner/section_12.md). Recommendation:
  keep it. It already exists, its token is the one gate an open hosted planner lacks, and it
  works on macOS and Windows, where hosted mode is not supported.
- **What does `loom plan --hosted` do on macOS or Windows?** Hosted mode is supported on Linux
  only ([Starting a hosted planner](#starting-a-hosted-planner)). This section does not say
  whether it refuses to start elsewhere. Options: refuse to start, with one line naming
  the platform; or start on any platform solo mode supports, with a warning at start that
  hosted mode is supported on Linux only. Recommendation: start with the warning, so a small
  team can run an open planner on a teammate's Mac. Supported still means Linux only: tested,
  documented and covered by the operator guide.

## Out of scope for this section

- Superowners, owners, who may create features, roles and granting them: [section 02](section_02.md).
- How a person appears in presence, identity colours and follow mode: [section 03](section_03.md).
- The repository, the Claude account, restarts, recovery and retention: [section 09](section_09.md).
- TLS certificates, DNS and the sign-in provider's own setup: the hosting environment
  ([section 09](section_09.md#left-to-the-hosting-environment)).
- Solo mode's access model, token and remote binds: [feat-planner section 12](../feat-planner/section_12.md).

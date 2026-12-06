# W2: people UI (nickname, avatars, person card and menus, pointer switches)

Read `doc/plans/briefs/planner-hosted-review/common.md` first (decisions D8 to D10, D12 and "Design
direction"). Load `loom-frontend-design`, `loom-react` and `loom-typescript` through
`Skill(skill="loom-skills", args="loom-frontend-design loom-react loom-typescript")` before
anything else.

You run as opus at effort high: the operator called these components horrible and asked for the
design pieces to go to the strongest designers.

## Files you own

- `web/src/plan/live/presence-bar.tsx`, `web/src/plan/live/presence-card.tsx`,
  `web/src/plan/live/tree-avatars.tsx`, `web/src/plan/live/people.css` (new) and their tests
- `web/src/plan/hosted/nickname-dialog.tsx` and its test and CSS
- `web/src/plan/header/**`
- `web/src/plan/live/people.contracts.test.tsx` is a frozen contract: do not edit it

The lead of this stage owns every other file under `web/src/plan/live/`, the palette and the CSS
variables `--live-colour-N` (it changes their values, never their names). Read, never edit, its
files. The atoms you use keep their names: `showOthersPointersAtom`, `shareMyPointerAtom`,
`followTargetAtom`, `followersAtom`, `presenceByFeatureAtom`, `personColour`. You may import from
`web/src/plan/chat/` (`roomDraftsAtom`, `refillRoomDraftAtom`, `roomTargetKey` in
`chat/room-drafts.ts`, and the chat panel's open atom, which you locate) but never edit chat files:
another stage is redesigning them in parallel.

## What the operator said

"The 'nickname' and 'avatar' (go to, follow) component and menus are HORRIBLE." Also: the UI for
sharing a pointer and viewing others' pointers is poor; colours are too alike; it is unclear how to
chat with someone in open mode.

## Where things are

- `presence-bar.tsx`: avatar stack (`PresenceAvatar` sets `--presence-avatar-colour`), "N
  following", and `PointerPreferences` (a popover with a `MousePointer2` icon, aria-label "Pointer
  settings", checkboxes "Show others' pointers" and "Share my pointer"; the icon shows no state).
  Rendered from `header/header.tsx:56` only inside a feature.
- `presence-card.tsx`: `presenceName`, `presenceLabel`, `PresenceTooltip`, `PresenceCard` (the Go
  to and Follow actions, Follow at about `:198`).
- `header/person-menu.tsx`: `PersonMenu` (own avatar; open mode shows only "Change nickname"),
  `nicknameDialogOpenAtom`.
- `hosted/nickname-dialog.tsx`: "Choose a nickname" / "Change nickname".
- Avatar ring rules now in `live/presence.css:80-95`; the lead removes them and you write the new
  ones in `people.css`.

## Required outcome (D10)

1. Avatars: initials or image with a 2 px ring in the person's colour and a 2 px gap, image avatars
   included; a stack that collapses to "+N" past a width, with every person reachable from it.
2. Person card (opens on avatar click, keyboard reachable, a proper menu with roles and arrow-key
   navigation): name in the person's colour swatch, where they are (document title or chat name,
   from their presence location), and actions "Go to", "Follow" / "Stop following", "Mention in
   chat". "Mention in chat" opens the chat panel and puts `@<name> ` at the start of the open room's
   draft (or a new chat's draft when none is open) through the room-draft atoms, then focuses the
   composer.
3. Own-avatar menu: your colour and name, "Change nickname", and the two pointer switches with
   visible on/off state ("Share my pointer", "Show others' pointers"); the separate pointer-settings
   icon goes. In open mode, one line says that everyone with the link sees you by this nickname.
4. Nickname dialog: a preview of how others see you (avatar with your colour), a clear field, the
   length rule stated, and Save disabled until valid.
5. Keep the accessible names the hosted journeys use: read `web/scripts/hosted/journey-live-presence.mjs`
   and `journey-open-planner.mjs` and keep their selectors working, or tell the stage orchestrator
   which journey lines must change (the lead owns `journey-live-presence.mjs`).

## Verify

```bash
cd web && node_modules/.bin/vitest run src/plan/live src/plan/header src/plan/hosted
cd web && node_modules/.bin/tsc -b --noEmit && node_modules/.bin/oxlint --deny-warnings && node_modules/.bin/oxfmt --check
```

Render the header with several people present at the skill's widths in a light and a dark theme.
Record design decisions with `loom memory decision`. Report what changed and anything left.

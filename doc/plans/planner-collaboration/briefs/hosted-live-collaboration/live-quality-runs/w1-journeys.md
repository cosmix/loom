# live-quality-runs W1: browser journeys

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md` (the "Harness"
row of "Consumed from plan 1") and any "interface-drift:" memory about the harness first. Then
read `web/scripts/hosted/harness.mjs`, `web/scripts/hosted/run-journeys.mjs` and one of plan 1's
`web/scripts/hosted/journey-*.mjs` files before writing anything; copy their use of the harness,
never recall it. You own only `web/scripts/hosted/journey-live-*.mjs` and
`web/scripts/hosted/live-kit.mjs`.

## What to build

Four journey files, each `export default async function (h)` as plan 1's runner expects, so
`scripts/hosted-journeys.sh [--only <journey>] <loom-binary> <out-dir>` and CI's "Hosted
journeys" job run them with plan 1's. Each starts the planner with `startHosted({ identity:
"headers", claude: "none", config })` the way plan 1's journeys do, sets `superowners` in
`config` (for example `{ superowners: "ada" }`) and grants roles with `h.grant(feature, personId, role)` as plan 1's journeys do (a
person with no grant is a viewer and needs none), signs them in with `h.as(personId, { name, email, groups })`, takes a screenshot per step into the run's out-dir,
and throws with the reason on any failed check or console error. Claude is replaced by a
scripted change: writing into `h.repo`. Shared helpers (typing into the editor, waiting for text
in another context, reading the file) go in `live-kit.mjs`.

- `journey-live-coediting.mjs`: two editors and a viewer on one section; both editors type in
  different paragraphs and see each other's text within 1 s; the viewer's rendered view updates
  and keeps its place; a scripted change rewrites the paragraph editor A is typing in: A's typing
  survives next to the new text, A sees the "changed this passage" notice, B does not; the file
  holds everyone's text within 3 s of typing stopping; the status reads "Saved".
- `journey-live-offline.mjs`: editor A goes offline (`context.setOffline(true)`), types, reloads,
  comes back online: A's text merges, B's edits made meanwhile remain, the overlap notice shows
  when both changed one passage.
- `journey-live-presence.mjs`: three people in a feature; the bar shows three avatars with the
  right locations; A's pointer over a word in a narrow window lands on the same word in B's wide
  window; C follows A, A scrolls and opens another document, C's view follows; C scrolls and the
  follow stops.
- `journey-live-history.mjs` (config `{ superowners: "ada", version_pause_secs: 2 }`: harness keys drop the `plan.` prefix and take typed values): after edits by two
  people and a scripted change, the timeline lists the versions with their kinds and
  contributors; a comparison colours each changed passage by its writer; restoring an older
  version arrives in the other person's open editor; a commenter sees no Restore.

## Done when

Each file parses (`node --check`), and `scripts/hosted-journeys.sh --only journey-live-coediting
loom/target/debug/loom <scratch dir>` runs from the session shell when the stage sandbox allows a
browser. Report how each journey is run and what it asserts.

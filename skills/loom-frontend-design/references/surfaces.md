# Surface Patterns By Product Type

Each pattern binds a mode (`SKILL.md` section 3), a structure, must-haves and anti-patterns. Must-haves and anti-patterns are checkable requirements: quote the rows that apply into worker and reviewer briefs. An existing product's own structure wins over any pattern here.

## 1. Quick Table

| Surface                         | Mode                    | Dials (variance, motion, density) | Structure                                                    | Must have                                                                                                   | Never                                                                                                                                                          |
| ------------------------------- | ----------------------- | --------------------------------- | ------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Landing page                    | Persuade                | 5-8, 4-6, 2-4                     | Hero, support, detail, proof, final CTA                      | Brand at hero scale, one visual anchor, one primary action, next section peeking                            | Card grid as first impression, stat strip in the hero (unless the figure is the most characteristic thing in the subject's world), sections repeating one mood |
| Pricing page                    | Persuade                | 3-5, 2-3, 4-5                     | Plans, comparison, questions, CTA                            | Real prices, the recommended plan marked by form, a comparison table that scrolls with a sticky header      | Hidden prices, three identical cards with one border tinted, tooltips holding plan limits                                                                      |
| Dashboard, monitoring           | Operate                 | 2-4, 1-3, 6-9                     | Toolbar, summary, primary table or chart, inspector          | What needs attention visible at a glance, time range, last updated, drill-down, filters in the URL          | Card mosaic, decorative charts, hero banner, hidden error states                                                                                               |
| Data table, list view           | Operate                 | 1-3, 1-2, 7-9                     | Filters, table, pagination or virtual scroll, bulk bar       | Sort, filter, column alignment by type, sticky header, row actions on keyboard, empty and no-results states | Cards per row, truncation without a full-value path, actions revealed by hover only                                                                            |
| Editor, workspace               | Operate                 | 2-3, 1-3, 6-8                     | Navigation, canvas, inspector                                | The document at the center, save state always visible, undo, shortcuts, panels that collapse                | Modals for routine edits, chrome heavier than the content, animated panel toggles on shortcuts                                                                 |
| Settings                        | Operate                 | 1-2, 1-2, 4-6                     | Section nav, grouped forms                                   | Search or clear section names, toggles applying at once, a save bar for batched forms, danger zone last     | One endless form, save button far from the change, cards around every group                                                                                    |
| Status, incident page           | Operate, public         | 2-3, 1, 5-6                       | Current state, components, incident timeline, history        | The overall state in one sentence at the top, timestamps with zone, per-component state, subscribe          | Color-only status, marketing copy, uptime rounded to a slogan                                                                                                  |
| Docs, knowledge base            | Read                    | 1-3, 1, 4-6                       | Side nav, article, on-page outline                           | Search, 65ch measure, copyable code, anchors on headings, version switch, previous and next                 | Hero illustrations per page, body below 16px, low-contrast code themes                                                                                         |
| Developer portal, API reference | Read with Operate parts | 2-3, 1-2, 6-7                     | Endpoint nav, description, request and response side by side | Discoverable endpoints, runnable samples, auth and rate-limit state visible, language switch remembered     | Buried endpoints, samples as images, a marketing page before the reference                                                                                     |
| Auth and short form flow        | Operate                 | 1-3, 1-2, 2-4                     | One column, one task per step                                | Labels, password manager support, paste allowed, errors beside fields, progress count                       | Split-screen stock art beside the form, disabled submit, cleared fields after failure                                                                          |
| Onboarding, first run           | Operate, rare           | 3-5, 3-5, 2-4                     | One decision per step, skippable                             | The product usable within the first step, sample data marked as sample, a way out                           | A tour of tooltips, carousel of features, blocking modal sequence                                                                                              |
| Conversation or activity stream | Operate                 | 1-3, 2-3, 5-7                     | Stream, composer pinned, context panel                       | Streaming text without layout shift, stable scroll anchoring, timestamps, retry on failure                  | Heavy chrome around messages, entrance animation per message, bubbles that waste the measure                                                                   |
| Email                           | Read or Persuade        | 2-4, 0, 3-5                       | Preheader, one message, one action, footer                   | Table layout at 600px, inline styles, real text over images, dark-mode-safe colors, plain-text part         | Web fonts as the only face, background images holding text, more than one primary action                                                                       |
| CLI and TUI output              | Operate                 | 1-2, 0-1, 6-9                     | Command echo, result, next step                              | Hierarchy by weight and indentation, color as a second channel only, `NO_COLOR` honored, 80-column safe     | Rainbow output, boxes around everything, spinners without a final state line                                                                                   |
| Game, showpiece                 | Experience              | 7-10, 7-10, any                   | The experience, then anything else                           | Playable or moving at once, a reduced-motion and low-power path, pause, sound off by default                | A landing page before the game, scenes inside a decorative card, untested canvas                                                                               |

## 2. Landing Page

```text
+----------------------------------------------------------+
| brand            nav . nav . nav             [Primary]   |
|                                                          |
|  Brand or offer at display scale          dominant       |
|  One sentence of support.                 visual,        |
|  [Primary action]  secondary link         full bleed     |
|                                                          |
|- - - - - next section peeks above the fold - - - - - - - |
+----------------------------------------------------------+
```

Section sequence, one job each:

| Section   | Job                  | Holds                                                                 |
| --------- | -------------------- | --------------------------------------------------------------------- |
| Hero      | Identity and promise | Brand, one headline, one sentence, one CTA group, one dominant visual |
| Support   | Explain              | One concrete feature, offer or mechanism, shown working               |
| Detail    | Deepen               | Workflow, product depth, atmosphere or story                          |
| Proof     | Prove                | Named customers, real figures with sources, a real quote              |
| Final CTA | Convert              | The same primary action, restated once                                |

- At most six sections. Each has one headline and usually one short sentence.
- The support section shows the product doing its job: a live component, a real screenshot at readable size, a short muted loop.
- Proof uses real names and specific figures. Without real proof, drop the section.
- Navigation: at most five links. The primary action repeats in the header after the hero scrolls away.
- Full-bleed hero sized to its content (block padding, no viewport-derived height), with the text column anchored to a calm area:

```css
.hero {
  position: relative;
  display: grid;
  align-items: end;
  padding-block: clamp(6rem, 18vw, 14rem) clamp(2rem, 5vw, 5rem); /* content and padding set the height */
  padding-inline: clamp(1.5rem, 5vw, 5rem);
  isolation: isolate;
}
.hero > img {
  position: absolute;
  inset: 0;
  z-index: -1;
  width: 100%;
  height: 100%;
  object-fit: cover;
  object-position: 70% 40%; /* keep the subject clear of the text column */
}
.hero-copy {
  max-width: 34rem;
}
```

- Check at 375, 768, 1440 and 1920 px that the next section peeks above the fold; adjust the padding, never a viewport height.
- Motion budget: one orchestrated, non-user-triggered moment (the hero entrance sequence or one reveal). Hover, press and open feedback on interactive elements sits outside that budget.
- Carousels only when the sequence tells a story, with previous, next and pause controls.

## 3. Dashboard And Monitoring

```text
+------------------------------------------------------------+
| Area name     [range v] [filter ......]        [Action]    |
| 3 failing . 41 passing . updated 12s ago                   |
|------------------------------------------------------------|
| primary view: table or chart with axes      | inspector    |
| rows sorted by what needs attention          | for the      |
|                                              | selection    |
+------------------------------------------------------------+
```

- Summary before detail: one sentence or strip that states the situation, then the working view.
- Encode state in form as well as number: a pill, a chip, an icon, a taller tick. Whatever needs attention sits first.
- A headline number shows its recent history and a delta against a named baseline. A figure without context is decoration.
- Charts carry axes, units, a faint grid, direct labels on small series and an emphasized endpoint. Data marks reach 3:1 against the ground. No pie or donut past five categories.
- Group with rules, dividers and whitespace. A card appears only where it is the unit of interaction.
- Semantic colors stay fixed across the product: one hue per state, checked for color-blind separation, always paired with a label or icon.
- Live values update in place with tabular figures and no entrance animation. Mark stale data.
- Headings name the area or the action: "Failing builds", "Last sync", "Top segments".
- The signature move lives in the primary view (a tick strip, a line map, a heat calendar drawn from the real data).

## 4. Data Table And List View

- Text left, numbers right, dates in one fixed format, status as a chip with text.
- Column widths follow content; the main column flexes; ids and timestamps use tabular or mono figures.
- Row height: 32-40px dense, 44-52px standard. Zebra stripes or hairline rules, never both.
- Sticky header and sticky first column on wide tables. Horizontal scroll stays inside the table container.
- Selection shows a bulk-action bar; the bar replaces the toolbar in place and does not shift the table.
- Sorting and filters live in the URL. A filtered-empty state says which filter removed everything and offers to clear it.
- Over about 50 rows: paginate or virtualize, and keep the scroll position on back navigation.
- Row actions are reachable by keyboard and visible on focus as well as hover. Up and down move between rows.
- Combine columns that need no sorting (name with email beneath, amount with plan).

## 5. Editor And Workspace

```text
+--------+-----------------------------------+-----------+
| nav    |  document or canvas               | inspector |
| tree   |  (the largest, calmest region)    | for the   |
|        |                                   | selection |
+--------+-----------------------------------+-----------+
| status: saved 2s ago . line 42 . 3 comments            |
+--------------------------------------------------------+
```

- Chrome recedes: the content region has the highest contrast and the most space. Panels use the surface one step from the ground.
- Panels collapse and resize, remember their state, and never animate when toggled by shortcut.
- Save state is always visible and specific: "Saving…", "Saved 2s ago", "Offline, 3 changes queued".
- Routine edits happen inline or in the inspector. Dialogs are for destructive or blocking decisions.
- Selection, hover and focus are three distinct treatments.
- A command palette opens instantly, with no entrance animation, and lists shortcuts beside commands.
- Presence, comments and cursors use a fixed, color-blind-safe set of hues with names attached.
- Toolbars: icon buttons with tooltips for tools, segmented controls for modes, at most one text button for the primary action.

## 6. Settings

- Group by what the person wants to change, in their words. One group per screen region with a plain heading.
- Each row: label, one line of consequence, the control aligned on a shared edge.
- Toggles apply at once and confirm at the control. Text fields in a group share one save bar that appears on change and names what changed.
- Destructive settings sit last in a separated zone, styled secondary until the confirmation step, which names the object.
- Show the current value everywhere; never make a person open a dialog to learn the state.
- Restyling an existing settings screen: keep the product's tokens, tighten alignment and spacing, fix states and copy. No new palette, no hero, no cards.

## 7. Status And Incident Page

- Line one states the overall condition in words and form: "All systems operational" or "Partial outage: uploads".
- Components listed with a state chip, each state carrying icon, text and color.
- Incidents as a timeline, newest first, each entry with a timestamp and zone, a plain description, and what happens next.
- History as a calendar or bar strip with exact percentages on hover and in a table alternative.
- Works without script, loads fast on a poor connection, and never depends on the system it reports on.

## 8. Docs And Long Reading

- Body 16-18px, measure under 80 characters (65ch default; serif slightly longer), leading 1.55-1.7, generous paragraph spacing.
- Headings step clearly, sit closer to the text they introduce, and carry anchors with `scroll-margin-top`.
- Code blocks: a designed theme from the palette at 4.5:1 or better, a copy button that confirms inline, horizontal scroll inside the block, language label where it helps.
- Side navigation shows the current location and collapses on small screens. The on-page outline highlights the section in view.
- Callouts (note, warning) use an icon, a label and a tinted ground. At most one per screen.
- Tables scroll inside their container. Images carry captions and outlines.
- One typographic signature is enough: a display face for titles, a drop cap, small-caps lead-ins, or hanging figure numbers.

## 9. Forms And Auth

- One column. Fields sized to their expected content. Related fields grouped under a plain heading.
- Optional fields marked "optional"; required is the default and carries no asterisk noise.
- Multi-step flows show "Step 2 of 4", keep entered values on back, and summarize before the final submit.
- Sign-in: email and password fields with correct `autocomplete`, a visible "show password" control, passkey or single sign-on above or below as equals, errors that say which credential failed only when that is safe.
- After success, say what happened and what comes next.

## 10. Email

- 600px single column built with tables and inline styles; system and web-safe fallback faces declared.
- The message in the first screen: one headline, two or three sentences, one button built as a padded link (bulletproof button), then secondary detail.
- Colors hold in clients that invert: avoid pure black on pure white pairs that flip badly, give logos a transparent-safe outline, declare `color-scheme` and `supported-color-schemes` meta tags.
- Images have `alt`, fixed dimensions, and carry no essential text. The email reads with images blocked.
- No motion beyond an optional short GIF with a meaningful first frame.

## 11. CLI And TUI Output

- Hierarchy comes from order, indentation, weight (bold, dim) and blank lines. Color is a second channel for state: one hue each for success, warning and error, plus dim for secondary text.
- Honor `NO_COLOR`, detect non-TTY output and drop color, spinners and cursor movement there.
- Fit 80 columns; wrap or truncate with a full-value path (`--wide`, `--json`).
- Align columns with spaces; right-align numbers; keep units in the header.
- Every long operation ends with a final state line that stands alone in a log: what happened, how long, what to run next.
- Errors: what failed, why, the fix, and the exact command to retry. Exit codes match.
- Symbols: use a small, consistent set with ASCII fallbacks. Box-drawing only where a frame carries meaning.
- TUI: one focused pane with a visible focus treatment, a status line with the keys that work now, and no animation on navigation.

```text
build  api-server                               ok      12.4s
build  web                                      FAILED   3.1s
  src/ui/Queue.tsx:42  type error: 'status' is possibly undefined
test   skipped (build failed)

1 failed, 1 passed in 15.5s. Fix the error above, then run: make build
```

## 12. Game Or Showpiece

- The first screen is the experience: full canvas or unframed scene, controls discoverable within it.
- Use a proven library for physics, rules engines, 3D and parsing. Custom SVG or canvas art only for assets specific to the concept.
- Budget: steady frame rate on a mid-range phone, assets lazy-loaded after first interaction, loops paused off-screen and in background tabs.
- Provide pause, mute (sound starts off), a reduced-motion path that keeps the concept, and a static fallback when the canvas fails.
- Verify with screenshots and a canvas pixel check at desktop and mobile sizes: nonblank, framed, moving, assets rendered.

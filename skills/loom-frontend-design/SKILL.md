---
name: loom-frontend-design
description: "Visual and UI/UX design for frontend work: direction, type, color, layout, states, motion, anti-generic tells, screenshot verification."
triggers:
  - frontend design
  - ui design
  - ux design
  - ui/ux
  - visual design
  - web design
  - landing page
  - design system
  - design tokens
  - color palette
  - typography
  - dark mode
  - light mode
  - user interface
  - redesign
  - restyle
  - mockup
  - wireframe
  - micro-interaction
  - hover state
  - empty state
  - loading state
  - responsive layout
  - css
  - tailwind
  - styling
  - frontend
  - ui
---

# Frontend Design

## 1. Overview

Load this skill for any stage or task that creates or changes something a person sees: pages, components, dashboards, forms, email templates. CLI and TUI output count too, for the principles that apply (hierarchy, color roles, states, copy, contrast).

Pair it with:

- `loom-accessibility` for ARIA, keyboard and screen reader depth (section 10 here is only the floor).
- `loom-react` and `loom-typescript` for framework mechanics.
- `loom-data-visualization` for charts.

The work has three parts: decide a direction (sections 2-3), build to the rules (4-12), prove it by looking at the result (13). Skipping the last part is the most common failure: code that was never rendered has never been reviewed.

## 2. Existing Design Language First

Before choosing any color, font or spacing, inventory what the project already has:

```text
rg -n -e '--[a-z-]+:' -g '*.css' -g '*.scss'     # CSS custom properties
fd -e css -e scss -e ts -e js 'theme|tokens|tailwind|design'   # token and theme files
rg -n 'font-family|@font-face|fontFamily'          # type in use
```

Also check: the component library in `package.json`, shared components directory, icon set, any style guide or screenshots in the repo or docs, and `doc/loom/knowledge/conventions*`.

Rules:

- Edits to an existing product match its established language: its tokens, spacing scale, radius, icon set, copy voice. Do not introduce a second font, a second accent or a new radius.
- A bold new direction applies to new surfaces with no precedent, or when the brief asks for a redesign or restyle.
- When the project has tokens, use them; a raw hex or pixel value in a component is a defect. When a needed value is missing, add one token to the token file instead of a one-off.
- Record the direction you found or chose (a short design brief, section 3) in the plan, the stage notes or the project's conventions, so later work reuses it instead of rediscovering it.

## 3. Design Direction

Write a compact design brief before any markup. Answer in this order.

1. **Purpose, audience, primary job.** What problem does this surface solve, who uses it, what is the one thing they must be able to do? If the brief omits these, propose them and state the assumption.
2. **One named tone, executed fully.** Pick a specific direction (for example: dense and instrument-like, warm editorial, quiet clinical, playful and rounded, severe and monochrome, retro terminal) and apply it to type, color, spacing, copy and motion together. Intentionality matters more than intensity: a restrained design and a maximal one both work when every choice serves the tone.
3. **The one memorable element.** A single distinctive thing a person would remember: a type treatment, an unusual layout axis, a signature interaction, a color used once. Everything else stays disciplined.
4. **Cues from the subject.** Take vocabulary, materials, shapes and data from the product's own domain: a shipping tool borrows from manifests and stencils, a finance tool from ledgers. Use real content (actual labels, plausible data, real names of things), never filler.

Then fix the tokens. The brief contains:

- 4-6 named colors (surface, text, muted text, accent, one or two status colors) with roles, not just values.
- Type roles: display, body, mono if needed; family, weights, scale.
- Spacing scale, radius set, elevation levels.
- Motion style: durations and easing family.
- An ASCII layout sketch of the main view.

```text
Brief: build-queue dashboard
Purpose: operators triage failing builds; primary job = find the failing build in under 5 seconds
Tone: instrument panel, dense, calm; one hot accent for failure only
Memorable: a horizontal timeline strip where each build is a tick, failures taller
Colors: surface #14161a, raised #1c1f25, text #e6e8eb, muted #8b919a, fail #ff5a4d, ok #4cc38a
Type: display none; body "IBM Plex Sans" 14/1.5; mono "IBM Plex Mono" for ids
Space: 4 8 12 16 24 32   Radius: 2 / 6   Elevation: none, borders only
Motion: 120ms ease-out for state, one 240ms stagger on first load
+------------------------------------------------+
| Queue        [filter ......]      [Retry failed]|
| |||||||||||||||||| timeline strip ||||||||||||| |
| id      branch     status    took    when       |
| ...                                             |
+------------------------------------------------+
```

After the brief, reread it and revise anything that could fit any similar page. Work in grayscale first (hierarchy, spacing, weight) and add color last. Do not converge on the same fonts, accent hues or layouts across tasks; each new surface gets its own answer from its own subject.

## 4. Generic-Output Tells

Each row is a pattern that marks output as unreviewed and generated. Find and fix them before reporting done.

| Group | Tell | Fix |
| --- | --- | --- |
| Color | Purple-to-blue gradient, cyan on dark, neon on near-black | Choose a hue from the subject's domain; one accent, used sparingly |
| Color | Gradient text on headings or metrics | Solid text; emphasize with weight or size |
| Color | Pure `#000` and `#fff` | Tinted near-black and off-white from the brand hue |
| Color | Gray text on a colored background | Use a shade of the background hue for text on it |
| Color | Dark mode with glows as the default look | Dark surfaces from the token set; separation by lightness steps |
| Type | Inter, Roboto, Arial, Open Sans or the system stack as the identity | Pick a deliberate family, or keep the project's if it has one |
| Type | Monospace everywhere as "technical" shorthand | Mono only for code, ids and aligned numbers |
| Type | One font weight throughout | Use 2-3 weights with clear roles |
| Type | Title Case On Every Heading | One casing convention, sentence case by default |
| Type | Large rounded icon above every heading; emoji as icons; mixed icon sets | One icon set, one stroke weight; icons only where they carry meaning |
| Layout | Everything in cards; cards inside cards | Cards for true containers only; use spacing and rules for grouping |
| Layout | Three equal cards in a row; identical card grids and heights | Vary spans (7+5, 8+4); let content set height |
| Layout | Centered hero stack; everything centered | Left-align body text; asymmetric compositions |
| Layout | Hero-metric template (big number, small label, accent) | Put the number in a sentence or table with context and a delta |
| Layout | Uniform spacing everywhere; `hr` between every section | Group tightly, separate generously; spacing alone divides sections |
| Layout | Two equal-weight hero CTAs; every button primary | One primary action per view; the rest secondary or tertiary |
| Layout | Equal-width footer columns; full-viewport hero on mobile | Size columns to content; cap hero height on small screens |
| Detail | Decorative glassmorphism, blur, glow borders | Solid surfaces; blur only where it shows depth the user needs |
| Detail | Thick colored border on one side of a rounded box | Background tint or an icon plus label |
| Detail | Decorative sparklines and meaningless charts | Remove, or bind to real data with axes |
| Detail | Default drop shadows; one radius everywhere; every gradient at 135deg | Two-layer shadows from an elevation scale; a radius scale by component size |
| Detail | Modal as the default answer to every interaction | Inline editing, popovers, drawers or a page |
| Motion | Bounce or elastic easing; fade-up on every element; parallax on every section | Exponential ease-out; one orchestrated reveal |
| Content | Lorem ipsum; "John Doe" testimonials; fake brands such as "Acme" | Real or realistic content from the domain |
| Content | Round-number stats ("10,000+", "99.9%") | Specific figures with a source or no stat |
| Content | Filler verbs such as `empower`, `unlock`, `supercharge` | Say what the product does in plain verbs |
| Content | Copy that repeats what is visible; heading plus redundant intro | Delete the repetition |
| Content | Hero headline wrapping to 5+ lines | Shorten to under 4 lines |
| Style defaults | Cream background + serif display + terracotta accent; near-black + one acid-green accent; hairline-rule broadsheet layout | These are common defaults now; pick from the brief's subject instead |
| Style defaults | Tracked all-caps eyebrow labels, middle-dot metadata strings, arrows on every link | Use only where the content needs them |

Meta rule: one tell is a signal; two or three together mark the page as unreviewed generated output. Cap decorative effects at 2-4 per page.

The brief's explicit wording overrides a ban. When the task asks for a purple gradient, a serif display face or a glass panel, build it, and build it well.

## 5. Typography

- Use one family, or two clearly distinct ones (display plus body). Two similar families read as a mistake.
- Build sizes from a scale. Fixed scale in px: 12, 14, 16, 18, 20, 24, 30, 36, 48, 60. Use at most 2-3 sizes inside one component.
- Body text is 16px at minimum on content pages; dense app UI may use 14px. Nothing below 12px. Display text starts at 32px.
- Fluid display sizes use `clamp()` with a rem floor so zoom still works:

```css
:root {
  --text-display: clamp(2rem, 1.2rem + 3vw, 3.75rem);
  --text-body: 1rem;
}
h1 { font-size: var(--text-display); line-height: 1.1; letter-spacing: -0.02em; text-wrap: balance; }
p  { text-wrap: pretty; }
```

- Weights: 400 body, 500 labels, 600 subheads and buttons, 700 headings. Avoid 300 and 800+ for UI text. De-emphasize with color or size, never with a lighter weight.
- Build hierarchy with weight and color first, size last.
- Line height: body 1.5-1.75, headings 1.1-1.3, buttons and badges 1.0-1.2.
- Line length 45-75 characters (`max-width: 65ch` on prose containers).
- Letter spacing: 0 for body, +0.05em to +0.1em for all-caps labels, -0.01em to -0.02em for large headings.
- All caps only for short labels. One casing convention across headings and buttons. Headings stay under 4 lines.
- Numbers in columns and live counters use `font-variant-numeric: tabular-nums`.
- Typographic glyphs: real ellipsis (`…`), curly quotes, a non-breaking space inside units and shortcuts (`10&nbsp;MB`, `Cmd&nbsp;K`).
- Load fonts with `font-display: swap`, preload the one or two critical files, and set a size-adjusted fallback so swapping does not shift layout (section 12).

## 6. Color and Theming

- Dominant colors plus sharp accents beat evenly spread palettes. Saturated color is reserved for actions, links, active state and status.
- Tint neutrals toward the brand hue (chroma 0.005-0.02 in OKLCH) so grays belong to the palette.
- Ramps: grays in 10 steps (50-900); primary in 5-9 steps with 500 as base, 600 hover, 700 active.
- Components use semantic tokens (`--surface`, `--text-muted`, `--accent`, `--danger`), never raw hex. Define roles for success, warning, error and info.
- Status never relies on color alone: pair it with an icon, text or shape.

```css
:root {
  color-scheme: light dark;
  --surface: light-dark(oklch(98% 0.005 250), oklch(18% 0.01 250));
  --raised:  light-dark(oklch(100% 0 0),       oklch(23% 0.012 250));
  --text:    light-dark(oklch(22% 0.01 250),   oklch(93% 0.005 250));
  --muted:   light-dark(oklch(48% 0.01 250),   oklch(70% 0.01 250));
  --accent:  oklch(58% 0.19 255);
  --accent-hover: color-mix(in oklch, var(--accent) 88%, black);
  --danger:  oklch(58% 0.21 27);
}
```

- Contrast: 4.5:1 for body text, 3:1 for large text (18pt or 14pt bold), UI component boundaries and focus indicators. Check both themes.
- Text over images or gradients gets a scrim or overlay that guarantees the ratio.
- Dark mode is a designed theme: set `color-scheme: dark` on `html` (native scrollbars and form controls follow), match the `theme-color` meta tag to the page background, give native `select` an explicit background and color, and separate surfaces by lightness steps instead of glows. Reduce saturation of large colored areas.
- Shadows use two layers (ambient plus direct); higher elevation means larger and more diffuse.

```css
--shadow-1: 0 1px 3px rgb(0 0 0 / .12), 0 1px 2px rgb(0 0 0 / .08);
--shadow-4: 0 25px 50px rgb(0 0 0 / .25);
```

- Borders are 1px and light. Prefer background contrast, a shadow or spacing to separate regions; reserve borders for inputs and dense tables.

## 7. Layout, Spacing and Hierarchy

- Spacing scale in px: 4, 8, 12, 16, 24, 32, 48, 64, 96. Every margin, padding and gap comes from it.
- Density bands: spacious 24-96 (marketing, reading), standard 16-64 (most product UI), dense 8-32 (app shells, internal tools, tables). Pick one band per surface.
- Component defaults: card padding 16-24, gap between cards 16-32, form groups 24 apart, label to input 8, input to help text 4. Icons 16 inline, 20 inside buttons, 24 standalone.
- Proximity: related items sit close, unrelated items sit far. Start with generous space and trim; squint at the page and check that the groups still read.
- One primary action per view. Use three levels of emphasis (primary, secondary, tertiary) for buttons and for text.
- Left-align body copy. Use asymmetric column spans (7+5, 8+4) over equal splits where content weight differs.
- Cards are for true containers (a thing with its own actions or identity). Do not nest cards.
- Responsive: design mobile-first and verify at 375, 768, 1024 and 1440 px widths. No horizontal scroll at any width. Never disable zoom (`user-scalable=no`). Recompose for small screens instead of shrinking: reorder, stack, collapse secondary content. Use `env(safe-area-inset-*)` for full-bleed layouts on devices with notches. Bottom navigation holds at most 5 items.
- Constrain content width on wide screens (`max-width` plus auto margins) so line lengths stay readable.
- Text resilience: design every text slot for short, average and very long input. Use `min-width: 0` on flex and grid children that hold text, `overflow-wrap: anywhere` for ids and URLs, `text-overflow: ellipsis` or `line-clamp` for lists, and give truncated text an accessible full-value path (title, tooltip, expand, detail view).
- Equal visual weight for everything is a hierarchy failure. If three things shout, none does.

## 8. Interaction and States

Every interactive element has all of these states, visibly distinct:

| State | Requirement |
| --- | --- |
| Rest | Looks interactive without hover (border, fill, underline or color) |
| Hover | Visible change; never the only affordance, since touch has no hover |
| Focus-visible | 2px+ outline at 3:1 contrast, offset from the element |
| Active | Pressed feedback (darker fill or 1px shift) |
| Disabled | Reduced contrast, `cursor: not-allowed`, explains why when it is not obvious |

Every view that loads or lists data also has:

| State | Requirement |
| --- | --- |
| Loading | Skeleton shaped like the final content; spinner on submit once the request starts |
| Empty | Says what belongs here and offers the next action |
| Error | Says what failed, why, and how to recover; offers retry |
| Long content | Wraps or truncates without breaking the layout |
| Partial or stale | Shows what is known and marks what is not |

Focus ring:

```css
:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
```

Never write `outline: none` without a replacement of equal visibility. Sticky headers and footers must not cover the focused element (`scroll-padding-top` or `scroll-margin`).

Rules:

- Targets: 44x44 CSS px recommended, 24x24 the WCAG 2.2 AA floor, with 8px between neighbors. Label and control share one hit area. Set `touch-action: manipulation` on controls to remove tap delay.
- `button` for actions, `a` with `href` for navigation. Links keep Cmd/Ctrl-click and middle-click behavior.
- Respond within 400ms (Doherty threshold). Anything slower shows a loading state immediately.
- Destructive actions get a confirmation naming the object, or better an undo window (toast with Undo for 5-10 seconds). Destructive buttons are visually distinct and never the default focus.
- Keep shareable state in the URL: filters, sort, tabs, pagination and selected item as query parameters, so reload and back work.
- Optimistic UI: apply the change immediately, roll back and show an error message when the request fails.
- `overscroll-behavior: contain` inside modals and drawers. Any gesture (swipe, drag) has a tap or keyboard alternative.
- Do not trap users in modals: Escape closes, focus returns to the trigger.

## 9. Motion

- One orchestrated moment beats scattered micro-effects. A single staggered reveal on first load, or one signature transition, carries more than hover wobble on every element.
- Motion explains: what changed, where something came from, that an action registered. Decoration alone is a tell.
- Durations: routine feedback 100-150ms, significant transitions (panels, route changes) 200-300ms. 600ms on a routine action is a defect. Vary durations by purpose and distance.
- Easing: exponential ease-out (quart, quint, expo) for entrances and state changes. Never linear, bounce or elastic for UI.

```css
:root { --ease-out: cubic-bezier(0.22, 1, 0.36, 1); }
.panel { transition: transform 240ms var(--ease-out), opacity 240ms var(--ease-out); }
```

- Animate `transform` and `opacity` only. Animate height with `grid-template-rows: 0fr` to `1fr`, not `height`. Never `transition: all`; name the properties. Set the correct `transform-origin`. Keep animations interruptible.
- Honor reduced motion: replace movement with a crossfade or nothing.

```css
@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after {
    animation-duration: 0.01ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.01ms !important;
    scroll-behavior: auto !important;
  }
}
```

- Motion that runs over 5 seconds beside other content needs a pause control (WCAG 2.2.2). Use muted, looping, `playsinline` video instead of GIFs.
- Nothing flashes more than three times per second.

## 10. Accessibility Floor

Minimums for every UI change (WCAG 2.2 AA). Load `loom-accessibility` for ARIA patterns, focus management and testing depth.

- Contrast 4.5:1 for normal text, 3:1 for large text, UI components and focus indicators.
- Focus indicator at least 2px and 3:1; focus not obscured by sticky content (2.4.11).
- Target size at least 24x24 CSS px (2.5.8). Dragging has a non-drag alternative (2.5.7).
- Do not ask users to re-enter information already given in the same flow (3.3.7). Authentication allows paste and password managers, with no cognitive test (3.3.8). Help links sit in the same place across pages (3.2.6).
- Semantic HTML before ARIA: `button`, `a`, `nav`, `main`, `label`, `table`. Headings in order, one `h1`. A skip link as the first focusable element.
- Icon-only buttons carry `aria-label`. Decorative icons are `aria-hidden="true"`. Images have meaningful `alt` or `alt=""`. Every control has a label.
- Toasts and async validation messages use `aria-live="polite"`.
- Content reflows at 200% zoom and at 320px width without two-dimensional scrolling.
- Color is never the only carrier of meaning. Truncated text has a full-value path.
- Everything operable by keyboard, in a logical tab order, with no traps.

## 11. Forms and Microcopy

Forms:

- Visible labels always; a placeholder never replaces a label.
- Use the right `type`, `inputmode`, `autocomplete` and `name`. Never block paste. Set `spellcheck="false"` on emails, codes and usernames.
- Keep the submit button enabled until the request starts, then show progress and disable. Disabled-until-valid buttons hide why the form fails.
- Inline errors sit next to the field, keep the user's input, move focus to the first invalid field on submit, and clear when fixed.
- Warn before navigating away from unsaved changes. Use progressive disclosure for long forms (sections, steps with a visible count).
- Format dates, numbers and currency with `Intl.DateTimeFormat` and `Intl.NumberFormat`, never by hand.

Copy:

- Active voice, plain words. Buttons are verb plus object ("Save API key", "Delete project"); never "OK", "Submit" or "Yes".
- Link text names its destination; never "click here".
- Errors state what failed, why, and how to fix it. Never "Something went wrong".
- Empty states offer a next action. Use numerals for counts. Keep one name per action across the product.
- Match the product's existing voice (section 2) and casing convention.

Laws of UX and heuristics to apply when judging a design:

| Principle | Apply as |
| --- | --- |
| Hick | Fewer choices per screen; default the common one |
| Miller | Chunk long lists and forms into groups |
| Fitts | Large, near targets for frequent actions |
| Postel | Accept input liberally (spaces, case, formats), output strictly |
| Proximity, common region | Group by distance and shared background |
| Peak-end | Polish the success state and the last step |
| Doherty | Respond under 400ms or show progress |
| Jakob | Follow conventions users know from other products |
| Nielsen 1 | Visibility of system status: always show what is happening |
| Nielsen 2 | Match the real world: use the user's words |
| Nielsen 3 | User control: undo, cancel, back out |
| Nielsen 4 | Consistency: same thing, same look, same name |
| Nielsen 5 | Error prevention: constrain input, confirm irreversible actions |
| Nielsen 6 | Recognition over recall: show options, do not make users remember |
| Nielsen 7 | Flexibility: shortcuts for experts, defaults for novices |
| Nielsen 8 | Minimalism: remove what does not serve the task |
| Nielsen 9 | Error recovery in plain language, with a fix |
| Nielsen 10 | Help in context, not a separate manual |

## 12. Performance-Facing UI

- Core Web Vitals at p75: LCP at most 2.5s, INP at most 200ms, CLS at most 0.1.
- Images: set `width` and `height` or `aspect-ratio`; `loading="lazy"` below the fold; `fetchpriority="high"` on the hero image; serve WebP or AVIF with `srcset` and `sizes`.
- Fonts: preload the critical files, `font-display: swap`, size-adjusted fallback (`size-adjust`, `ascent-override`) so the swap does not shift layout; `preconnect` to the font or asset CDN.
- Lists over about 50 items are virtualized, or use `content-visibility: auto` with `contain-intrinsic-size`.
- No layout reads (`offsetHeight`, `getBoundingClientRect`) inside render or loops that also write; batch reads then writes.
- Guard date, locale and random rendering against hydration mismatch (render on the client after mount, or format with a fixed locale and timezone on the server).
- Reserve space for async content (skeletons, fixed aspect boxes) so loading never moves the page.

## 13. Verification

Code that was not rendered is unreviewed. Run the project's own tooling: Playwright, the Playwright MCP browser tools, a dev server plus a headless browser, Storybook, or a built page opened in a browser. Look for it in `package.json` scripts and the repo before concluding there is none.

Screenshot loop:

1. Start the app or dev server, and note the command and URL.
2. Capture each changed view at widths 375, 768, 1024 and 1440.
3. Capture light and dark themes when the project supports both.
4. Emulate `prefers-reduced-motion: reduce` and confirm motion is removed or reduced.
5. Exercise the states: empty, loading (throttle or stub the request), error (force a failure) and very long text (200+ characters with no spaces in one field).
6. Tab through the whole flow: focus is always visible, order is logical, nothing is trapped or hidden by sticky bars.
7. Run axe or Lighthouse when available and fix violations.
8. Look at each screenshot and critique it against the brief and the tells table. Fix, then recapture.

When screenshots are impossible (no browser, no dev server, sandbox limits), say so in the report and list what was checked instead (code read, contrast computed from tokens, markup reviewed). Never claim a visual pass that did not happen.

Severity checklist for reviewers; report findings as `file:line`, name the tell, and give its fix.

| Severity | Findings |
| --- | --- |
| Blocker | Purple-to-blue gradient or neon-on-black default; emoji used as UI icons; placeholder text (lorem ipsum, "John Doe"); missing focus styles; hover-only affordance on touch; width or height animation; mixed icon styles; font swap causing layout shift; contrast below 4.5:1 or 3:1; keyboard trap; layout breaks at 375px |
| Major | Three equal cards or centered hero as the default composition; filler verbs in copy; 600ms animations on routine actions; linear or bounce easing; missing empty, loading or error state; raw hex in components; more than one primary action; targets under 24px; no reduced-motion handling |
| Minor | One radius everywhere; identical card heights; uniform spacing; inconsistent casing; off-scale spacing or type sizes; missing `tabular-nums` in number columns; straight quotes and three dots instead of `…` |

Review output format:

```text
src/ui/Queue.tsx:42  Major  centered hero + three equal cards  -> left-align, vary spans 7+5, keep one card for the failing build
src/ui/Queue.css:118 Blocker  outline: none on .row:focus       -> :focus-visible 2px accent ring, offset 2px
```

Final self-check (Refactoring UI): clear hierarchy; spacing from the scale; at most 3 type sizes per component; colors from tokens; elevation from the scale; one primary action; text contrast met; hover and focus visible.

## 14. Working in Loom

- When several subagents build UI in one stage, write one design brief (section 3) first and quote it verbatim into every worker brief, so parallel workers share tokens and tone. Workers use the brief's tokens and never invent new ones; a missing token is reported back to the main agent.
- Codex units open no skill files. A brief for a codex unit quotes the design brief and the specific rules that apply (state matrix, spacing scale, contrast numbers, tells that matter for that file).
- Reviewer briefs for UI changes include the severity checklist from section 13 and ask for `file:line` findings with the named tell and fix, plus the screenshot evidence or the statement that none was possible.
- Model tier follows `loom-orchestration` Rule 7: new visual or UI design is fable-tier work there, while routine CSS fixes go to the cheapest capable tier.
- Record the chosen direction with `loom memory decision` (or the project's knowledge files outside a stage) so later stages reuse it.

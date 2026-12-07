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
  - hero section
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
  - animation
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

Pair it with `loom-accessibility` for ARIA, keyboard and screen reader depth (section 14 here is only the floor), `loom-react` and `loom-typescript` for framework mechanics, and `loom-data-visualization` for charts.

The work has four parts: decide (sections 2-5), compose and build (6-16), refine (17), prove it by looking at the result (18). Skipping the last part is the most common failure: code that was never rendered has never been reviewed.

Two paths through this file:

- **New surface, or a redesign that asks for a new visual language:** 2 (inventory), 3 (mode), 4 (three directions, pick one), 5 (brief), then build. Work as the design lead of a studio whose client has already rejected templated proposals: every choice of palette, type and layout is specific to this subject, and one real aesthetic risk is taken where it serves the work.
- **Edit to an established product, including a restyle of one screen:** 2 (inventory and match), 3 (mode), then the build sections, 17 and 18. Skip section 4. Improve hierarchy, spacing, states, copy and craft with the product's own tokens. The existing language wins over every taste rule below.

**References** hold catalogs, snippets and long forms. Read one when its note applies:

| File                           | Read when                                                                                                                                                                               |
| ------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `references/directions.md`     | Choosing a direction, palette or typeface for a new surface; writing `DESIGN.md`; you need a worked Persuade brief                                                                      |
| `references/surfaces.md`       | Building a landing page, dashboard, editor, settings screen, status page, docs page, form flow, email or CLI/TUI output and you want its section order, must-haves and anti-patterns    |
| `references/motion.md`         | Planning motion beyond a hover or press: easing choice, scroll-driven and view transitions, springs, gestures, choreography of several elements, motion review                          |
| `references/motion-recipes.md` | Writing the CSS for a popover, tooltip, modal, toast, drawer, accordion, tabs, icon swap, staged entrance, stagger or skeleton                                                          |
| `references/css-toolbox.md`    | Using a CSS feature newer than flex and grid (container queries, `:has()`, relative color, subgrid, anchor positioning, OpenType features) and you need its support caveat and fallback |
| `references/css-surfaces.md`   | Building the elevation scale, shadow-as-border, grain, mesh, pattern, scrim or frosted-bar recipes                                                                                      |
| `references/review.md`         | Reviewing or critiquing a UI, running the break-it pass, or you need the full fixture catalog, the `rg` self-checks or the UX laws table                                                |

## 2. Existing Design Language First

Before choosing any color, font or spacing, inventory what the project already has:

```text
rg -n -e '--[a-z-]+:' -g '*.css' -g '*.scss'     # CSS custom properties
fd -e css -e scss -e ts -e js 'theme|tokens|tailwind|design'   # token and theme files
rg -n 'font-family|@font-face|fontFamily'          # type in use
fd -i 'DESIGN.md'                                  # a recorded design brief
```

Also check: the component library in `package.json`, shared components directory, icon set, any style guide or screenshots in the repo or docs, and `doc/loom/knowledge/conventions*`.

Rules:

- Edits to an existing product match its established language: its tokens, spacing scale, radius, icon set, motion timing, copy voice. Do not introduce a second font, a second accent or a new radius.
- A bold new direction applies to new surfaces with no precedent, or when the brief asks to redesign or restyle the product's visual language. A request to restyle one screen of an established product is an edit: it stays inside that language.
- When the project has tokens, use them; a raw hex or pixel value in a component is a defect. When a needed value is missing, add one token to the token file instead of a one-off.
- Polish rules in this file (sections 9, 10, 13) apply inside the existing language: tune its shadows, radii and timing, keep its family and palette.
- Record the direction you found or chose (section 5) in `DESIGN.md`, the plan, the stage notes or the project's conventions, so later work reuses it instead of rediscovering it.

## 3. Surface Mode

Classify the surface before designing it. The mode goes in the brief and scopes every later section.

| Mode       | Surfaces                                                                  | The visitor                     | First viewport                                                       | Boldness                   | Backgrounds                          | Type sizing                | Motion                                                |
| ---------- | ------------------------------------------------------------------------- | ------------------------------- | -------------------------------------------------------------------- | -------------------------- | ------------------------------------ | -------------------------- | ----------------------------------------------------- |
| Operate    | Dashboards, editors, settings, admin, tables, internal tools, CLI and TUI | Came to do a job, returns daily | The working surface; no hero                                         | Quiet and dense            | Solid surfaces                       | Fixed rem                  | State feedback only                                   |
| Read       | Docs, articles, changelogs, reports, long email                           | Reads through or scans to find  | Title and first paragraph; no hero                                   | Typographic only           | Solid; a paper tint or grain at most | Fixed body, fluid headings | Near none                                             |
| Persuade   | Landing, marketing, pricing, campaign, launch pages                       | Decides in seconds              | A poster: full-bleed hero sized to its content, next section peeking | Full commitment            | Atmosphere allowed                   | Fluid `clamp()`            | One orchestrated moment                               |
| Experience | Games, showpieces, portfolios, interactive stories, event sites           | Came for the thing itself       | The experience, full canvas                                          | As far as the concept goes | Whatever the concept needs           | Display voice              | Brief-driven and budgeted, with a reduced-motion path |

Rules:

- Mode is per surface. A marketing site (Persuade) and the app behind it (Operate) share tokens and differ in everything this table lists.
- **Operate borrows four things from the visual world and only these:** type, palette, density and one signature move. Layout, navigation model and controls stay conventional. Never dress a working screen as its metaphor: no instrument bezels, function-key bars or ruled ledger paper standing in for a table.
- Color still works in Operate: a committed shell region (colored rail, header or tinted ground), state colors, data series, selection. A grey screen with one accent is the category default.
- Name the Operate signature move concretely: service health drawn as a transit map, a schedule set in a timetable's column rhythm, a build history as a tick strip. A direction that shows up only as a color scheme has no move yet.
- Asked for an app, tool or game: build the usable thing as the first screen. No landing page, no in-app text explaining features, shortcuts or how to use it.
- Persuade and Experience match code to ambition: a maximal direction needs elaborate layout, motion and texture work; a minimal one needs precise spacing and type. Half of either reads as unfinished.
- Unsure of the mode: choose the quieter one. A well-composed plain page is always acceptable; an over-designed work screen is a defect.

Mode litmus tests:

| Mode       | Passes when                                                                                                                                                                                                                                             |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Operate    | Scanning only headings, labels and numbers explains the page. No sentence could run in an advertisement. With the product name covered it reads as a product of its category, the task is doable, and it is more distinctive than the category standard |
| Read       | Body measure is under 80 characters, three screens read without a UI element pulling the eye, headings alone give the outline                                                                                                                           |
| Persuade   | Brand test, image test and memory test (sections 4 and 6) all pass; headlines alone tell the story; one primary action above the fold                                                                                                                   |
| Experience | The first screen is the thing itself, interactive within 2 seconds, with a static fallback that still shows the concept                                                                                                                                 |

## 4. Diverge, Then Commit

For new surfaces and redesigns of the visual language. Your defaults converge: left unsteered, every author of generated interfaces lands on the same few looks (section 11, style defaults), the same few fonts and the same centered layout. The first palette and the first font that come to mind are those defaults. Treat both as spent.

1. **Ground in the subject.** List its materials, documents, tools, units, signage and terms of art. Distinctive choices come from this list. Use the subject's real content throughout, and include one detail only this subject has (its real units and scales, its document conventions) as content. When the brief omits subject, audience or primary job, propose one concrete subject, audience and primary job, with any known preferences of the user as a hint. In an interactive session confirm the proposal before designing; an autonomous stage records the assumption in the brief.
2. **Write three candidate directions**, four lines each, plus an ASCII wireframe of the first viewport:
   - **World:** a named movement or reference and one anti-reference ("municipal transit signage; never cyberpunk"). Borrow from named external systems: print traditions, signage, instruments, editor themes, packaging.
   - **First viewport:** what sits where, at what scale, with which alignment.
   - **Signature move:** the one thing a person would describe later.
   - **Risk:** what could fail or read as familiar. One candidate may be the safe canon; label it.
3. **Test each candidate.** Revise any that fails, in the plan, before building. Record what changed and why in the brief or plan; never narrate the revision in the reply to the user:

| Test            | Question                                                                                             | Fails when                          |
| --------------- | ---------------------------------------------------------------------------------------------------- | ----------------------------------- |
| Similar prompt  | Would a brief for a neighboring product give this same page?                                         | Yes                                 |
| Category guess  | Could someone guess the look from the category alone, or from the category plus avoiding its cliche? | Yes                                 |
| Skeleton        | With the copy stripped, does the bare structure still say what each section is?                      | It only works once the words return |
| Memory          | Leaving after one viewport, what would a person describe an hour later?                              | The answer is a mood                |
| Content removed | Is the palette and component language recognizable with all content gone?                            | It could be any product             |

1. **Pick one and commit fully.** Rebuild nav, buttons, inputs and links in the direction's vocabulary; a stock component inside a committed design is a lapse. Build the chosen direction at full strength; a safer reading of it is the known failure. Refinement (section 17) clarifies a committed design and never dilutes it.
2. **Spend the boldness in one place.** The signature move is loud; everything around it stays quiet and disciplined, and decoration that does not serve the brief is cut.
3. **Log it.** Append the chosen world, palette and faces to a "Directions used" list in `DESIGN.md` or the project's conventions, and note the rejected candidates as tried. The next unrelated surface reuses none of the chosen ones, and varies light and dark.

Interactive session: show the three candidates and let the user pick. Autonomous stage: pick, and record the reason in one line. `references/directions.md` has tone and movement menus, palettes and font shortlists to start from.

## 5. The Design Brief

Write the brief before any markup. A field that reads like a mood is undecided. The verification step audits the render against this brief.

| Field              | Content                                                                                                                 |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------- |
| Mode, dials        | Section 3 mode; variance, motion, density on 1-10                                                                       |
| Purpose            | Problem, audience, the one job; the feeling the surface should produce                                                  |
| Scene              | One sentence: who uses it, where, under what light. It decides light or dark                                            |
| Visual thesis      | One sentence of mood, material and energy, plus the category default it refuses                                         |
| Content plan       | The sections in order, one job each: explain, prove, deepen or convert (Persuade); orient, act, diagnose (Operate)      |
| Interaction thesis | The one orchestrated moment plus the interactions that answer a person's action, each with its job                      |
| Signature move     | The one memorable element                                                                                               |
| Color              | Named strategy (section 8), then 4-6 named colors with roles                                                            |
| Type               | Faces with roles and the reason for each; scale; weights                                                                |
| Shape, elevation   | One named shape idea with its radius set; how depth is shown (shadows, tonal layers, rules) even when flat              |
| Space, layout      | Spacing scale, density band, grid, alignment (left, centered, justified)                                                |
| Motion             | Purpose-named tokens: durations and easing (section 13)                                                                 |
| Voice              | 2-3 adjectives and what they rule out; canonical terms; casing                                                          |
| Do, Don't          | 3-5 checkable guardrails each                                                                                           |
| Anti-reference     | The look this must never resemble                                                                                       |
| Constraints        | One `h1`, at most six sections, at most two typefaces, one accent (status colors separate), one primary action per view |
| Sketch             | ASCII layout of the main view                                                                                           |

Dials and their linked rules:

| Dial     | Low (1-3)                                     | Mid (4-6)                                                          | High (7-10)                                                                                                               |
| -------- | --------------------------------------------- | ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------- |
| Variance | Symmetric, conventional grid. Operate default | Asymmetric spans, offset columns; no centered hero stack from 5 up | Overlap, diagonal flow, grid-breaking elements; Persuade and Experience only                                              |
| Motion   | State feedback only. Operate cap is 3         | One orchestrated moment: one page-load sequence or one reveal      | More ambient motion only when the brief asks: scroll-driven, view transitions, canvas; Experience, or Persuade on request |
| Density  | Spacious band, one idea per viewport          | Standard band                                                      | Dense band; no card containers, group with rules, dividers and whitespace                                                 |

```text
Brief: build-queue dashboard
Mode: Operate   Dials: variance 3, motion 2, density 8
Purpose: operators triage failing builds; the one job = find the failing build in under 5 seconds; feels calm under pressure
Scene: on-call engineer, second monitor, dim room at night -> dark theme first
Thesis: a signal-box panel, matte and calm, where only failure carries heat; refuses the card-mosaic dashboard
Content plan: toolbar (filter, retry) -> timeline strip (orient) -> build table (act) -> row inspector (diagnose)
Interaction: rows update in place with no entrance; hovering a tick highlights its row; inspector opens from the row's edge
Signature: a horizontal timeline strip where each build is a tick, failures taller and hot
Color: Restrained. Deep signal-box green shell, one hot accent reserved for failure
  surface oklch(22% 0.035 170)  raised oklch(27% 0.04 170)   text oklch(94% 0.015 170)
  muted   oklch(72% 0.03 170)   fail   oklch(68% 0.2 30)     ok   oklch(76% 0.14 160)
Type: "Schibsted Grotesk" 14/1.45 at 400/500/600 (workhorse, chosen for its tabular figures); "Commit Mono" for ids and durations; no display face
Shape: square-shouldered, radius 2 / 6   Elevation: tonal layers and 1px rules, no shadows
Space: 4 8 12 16 24 32, dense band, left-aligned 12-column grid
Motion: state 120ms ease-out; inspector enter 200ms, exit 150ms; nothing loops
Voice: terse, operational; "Retry failed", "3 failing"; no apology, no exclamation marks; sentence case
Do: failure is the only hot color; numbers tabular; every row reachable by keyboard
Don't: cards around metrics; charts without axes; motion on row updates
Anti-reference: a neon terminal costume
Constraints: one h1, one accent, one primary action (Retry failed)
+------------------------------------------------+
| Queue        [filter ......]      [Retry failed]|
| |||||||||||||||||| timeline strip ||||||||||||| |
| id      branch     status    took    when       |
| ...                                             |
+------------------------------------------------+
```

- Persist the brief as `DESIGN.md` at the project root (section order and template in `references/directions.md`) or in the project's conventions. Tokens are authoritative; prose explains how to apply them.
- Write the plan into the code: the `:root` token block comes first, with the layout idea as a one-line comment, and everything else builds from those tokens.
- State the font and palette choice, with the reason, before writing CSS.
- Work in grayscale first (hierarchy, spacing, weight) and add color last.
- Report the direction to the user in one plain sentence unless they ask for the detail.

## 6. Composition and Layout

**Composition before components.** Solve the view with whitespace, alignment, scale, cropping and contrast first. Add chrome (borders, shadows, cards, badges) only where those five fail.

First viewport, Persuade and Experience:

- It is a poster. Open with the most characteristic thing in the subject's world, in the fitting form: a headline, an image, a live demo, an interactive object. One composition only.
- **Hero budget:** brand, one headline, one short sentence, one CTA group, one dominant visual. No logo clouds, pill clusters, promo stickers, floating badges or cards on the hero, and no stats unless the figure is the most characteristic thing in the subject's world.
- The brand or product name is a hero-level signal. On a landing page the `h1` is the brand, product, place or person name, or a literal offer; value propositions go in the supporting sentence.
- Run the hero edge to edge with no inherited gutter or max-width; constrain only the inner text column. Anchor the text to a calm area of the visual. No split layout with a card on one side.
- Size the hero to its content: block padding with `clamp()`, never a height taken from the viewport (a `100vh` opener pushes the rest out of the frame). A sticky header counts against it. Verify that the next section peeks at every viewport.
- Headline: 2-3 lines on desktop, readable in one glance on mobile.
- **Brand test:** hide the nav; if the viewport could belong to another brand, the hierarchy is too weak. **Image test:** remove the image; if the viewport still works, the image is too weak.

First viewport, Operate and Read: the working surface or the text itself. Summary before detail. Big-number tiles open the page only when those figures are the point of it.

Spatial vocabulary. Choose deliberately; a symmetric grid of equal parts is one option among these:

- **Asymmetry:** spans of 7+5 or 8+4, an offset column, a wide margin on one side.
- **Overlap:** an element straddling two sections (negative margin), type crossing an image edge. Remove overlaps and rotations below 768px.
- **Diagonal flow:** stagger blocks so the eye travels corner to corner.
- **One grid-breaking element:** a figure, word or image that leaves the column. One per view.
- **Negative space or controlled density:** pick one and commit; a middling amount of both reads as default.
- **Scale contrast:** one very large thing beside small things.

Structure:

- **Card test:** remove the border, shadow, background and radius. If interaction and understanding survive, it was never a card. Cards hold repeated items, modals and framed tools. Never a card inside a card. Card radius stays at 8px or less unless the shape language says otherwise.
- Page sections are full-width bands or unframed layouts with a constrained inner column. Never style a section as a floating card.
- **Section rhythm:** each section has one job, one dominant visual idea and one takeaway. Alternate density and pace so one section reads as the peak of the scroll. Change the background between sections before adding dividers.
- **Structure is information.** Outlines, borders, numbering, eyebrows, dividers and labels encode something true about the content. Numbered markers (01, 02, 03) only for a real sequence (a stepped process, a timeline): check that the content is one before adding them. No unnecessary label above content.
- Spacing scale in px: 4, 8, 12, 16, 24, 32, 48, 64, 96, 128. Every margin, padding and gap comes from it. No two adjacent steps closer than 25%.
- Density bands: spacious 24-128 (Persuade, Read), standard 16-64 (most product UI), dense 8-32 (app shells, tables). One band per surface.
- Component defaults: card padding 16-24, gap between cards 16-32, form groups 24 apart, label to input 8, input to help text 4. Icons 16 inline, 20 inside buttons, 24 standalone.
- Proximity: related items close, unrelated far, more space above a heading than below it. **Squint test:** blur the page; the primary element, the second and the groups must still read. Equal weight everywhere is a hierarchy failure.
- One primary action per view. Three levels of emphasis (primary, secondary, tertiary) for buttons and for text. Emphasize by muting the rest before enlarging the primary.
- Left-align body copy. Match display type to its container: hero-scale type only in true heroes, smaller and tighter headings inside panels, sidebars and cards.
- Lay out siblings with grid or flex and `gap`; no per-element margins and no percentage flex math. One height per row kind and per tile kind. Structure selector specificity on purpose: a type-based `.section` rule and an element-based `.cta` rule cancel each other's padding and margin when one layer does not own section spacing. Check the rendered spacing between sections.
- Text resilience: every text slot survives short, average and very long input. `min-width: 0` on flex and grid children that hold text, `overflow-wrap: anywhere` for ids and URLs, `text-overflow: ellipsis` or `line-clamp` for lists, and a full-value path for anything truncated. UI and text never overlap by accident; fixed and floating elements stay clear of content.
- Responsive: design mobile-first and verify at 375, 768, 1024, 1440 and 1920+ px. No horizontal scroll. Never disable zoom. Recompose for small screens (reorder, stack, collapse) instead of shrinking. Side gutter of at least 16px at every width. `100dvh` for full-height shells, never `100vh`. Container queries for components, viewport queries for page layout. `env(safe-area-inset-*)` on full-bleed and fixed elements. Constrain content width on wide screens. Bottom navigation holds at most 5 items.

## 7. Typography

Type carries the personality of the page. A headline's type treatment is an active part of the design.

Selection procedure for a new surface:

1. Write three voice words that describe a physical object ("warm, mechanical, opinionated"). "Modern" and "elegant" are banned.
2. List the three faces you would reach for by reflex. Reject them, and reject anything on this list as a display or identity face: Inter, Roboto, Open Sans, Lato, Arial, system stack, Space Grotesk, Space Mono, Fraunces, Playfair Display, Cormorant, Lora, Crimson, Newsreader, Syne, DM Sans, DM Serif, Outfit, Plus Jakarta Sans, Instrument Sans, Instrument Serif, IBM Plex, Poppins, Montserrat.
3. Browse a real catalog with the three words in mind and look for the subject as a physical object: a museum caption, a 1970s equipment manual, a fabric label, a concert poster, a diner receipt.
4. Cross-check: "technical" does not mean mono, "elegant" does not mean serif, books do not mean a bookish serif. If the pick matches the reflex, start over.
5. State the faces, their roles and the reason in the brief. Shortlists by register are in `references/directions.md`; they go stale, so rotate and never reuse the previous surface's faces.

Rules:

- Operate and Read may use a workhorse face on purpose, stated as a choice. Persuade and Experience need a face with a point of view. A system display face (Impact, Arial Black, the platform sans) as the display voice is a failure.
- One family in several weights is often enough. Add a second only for real contrast, and pair on an axis: serif with sans (structure), geometric with humanist (personality), condensed display with wide body (proportion), display with mono. Two similar families read as a mistake. Width (condensed, extended) is a lever alongside weight.
- **Display extremes** (Persuade, Experience, Read titles): weights 100-200 against 800-900, and a display size at least 3x body. Display caps at 6rem, tracking no tighter than -0.04em.
- **UI text** stays at 400-700: 400 body, 500 labels, 600 subheads and buttons, 600-700 large headings, 500-600 mid headings. De-emphasize with color or size, never a lighter weight. Weight never changes on hover or selection (the width shifts).
- Sizes come from a clear scale. Persuade and Read follow the default guidance of _The Elements of Typographic Style_: its traditional scale (px: 12, 14, 16, 18, 21, 24, 30, 36, 48, 60, 72), or one ratio from the same tradition (1.25, 1.333 or 1.5) held for five to seven steps, with intentional weights, widths and spacing. Dense product UI is the stated exception: fixed px 12, 13, 14, 16, 18, 20, 24, 30, 36, 48, 60. At most 2-3 sizes inside one component.
- Body is 16px minimum on content pages; dense app UI may use 13-14px. Nothing below 12px.
- Fluid `clamp()` with a rem floor for Persuade and Read display type, maximum at most 2.5x the minimum. Product UI uses fixed rem; no viewport-scaled type and no negative tracking inside panels, cards, toolbars or tables.
- Default to lines under 80 characters (`max-width: 65ch`). Serif body may run slightly longer and takes slightly more leading than sans. Leading: body 1.5-1.75, headings 1.05-1.3, buttons and badges 1.0-1.2. Wider lines also take more leading.
- Light text on dark: slightly more leading, a touch more tracking, and check the weight on the render (step it up or down per face).
- Tracking: 0 for body, +0.05em for small caps (and for all caps when the brief asks for them), -0.01em to -0.04em for large display.
- No all-caps labels: that is a tell (section 11). Set all caps only when the brief asks for them, with the tracking above. Small caps (`font-variant-caps`) stay available. Sentence case by default, one casing convention across headings and buttons. Never accent a single word of a headline with italic, bold or color.
- Paragraph rhythm: spacing or first-line indent, never both. `text-align: justify` only with `hyphens: auto` and a set `lang`.
- Numerals: `tabular-nums` for columns, counters, timers and prices; never for phone numbers, versions or decorative figures. `slashed-zero` in code-adjacent UI. Old-style figures in prose when the face has them.
- Glyphs: real ellipsis (`…`), curly quotes, a non-breaking space between number and unit and inside shortcuts (`10&nbsp;MB`, `Cmd&nbsp;K`).
- Self-host the font files (no font CDN). Load them with `font-display: swap`, preload the one or two critical files, subset them, and set a size-adjusted fallback (section 16). Use the variable file when more than two weights ship.

```css
html {
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
  -webkit-text-size-adjust: 100%;
  font-optical-sizing: auto;
  font-kerning: normal;
}
:root {
  /* Persuade and Read only */
  --text-display: clamp(2.5rem, 1.2rem + 5.5vw, 6rem);
  --text-body: 1rem;
}
h1 {
  font-size: var(--text-display);
  line-height: 1.05;
  letter-spacing: -0.03em;
  font-synthesis: none;
  text-wrap: balance; /* applies to blocks of 6 lines or fewer */
}
p {
  text-wrap: pretty; /* ignored where unsupported */
}
```

## 8. Color and Theming

Choose the strategy before any value:

| Strategy     | Meaning                                                                         | Fits                                         |
| ------------ | ------------------------------------------------------------------------------- | -------------------------------------------- |
| Restrained   | Tinted neutrals plus one accent; color still owns a shell region and the states | Operate, Read                                |
| Committed    | One saturated color carries 30-60% of the surface                               | Persuade, product shells with a strong brand |
| Full palette | 3-4 named color roles, each with a job                                          | Persuade, Experience, data-rich Operate      |
| Drenched     | The surface is the color; neutrals are the exception                            | Persuade, Experience                         |

- **Color commits at page scale:** fields that own whole regions (a band, a rail, a ground). Accents sprinkled over a neutral ground read as default. Dominant colors with sharp accents outperform timid, evenly distributed palettes: one color dominates, one or two sharp accents carry action and emphasis.
- **Physical-scene test:** light or dark is never picked by category. The brief's scene sentence forces the answer: "on-call engineer, dim room, 3am" is dark; "planner reading a long review in a lit office" is light. Across unrelated surfaces, vary light and dark: repeat the previous theme only when the new scene forces it.
- Pull hues from the subject's saturated materials (book cloth, signage enamel, safety paint, fruit). Skip the hue its category always uses.
- Choose neutrals deliberately: bias grays slightly toward the accent or subject hue (chroma 0.005-0.02 in OKLCH) so they read as intended, and keep one temperature across grays, borders and shadows. A tinted near-black such as `#111` or `#0B0B0B` standing in for black is a tell: dark grounds take a hue and chroma that visibly come from the subject (chroma 0.03 or more at 15-25% lightness). Pure black or white at low alpha suits image outlines and neutral overlays.
- Palette checks before building: 1 neutral family plus at most 2 accents; status colors (success, warning, error, info) are separate from the accent and never count as it. Scan the CSS colors: a page dominated by one hue family, or by purple-blue gradients, beige and sand, dark slate-blue, or brown and espresso, gets revised. An accent that clashes with the ground shifts toward an analogous hue or loses chroma; it is not replaced.
- Saturated color is reserved for actions, links, active state, status and the committed regions. On a colored ground, text takes a shade of that hue, never gray.
- Status badges: soft tint ground with dark same-hue text, in place of white on a saturated fill for every chip. Status never relies on color alone: pair it with an icon, text or shape.
- Ramps: grays in 10 steps; primary in 5-9 steps with 500 as base, 600 hover, 700 active. Raise chroma slightly at the ends of a ramp and drift hue a few degrees (toward yellow when lightening, toward blue when darkening).
- Components use semantic tokens (`--surface`, `--text-muted`, `--accent`, `--danger`), never raw hex.

```css
:root {
  color-scheme: light dark;
  --surface: light-dark(oklch(98% 0.006 250), oklch(22% 0.03 250));
  --raised: light-dark(oklch(100% 0 0), oklch(27% 0.035 250));
  --text: light-dark(oklch(24% 0.03 250), oklch(93% 0.015 250));
  --muted: light-dark(oklch(48% 0.02 250), oklch(72% 0.025 250));
  --accent: oklch(58% 0.19 255);
  --accent-hover: color-mix(in oklch, var(--accent) 88%, black);
  --accent-tint: color-mix(in oklch, var(--accent) 12%, var(--surface));
  --border-soft: color-mix(in oklch, var(--text) 12%, transparent);
  --danger: oklch(58% 0.21 27);
}
```

- Contrast: 4.5:1 for body text, 3:1 for large text (18pt or 14pt bold), UI component boundaries and focus indicators. Aim for 7:1 on text people read at length and keep 4.5:1 for labels and meta. Check both themes. Hover, active and focus states gain contrast over rest.
- Text over images or gradients gets a scrim that guarantees the ratio, measured against the real composed background.
- **The second theme is designed, never inverted.** Set `color-scheme` on `html`, match the `theme-color` meta tag to the page background, give native `select` an explicit background and color, separate dark surfaces by lightness steps instead of glows, reduce chroma of large colored areas, and confirm the accent, borders and every state work on both grounds.

## 9. Atmosphere, Depth and Imagery

Atmosphere, scoped by mode:

- Persuade and Experience: build atmosphere and depth instead of a flat single-color ground. Toolkit: grain and noise, layered gradients and gradient meshes, geometric and repeating patterns at low contrast, layered transparency, dramatic shadow, decorative borders, a custom cursor, dense fields of small marks with reference ticks and plate numbers. Draw every effect from the subject's world.
- Read: a paper tint or 2-4% grain at most. Operate: solid surfaces; no decorative gradient behind routine UI.
- Guards for every mode: no orbs, bokeh blobs or glow halos. Atmosphere never stands in for a real visual anchor. Grain sits on a fixed, `pointer-events: none` pseudo-element. `backdrop-filter` only on small fixed or sticky elements over scrolling content, blur at most 20px, with a near-solid fallback. Gradients stay within about 30 degrees of hue. At most 2-4 decorative effects per page. Recipes and fallbacks: `references/css-surfaces.md`.

Surface recipe:

- One light direction: every shadow has a positive y offset, x near 0. A zero-offset colored halo is decoration. A hard offset shadow (`4px 4px 0`) belongs only to a direction that is brutalist by statement.
- Tint shadows toward the surface hue; a plain neutral-black shadow reads flat on a tinted ground. On product UI surfaces a clearly visible shadow is too strong; the dramatic shadow of the atmosphere toolkit belongs to Persuade and Experience.
- Elevation scale of 3-5 levels: small for raised controls, medium for dropdowns, large for modals. Higher means larger offset and blur. Layer two or three shadows per level.
- **Shadow as border** for cards and controls: a 1px ring plus lift, in place of a solid border. It adapts to any ground. In dark themes use a single low-alpha white ring; layered shadows vanish on dark.
- Real borders stay for inputs, table cells, dividers and selected or focused state: 1px and low contrast.
- A raised surface takes a lighter top edge; a recessed one takes an inner shadow at the top. A pressed button loses its shadow.
- Images get a 1px low-alpha outline so their edge holds on any ground. The full elevation scale and dark-theme ring: `references/css-surfaces.md`.

```css
:root {
  --shadow-ink: oklch(25% 0.03 250); /* the surface hue, darkened */
  --elev-1:
    0 0 0 1px color-mix(in oklch, var(--shadow-ink) 8%, transparent),
    0 1px 2px -1px color-mix(in oklch, var(--shadow-ink) 10%, transparent),
    0 2px 4px color-mix(in oklch, var(--shadow-ink) 6%, transparent);
}
img {
  outline: 1px solid rgb(0 0 0 / 0.1); /* pure black on purpose; white at 0.1 in dark themes */
  outline-offset: -1px;
}
```

Imagery:

- Persuade and Experience need one real visual anchor in the first viewport: the product, place, object, person or state itself. Texture and gradients do not count as the anchor. Imagery does narrative work.
- Prefer in-situ, real-looking images over abstract gradients, fake 3D objects and SVG illustration. Choose or crop for a stable tonal area where text sits. No embedded signage, logos or UI frames inside the image. Several moments need several images, never one collage.
- Use supplied assets first, then generated ones (prompt with style, palette, composition and mood). Never hot-link web images.
- **No image available:** make type the anchor (a headline at display scale, set as the composition), or build the anchor from the product itself: a live component, real data drawn large, a diagram of the subject. Label illustrative data as an example wherever it could pass for a claim. Never invent prices, customers, benchmarks or capabilities.
- Every image has `width` and `height` or `aspect-ratio`, `object-fit`, and a fallback sized like the real thing.

Icons:

- One library, one stroke weight, one style per hierarchy level. Use the project's set; drawn SVG only where the library has no glyph. Never emoji or Unicode glyphs as icons.
- Match stroke to text weight: 1.5px beside 400 text, 2px beside 500-600, 2.5px beside 700. Render at the set's native sizes (16, 20, 24). Use solid variants at 16px and below.
- One SVG with `currentColor`; states by CSS. Outline by default, filled for the active state.
- Tools get icon buttons with tooltips, modes get segmented controls, binary settings get toggles or checkboxes, numeric values get sliders or steppers. Icons appear only where they speed scanning. Mirror directional icons in RTL; never mirror logos, checkmarks or media controls.

## 10. Craft Details

The parts nobody drew still carry the design. These are the cheapest signals that a page was built with care.

- **Concentric radius:** outer radius = inner radius + padding. When padding exceeds 24px treat the layers as separate surfaces.
- **Optical alignment:** icon-side padding of a button is 2px less than the text side. A play triangle shifts 2px right. Nudge by 1px where perception beats geometry. Display text at the left edge takes about -0.05em of margin to align optically.
- **Browser surfaces:** theme selection, caret, native controls, scrollbars and link underlines (`text-underline-offset: 0.2em`, 1px thickness) from the palette.
- **Stable dimensions:** fixed-format elements (toolbars, icon buttons, counters, tiles, boards) get `aspect-ratio`, grid tracks or min and max sizes, so hover, loading text and live values never shift layout. A loading button keeps its label and width. `scrollbar-gutter: stable` where a scrollbar appears and disappears.
- **Z-index scale:** named tokens in order (`--z-dropdown: 10`, sticky 20, backdrop 30, modal 40, toast 50, tooltip 60). No arbitrary `9999`.
- Avatars and icons in flex rows get `flex-shrink: 0`. Decorative layers get `pointer-events: none`. Brand names and code identifiers get `translate="no"`.
- Gradient fades use eased color stops; a two-stop fade to dark shows a visible edge and bands.
- Switching theme must not animate every element: suspend transitions during the flip.
- Counts pluralize with `Intl.PluralRules`. Relative time switches to an absolute date after a week.

```css
:root {
  --r-inner: 8px;
  --pad: 8px;
  accent-color: var(--accent);
  caret-color: var(--accent);
  scrollbar-color: color-mix(in oklch, var(--text) 30%, transparent) transparent;
}
::selection {
  background: color-mix(in oklch, var(--accent) 30%, transparent);
  color: var(--text);
}
.outer {
  padding: var(--pad);
  border-radius: calc(var(--r-inner) + var(--pad));
}
.inner {
  border-radius: var(--r-inner);
}
```

Finishing touches, checked before review:

- Labels joined to values ("12 left in stock"); a needed label is secondary to its value. Self-evident data carries no label.
- Tables: text left, numbers right, numerals tabular.
- Bullet lists that matter become icon lists; important radio groups become selectable cards; `kbd` elements look like keys; list markers (`::marker`) and placeholders take palette colors.
- Empty states: one line of explanation, one action, and no controls that cannot apply yet.
- Skeletons mirror the final layout exactly.
- Feedback appears at its trigger: an inline check on copy, a highlight on the offending field.

## 11. Generic-Output Tells

Each row is a pattern that marks output as unreviewed and generated. Find and fix them before reporting done.

| Group          | Tell                                                                                                                                                                                                                                                                                                                                               | Fix                                                                                                                                                              |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Color          | Purple-to-blue gradient, cyan on dark, neon on near-black                                                                                                                                                                                                                                                                                          | Choose a hue from the subject's domain; commit it to a region                                                                                                    |
| Color          | Gradient text on headings or metrics                                                                                                                                                                                                                                                                                                               | Solid text; emphasize with weight or size                                                                                                                        |
| Color          | A tinted near-black such as `#111` or `#0B0B0B` standing in for black                                                                                                                                                                                                                                                                              | Choose neutrals deliberately, biased slightly toward the accent or subject hue; dark grounds take a visible hue and chroma from the subject                      |
| Color          | Gray text on a colored background                                                                                                                                                                                                                                                                                                                  | Use a shade of the background hue for text on it                                                                                                                 |
| Color          | Dark mode with glows as the default look                                                                                                                                                                                                                                                                                                           | Dark surfaces from the token set; separation by lightness steps                                                                                                  |
| Color          | One-note palette: every color a variation of one hue family                                                                                                                                                                                                                                                                                        | Add a second role with a job, or commit to Drenched on purpose                                                                                                   |
| Color          | Product UI as a grey screen with one accent                                                                                                                                                                                                                                                                                                        | Give color a region and the states (section 3)                                                                                                                   |
| Type           | Inter, Roboto, Arial, Open Sans, Space Grotesk or the system stack as the identity                                                                                                                                                                                                                                                                 | Run the selection procedure, or keep the project's family                                                                                                        |
| Type           | Monospace everywhere as "technical" shorthand; mono for small data labels                                                                                                                                                                                                                                                                          | Mono only for code, ids and aligned numbers                                                                                                                      |
| Type           | One font weight throughout                                                                                                                                                                                                                                                                                                                         | Use 2-3 weights with clear roles                                                                                                                                 |
| Type           | Title Case On Every Heading                                                                                                                                                                                                                                                                                                                        | One casing convention, sentence case by default                                                                                                                  |
| Type           | One word of the headline in italic, bold or another color                                                                                                                                                                                                                                                                                          | Set the whole headline in one treatment                                                                                                                          |
| Type           | All caps for labels; unnecessary typographic labels above content                                                                                                                                                                                                                                                                                  | Sentence case; cut the label or fold it into the heading; all caps only when the brief asks                                                                      |
| Type           | Large rounded icon above every heading; emoji as icons; mixed icon sets                                                                                                                                                                                                                                                                            | One icon set, one stroke weight; icons only where they carry meaning                                                                                             |
| Layout         | Everything in cards; cards inside cards; sections as floating cards                                                                                                                                                                                                                                                                                | The card test (section 6); spacing and rules for grouping                                                                                                        |
| Layout         | Three equal cards in a row; identical icon-heading-text card grids                                                                                                                                                                                                                                                                                 | Vary spans (7+5, 8+4); a zig-zag or list; let content set height                                                                                                 |
| Layout         | Centered hero stack; everything centered                                                                                                                                                                                                                                                                                                           | Left-align body text; asymmetric compositions                                                                                                                    |
| Layout         | Hero-metric template (big number, small label, accent)                                                                                                                                                                                                                                                                                             | Put the number in a sentence or table with context and a delta; keep it in the hero only when the figure is the most characteristic thing in the subject's world |
| Layout         | Uniform spacing everywhere; `hr` between every section                                                                                                                                                                                                                                                                                             | Group tightly, separate generously; spacing alone divides sections                                                                                               |
| Layout         | Two equal-weight hero CTAs; every button primary                                                                                                                                                                                                                                                                                                   | One primary action per view; the rest secondary or tertiary                                                                                                      |
| Layout         | Equal-width footer columns; a hero sized from the viewport (`100vh`, `100svh`)                                                                                                                                                                                                                                                                     | Size columns to content; size the hero to its content                                                                                                            |
| Layout         | Numbered markers (01, 02, 03) on content that is no sequence                                                                                                                                                                                                                                                                                       | Remove, or reserve for real steps                                                                                                                                |
| Detail         | Decorative glassmorphism, blur, glow borders, orbs and bokeh blobs                                                                                                                                                                                                                                                                                 | Solid surfaces; blur only where it shows depth the user needs                                                                                                    |
| Detail         | Thick colored border on one side of a rounded box                                                                                                                                                                                                                                                                                                  | Background tint, full border, or an icon plus label                                                                                                              |
| Detail         | Decorative sparklines, progress rings and meaningless charts                                                                                                                                                                                                                                                                                       | Remove, or bind to real data with axes                                                                                                                           |
| Detail         | The same soft gray shadow under everything; one radius everywhere; every gradient at 135deg                                                                                                                                                                                                                                                        | Tinted layered shadows from an elevation scale; a radius scale by component size                                                                                 |
| Detail         | Hard offset shadows outside a stated brutalist direction                                                                                                                                                                                                                                                                                           | The surface recipe (section 9)                                                                                                                                   |
| Detail         | Modal as the default answer to every interaction                                                                                                                                                                                                                                                                                                   | Inline editing, popovers, drawers or a page                                                                                                                      |
| Motion         | Bounce or elastic easing; fade-and-slide-up on every section; hover transitions on every card; parallax everywhere                                                                                                                                                                                                                                 | Exponential ease-out; one orchestrated moment; hover feedback only on what is interactive                                                                        |
| Content        | Lorem ipsum; "John Doe" testimonials; fake brands such as "Acme"                                                                                                                                                                                                                                                                                   | Real or realistic content from the domain                                                                                                                        |
| Content        | Round-number stats ("10,000+", "99.9%")                                                                                                                                                                                                                                                                                                            | Specific figures with a source or no stat                                                                                                                        |
| Content        | Filler verbs such as `empower`, `supercharge`, `reimagine`; "next-gen", "game-changer"                                                                                                                                                                                                                                                             | Say what the product does in plain verbs                                                                                                                         |
| Content        | Copy that repeats what is visible; heading plus redundant intro; text that describes the design or the features of the UI                                                                                                                                                                                                                          | Delete it                                                                                                                                                        |
| Content        | Hero headline wrapping to 5+ lines                                                                                                                                                                                                                                                                                                                 | Shorten to 2-3 lines                                                                                                                                             |
| Style defaults | Cream background (near `#F4F1EA`) with a high-contrast serif display and a terracotta or warm-clay accent (often near `#D97757`); on a user's brief this reads as a tell                                                                                                                                                                           | Derive from the brief's subject instead                                                                                                                          |
| Style defaults | Near-black background with a single bright acid-green or vermilion accent                                                                                                                                                                                                                                                                          | Derive from the brief's subject instead                                                                                                                          |
| Style defaults | Broadsheet layout: hairline rules, zero border-radius, dense newspaper-like columns                                                                                                                                                                                                                                                                | Derive from the brief's subject instead                                                                                                                          |
| Style defaults | SaaS-card kit: content chopped into identical rounded cards, one border-radius on everything regardless of hierarchy, the same soft grey shadow (`rgba(0,0,0,.1)`) under each, gradient washes as decoration                                                                                                                                       | Tinted layered shadows from an elevation scale, a radius scale by component size, grouping by spacing and rules                                                  |
| Style defaults | Template chrome whatever the subject: a tracked-out all-caps eyebrow above every heading; meta strings joined with middle dots ('A · B · C'); labels built as 'WORD — fragment' with a spaced em dash; a tinted near-black (`#0B0B0B`, `#111`) standing in for black; a monospace face for small data labels; '→' appended to link and button text | Use only where the content needs them                                                                                                                            |
| Style defaults | Flat saturated ink with black boxes and heavy condensed type                                                                                                                                                                                                                                                                                       | Derive from the brief's subject instead                                                                                                                          |

All of these looks are legitimate for some briefs. They are defaults that appear whatever the subject, so none counts as a choice made for this brief. As with a hired human designer, balance doing what you are good at against treating each project as a chance to experiment and learn.

Meta rule: one tell is a signal; two or three together mark the page as unreviewed generated output. Avoiding a cliche by its nearest substitute is also guessable (section 4, category guess).

The brief's explicit wording overrides a ban. When the task asks for a purple gradient, a serif display face or a glass panel, build it, and build it well. Where the brief pins an axis, follow it exactly; where it leaves an axis free, do not spend that freedom on a default from this table.

## 12. Interaction and States

Every interactive element has all of these states, visibly distinct:

| State         | Requirement                                                                                                                                      |
| ------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| Rest          | Looks interactive without hover (border, fill, underline or color)                                                                               |
| Hover         | Visible change of 5-10% lightness; never size or layout; never the only affordance; gated by `@media (hover: hover) and (pointer: fine)`         |
| Focus-visible | 2px+ outline at 3:1 contrast, offset from the element                                                                                            |
| Active        | Pressed feedback: `scale(0.97)`, darker fill, reduced shadow                                                                                     |
| Disabled      | 40-50% opacity, `cursor: not-allowed`, the semantic attribute, and the reason shown beside it when not obvious. No tooltip on a disabled control |
| Read-only     | Visually and semantically different from disabled                                                                                                |

Every view that loads or lists data also has:

| State            | Requirement                                                                                                                                 |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| Loading          | Skeleton shaped like the final content. Show a spinner only after 150-300ms and keep it at least 300-500ms, so fast responses never flicker |
| Empty            | Says what belongs here and offers the next action                                                                                           |
| Error            | Says what failed, why, and how to recover; offers retry                                                                                     |
| Long content     | Wraps or truncates without breaking the layout                                                                                              |
| Partial or stale | Shows what is known and marks what is not                                                                                                   |

```css
:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
```

Never write `outline: none` without a replacement of equal visibility. Use `outline` for focus rings; it follows `border-radius` in current browsers. Sticky headers and footers must not cover the focused element (`scroll-padding-top` or `scroll-margin`).

Rules:

- Targets: 44x44 CSS px recommended, 24x24 the WCAG 2.2 AA floor, with 8px between neighbors. Extend a small control's hit area with a pseudo-element (`inset: -12px`); hit areas never overlap. Lists have no dead zones between rows. Label and control share one hit area. Set `touch-action: manipulation` on controls.
- Hover feedback belongs to controls and to a card that is itself the interaction; a hover transition on every card is a tell.
- `button` for actions, `a` with `href` for navigation. Links keep Cmd/Ctrl-click and middle-click behavior. Anything that looks clickable is clickable.
- Respond within 400ms (Doherty threshold); slower work shows progress. Mutations target under 500ms.
- Toggles take effect immediately. Enter submits a focused input; in a `textarea` Cmd/Ctrl+Enter submits.
- Destructive actions get a confirmation naming the object, or better an undo window (toast with Undo for 5-10 seconds). Destructive buttons are visually distinct and never the default focus.
- Keep shareable state in the URL: filters, sort, tabs, pagination and selected item as query parameters, so reload and back work.
- Optimistic UI: apply the change immediately, roll back and show an error message when the request fails.
- Tooltips: delay the first, show neighbors instantly, never hold interactive content. Inline help comes before tooltips.
- `overscroll-behavior: contain` inside modals and drawers. Any gesture (swipe, drag) has a tap or keyboard alternative. Autofocus only on desktop with a single primary input.
- Do not trap users in modals: Escape closes, focus returns to the trigger.

## 13. Motion

Decide in this order: should it move at all, why, which easing, how fast.

| Frequency of the interaction                                                                | Decision                                            |
| ------------------------------------------------------------------------------------------- | --------------------------------------------------- |
| 100+ times a day; anything keyboard-initiated (shortcuts, command palette, list navigation) | No animation                                        |
| Tens of times a day (hover, row selection, tabs)                                            | None, or a color or opacity change at 150ms or less |
| Occasional (modals, drawers, toasts, popovers)                                              | Standard animation                                  |
| Rare or first-time (onboarding, success, a landing page load)                               | May carry delight                                   |

- **Purpose test:** name one of spatial continuity, state indication, explanation, feedback, or softening a jarring change. "It looks good" fails on anything seen often. Data a person reads or acts on never moves for style.
- **Budget:** Operate and Read get state feedback only. Persuade gets one orchestrated, non-user-triggered moment with a stated job: one page-load sequence (a hero entrance) or one reveal. Use other non-user-triggered motion sparingly, only to draw attention, and only when the brief asks for it. Motion that answers a person's action (open, expand, confirm, press, or hover on a control) sits outside this budget and is welcome when it shows what changed.
- **Easing:** entering and exiting use ease-out; exits are shorter than entrances (60-75%). Movement that stays on screen uses ease-in-out. Hover and color changes use `ease`. `linear` only for progress and time-based fills. Never ease-in. No bounce or elastic; the one exception is a low-bounce spring (0.1-0.3) on gesture release.
- A slow feel is fixed by a shorter duration before a different curve. Similar elements share identical timing. Motion matches the tone: a professional tool is crisp and fast.

```css
:root {
  --ease-out: cubic-bezier(0.22, 1, 0.36, 1); /* enter, exit, state */
  --ease-in-out: cubic-bezier(0.77, 0, 0.175, 1); /* on-screen moves */
  --ease-drawer: cubic-bezier(0.32, 0.72, 0, 1); /* edge sheets */
  --dur-state: 120ms; /* color, opacity, small state changes */
  --dur-press: 140ms;
  --dur-popover: 180ms;
  --dur-surface-enter: 260ms;
  --dur-surface-exit: 180ms;
  --press-scale: 0.97;
}
```

| Element                             | Duration                                                    |
| ----------------------------------- | ----------------------------------------------------------- |
| Press feedback, hover, color change | 100-160ms                                                   |
| Tooltip, small popover              | 125-200ms                                                   |
| Dropdown, select, menu              | 150-250ms                                                   |
| Modal, drawer, sheet, toast         | 200-500ms (an edge sheet may take 500ms on `--ease-drawer`) |
| Page-load sequence on Persuade      | 400-800ms total                                             |

UI motion stays under 300ms outside the modal row. 600ms on a routine action is a defect.

Press and entry:

- Press: `:active { transform: scale(var(--press-scale)); }` with `transition: transform var(--dur-press) var(--ease-out)`. Scale stays within 0.95-0.98.
- Nothing enters from `scale(0)`. Start at `scale(0.95)` or higher with `opacity: 0`.
- Popovers, menus and tooltips grow from their trigger (`transform-origin` at the anchor). Modals stay centered. Backdrop and modal animate together in one duration.
- Entrances start from a visible resting state: never leave content at `opacity: 0` waiting for a script or observer.
- An exit matches its entry direction, is simpler, and the leaving element releases its layout space at once so siblings close the gap.
- Forward navigation moves content left or up, back moves it right or down.

Interruptibility:

- Anything that can re-trigger (toggles, toasts, hover, menus) uses transitions, which retarget from the current value; keyframes restart from zero. Keyframes are for one-shot sequences.
- Never depend on an animation-end event for correctness. Motion never blocks input. No transition while a finger drags an element.
- Animate `transform`, `opacity`, `clip-path` and small `filter` changes. Animate height with `grid-template-rows: 0fr` to `1fr`. Animate a shadow by fading a pseudo-element that holds it. Never `transition: all`.

Choreography:

- Cast roles first: lead (moves first and farthest), support (follows, smaller), decoration (fade only), static. Most groups shrink at this step. One element animates prominently at a time.
- One entrance per container: when the panel slides in, its children are already in place.
- Stagger: 30-50ms per item in product UI, total under 300ms, first handful of a long list only. A Persuade hero uses 80-150ms between semantic chunks (title, sentence, actions). Order by importance. No stagger on frequent or keyboard-triggered UI. Exits never stagger.

Reduced motion means fewer and gentler: keep opacity and color changes that aid comprehension, drop movement, parallax, stagger delays and loops.

```css
.panel {
  transition: opacity var(--dur-surface-enter) var(--ease-out);
}
@media (prefers-reduced-motion: no-preference) {
  .panel {
    transition:
      opacity var(--dur-surface-enter) var(--ease-out),
      transform var(--dur-surface-enter) var(--ease-out);
  }
}
```

Under `reduce`, also set `scroll-behavior: auto` and stop every ambient loop (`animation: none`).

- Motion that runs over 5 seconds beside other content needs a pause control (WCAG 2.2.2). Loops pause off-screen. Use muted, looping, `playsinline` video instead of GIFs.
- Nothing flashes more than three times per second.
- Component snippets: `references/motion-recipes.md`. Scroll-driven and view transitions, springs, gestures, storyboards: `references/motion.md`.

## 14. Accessibility Floor

Minimums for every UI change (WCAG 2.2 AA), met without announcing them. Load `loom-accessibility` for ARIA patterns, focus management and testing depth.

- Contrast 4.5:1 for normal text, 3:1 for large text, UI components and focus indicators.
- Focus indicator at least 2px and 3:1; focus not obscured by sticky content (2.4.11).
- Target size at least 24x24 CSS px (2.5.8). Dragging has a non-drag alternative (2.5.7).
- Do not ask users to re-enter information already given in the same flow (3.3.7). Authentication allows paste and password managers, with no cognitive test (3.3.8). Help links sit in the same place across pages (3.2.6).
- Semantic HTML before ARIA: `button`, `a`, `nav`, `main`, `label`, `table`. Headings in order, one `h1`; visual size is independent of heading level. A skip link as the first focusable element. `lang` on `html`.
- Icon-only buttons carry `aria-label`. Decorative icons are `aria-hidden="true"`. Images have meaningful `alt` or `alt=""`. Every control has a label.
- Toasts and async validation messages use `aria-live="polite"` and never steal focus.
- Content reflows at 200% zoom and at 320px width without two-dimensional scrolling.
- Color is never the only carrier of meaning; motion is never the only feedback. Truncated text has a full-value path.
- Everything operable by keyboard, in a logical tab order, with no traps.
- Honor `prefers-reduced-motion`, `prefers-contrast: more` (near-solid surfaces, defined borders) and `prefers-reduced-transparency` where supported.

## 15. Forms and Microcopy

Forms:

- Visible labels always; a placeholder never replaces a label. Placeholders show an example pattern.
- Use the right `type`, `inputmode`, `autocomplete` and `name`. Never block paste. Set `spellcheck="false"` on emails, codes and usernames. Inputs are 16px or larger on mobile (smaller text triggers zoom on iOS).
- Accept free text and validate after: on blur, never per keystroke, and never before the user has left the field. Trim whitespace; accept spaces, hyphens and brackets in numbers and codes.
- Keep the submit button enabled until the request starts, then show progress, keep the label, disable, and send an idempotency key. Disabled-until-valid buttons hide why the form fails.
- A failed submit keeps every entered value. Inline errors sit next to the field, focus moves to the first invalid field, and the error clears as soon as the value is valid.
- Warn before navigating away from unsaved changes, and only when something changed. Use progressive disclosure for long forms (sections, steps with a visible count).
- Format dates, numbers and currency with `Intl.DateTimeFormat` and `Intl.NumberFormat`, never by hand.

Copy:

- Words are design content, not decoration, and exist to make the surface easier to understand and use. Before writing, ask what the design must say and how to say it so a person can find their way. Each written element does one job. Cut repetition between sections; if deleting 30% of the copy improves the page, keep deleting.
- Name things in the user's words: a user manages "notifications"; "webhook configuration" is the system's name for it. Describe what a thing is or does in plain terms and do not sell it; specific and legible to a new user beats clever.
- Active voice, plain words. Buttons are verb plus object ("Save API key", "Delete project"); never "OK", "Submit" or "Yes". An action keeps its name through the flow: "Publish" produces "Published".
- Link text names its destination; never "click here".
- Failure and emptiness give direction and set no mood. Errors state what failed, why, and how to fix it, in the interface's voice (never a person's). No apology, never "Something went wrong".
- Operate copy gives orientation, status and action. Headings say what the area is or what can be done there ("Plan status", "Last sync"). A sentence that could sit in a homepage hero gets rewritten.
- Persuade copy: the headline carries the meaning, the supporting line is one short sentence. No design commentary or prompt language in the UI.
- Empty states offer a next action. Use numerals for counts. Loading labels end with `…`. One name per thing across the product.
- No mannered devices: em-dash asides, colon-then-reveal, scare quotes on invented labels, stock phrases.
- Keep the tone conversational: plain verbs, sentence case, no filler, matched to the brand and the audience. Match the product's existing voice (section 2) and casing convention.

The UX laws and usability heuristics table for judging a design is in `references/review.md`.

## 16. Performance-Facing UI

- Core Web Vitals at p75: LCP at most 2.5s, INP at most 200ms, CLS at most 0.1.
- Images: set `width` and `height` or `aspect-ratio`; `loading="lazy"` below the fold; `fetchpriority="high"` on the hero image; serve WebP or AVIF with `srcset` and `sizes`.
- Fonts: preload the critical files, `font-display: swap`, size-adjusted fallback (`size-adjust`, `ascent-override`) so the swap does not shift layout; `preconnect` to the asset CDN (fonts are self-hosted).
- Lists over about 50 items are virtualized, or use `content-visibility: auto` with `contain-intrinsic-size`.
- No layout reads (`offsetHeight`, `getBoundingClientRect`) inside render or loops that also write; batch reads then writes. Layout comes from flex and grid; no script measurement.
- Motion: CSS before the Web Animations API before a script library; in React use the Motion library when it is available. `will-change` only after a dropped frame or 1px shift is observed, and only for the duration. Scroll effects use scroll timelines or `IntersectionObserver`, never scroll events.
- Guard date, locale and random rendering against hydration mismatch (render on the client after mount, or format with a fixed locale and timezone on the server).
- Reserve space for async content (skeletons, fixed aspect boxes) so loading never moves the page.

## 17. Refinement Passes

Run these as separate, scoped passes after the first full build. Each touches only its named target and adds no color, font, radius or shadow the surface does not already own.

| Pass    | Use when                                    | Method                                                                                                                                                                                                                                                                                                        |
| ------- | ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Bolder  | A section reads flat beside its neighbors   | Reject "more effects" first. Find the system move the section opts out of (display type at full strength, the structural device, the signature motif, density, pacing) and apply it completely. Make one decisive move, then quiet everything around it. Give the target its own rhythm so it reads as a peak |
| Quieter | Several things compete; the page shouts     | Keep one focal point per view. Demote the rest by one emphasis level: mute color, drop weight, remove chrome. Cut decorative effects to the budget                                                                                                                                                            |
| Distill | The surface carries more than its job needs | Delete first, then judge what is missing. Remove any element, sentence or control that does not help a person operate, decide or understand. Collapse duplicate paths to one                                                                                                                                  |
| Polish  | Last, once the design holds                 | No new decisions. Alignment, spacing consistency, concentric radii, optical nudges, every state, copy, timing, browser surfaces (section 10)                                                                                                                                                                  |

- **Subtraction pass, always last before review:** look at the whole and remove one accessory. When the instinct is to add a shape, an effect or a label, refine what is already there instead.
- Order: bolder or quieter decide, distill removes, polish finishes. Check after each that everything outside the target is unchanged and that it is still the same product, more sure of itself.
- A direction that looks complete with a brief field undischarged is unfinished.

## 18. Verification

Code that was not rendered is unreviewed. Run the project's own tooling: Playwright, the Playwright MCP browser tools, a dev server plus a headless browser, Storybook, or a built page opened in a browser. Look for it in `package.json` scripts and the repo before concluding there is none.

Screenshot loop:

1. Start the app or dev server, and note the command and URL.
2. Capture each changed view at widths 375, 768, 1024, 1440 and one ultra-wide (1920+, or 1440 at 50% zoom).
3. Capture light and dark themes when the project supports both.
4. Emulate `prefers-reduced-motion: reduce` and confirm movement is gone and content is visible at rest.
5. Exercise the states with worst-case fixtures: empty, loading (throttle or stub the request), error (force a failure), partial data, and the fixture set below.
6. Tab through the whole flow: focus is always visible, order is logical, nothing is trapped or hidden by sticky bars.
7. Replay motion at 10% speed in the browser's animation tools and walk every state: hover, focus, active, loading, empty. Record a short clip for Persuade motion: it must be noticeable, smooth on mobile and consistent.
8. Run axe or Lighthouse when available and fix violations. Canvas and 3D scenes get a pixel check that they are nonblank and correctly framed.
9. Look at each screenshot and critique it in the order below. Fix, then recapture. One batched look checks contrast, depth, spacing, type and motion state together.

Worst-case fixtures (full catalog in `references/review.md`):

- Text: a 1-letter name; 60+ unbroken characters; CJK with no spaces; RTL; emoji first; a 30-character compound word; a missing value. Identifiers: 60-character email, long URL, UUID, long file name.
- Numbers: 0, 1, 1284, 1000000, -42.5, `NaN` or null, 142% in a bar, a live 99 to 100 change. Collections: 0, 1, page size, page size + 1, 1000+, one item 10x the others, 12 tags.
- Media: missing avatar, panorama, tall image, transparent logo on the dark theme. States: every status value at once, no permission, stale data. Space: 320px viewport; the component in a 280px column.

Critique order. Keep the steps separate, judge the design before any mechanical scan so the scan does not anchor it, and write findings with counts and measurements:

1. Context: what it is, who uses it, in what state of mind.
2. First impression in one sentence.
3. Structure: mental model, information architecture, entry point ("what says start here?").
4. Behavior: feedback, states, flow.
5. Visual: hierarchy, color, type, spacing, depth, icons.
6. Brief audit: score the render against each field of the brief (section 5) on 0-2. Any 0 is a finding. The brief's signature move and thesis must be visible in the screenshot.

Severity follows that order: structural outranks behavioral outranks visual.

Litmus list, pass or fail:

- The brand or product is unmistakable in the first screen (Persuade), or the task is (Operate). There is one visual anchor and one primary action.
- Headings alone explain the page. Each section has one job.
- Every card passes the card test. Every motion passes the purpose test.
- The page still looks finished with all decorative shadows and effects removed. The distinctiveness tests of section 4 still pass on the render.

**Break-it pass:** click rapidly and double-submit, resize while a menu is open, navigate back mid-request, go offline, zoom to 200%, enlarge system text, paste the fixtures, and interrupt every animation halfway.

When screenshots are impossible (no browser, no dev server, sandbox limits), say so in the report and list what was checked instead (code read, contrast computed from tokens, markup reviewed). Never claim a visual pass that did not happen.

Severity checklist for reviewers; report findings as `file:line`, name the tell, and give its fix.

| Severity | Findings                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| -------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Blocker  | Purple-to-blue gradient or neon-on-black default; emoji used as UI icons; placeholder text (lorem ipsum, "John Doe"); missing focus styles; hover-only affordance on touch; width or height animation; mixed icon styles; font swap causing layout shift; contrast below 4.5:1 or 3:1; keyboard trap; layout breaks at 375px; content stranded at `opacity: 0`; animation on a keyboard-initiated action; a hero on an Operate surface; the brief's signature move absent from the render                                                                                                            |
| Major    | Three equal cards or centered hero as the default composition; a card that fails the card test; hero over budget; a hero sized from the viewport; brand test or image test failed; a reflex-list face as the identity with no stated reason; filler verbs in copy; 600ms animations on routine actions; ease-in or bounce easing, or linear on UI movement; entrance from `scale(0)`; missing empty, loading or error state; raw hex in components; more than one primary action; targets under 24px; no reduced-motion handling; second theme inverted and unchecked; layout shift on hover or load |
| Minor    | One radius everywhere; nested radii not concentric; identical card heights; uniform spacing; inconsistent casing; all-caps labels; hover transitions on every card; off-scale spacing or type sizes; missing `tabular-nums` in number columns; straight quotes and three dots instead of `…`; unthemed selection, caret or scrollbar; arbitrary z-index; uniform stagger                                                                                                                                                                                                                             |

Review output format, ending with a verdict (`Block` while any Blocker remains, `Needs changes`, or `Approve`) and a short list of candidates considered and rejected:

```text
src/ui/Queue.tsx:42  Major  centered hero + three equal cards  -> left-align, vary spans 7+5, keep one card for the failing build
src/ui/Queue.css:118 Blocker  outline: none on .row:focus       -> :focus-visible 2px accent ring, offset 2px
Verdict: Block
```

Final self-check (Refactoring UI): clear hierarchy; spacing from the scale; at most 3 type sizes per component; colors from tokens; elevation from the scale; one primary action; text contrast met; hover and focus visible.

## 19. Working in Loom

- When several subagents build UI in one stage, write one design brief (section 5) first and quote it verbatim into every worker brief, so parallel workers share tokens, mode and tone. Workers use the brief's tokens and never invent new ones; a missing token is reported back to the main agent.
- The main agent runs section 4 (three directions, one pick) once, before any worker starts. Workers receive the chosen direction and never re-diverge.
- Codex units open no skill files and no references. A brief for a codex unit quotes the design brief, the mode row from section 3, and the specific rules and snippets that apply (state matrix, spacing scale, contrast numbers, motion tokens and duration table, the tells that matter for that file, any reference snippet it needs).
- A worker brief names which reference files the worker reads (`references/motion-recipes.md` for a drawer, `references/surfaces.md` for a landing page) so it loads only those.
- Reviewer briefs for UI changes include the design brief, the severity checklist and litmus list from section 18, and ask for `file:line` findings with the named tell and fix, a verdict, plus the screenshot evidence or the statement that none was possible.
- Model tier follows `loom-orchestration` Rule 7: new visual or UI design is fable-tier work there, while routine CSS fixes go to the cheapest capable tier.
- Record the chosen direction with `loom memory decision` (or `DESIGN.md` and the project's knowledge files outside a stage) so later stages reuse it.

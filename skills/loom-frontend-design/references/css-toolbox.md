# CSS Toolbox

Layout, color-token and typography recipes for `SKILL.md` sections 6-8 and 10, with support caveats. Elevation and atmosphere recipes are in `css-surfaces.md`. Support notes reflect late 2026; "Baseline" means every current major engine. For anything marked limited, the fallback is the default style and the feature sits behind `@supports`. Check the project's browser targets before relying on a "newly Baseline" feature.

## 1. Support At A Glance

| Feature                              | Use                                     | Support                                           | Fallback                       |
| ------------------------------------ | --------------------------------------- | ------------------------------------------------- | ------------------------------ |
| `oklch()`, `color-mix()`             | Tokens, derived states                  | Baseline                                          | None needed                    |
| `light-dark()`                       | Two themes in one token                 | Baseline                                          | None needed                    |
| Relative color (`oklch(from ...)`)   | Derive hover, tint, ring from one token | Baseline since 2024                               | `color-mix()`                  |
| `contrast-color()`                   | Pick black or white text for a fill     | Baseline since 2026                               | A hand-set `--on-accent` token |
| Container size queries, `cqi`        | Component-level layout                  | Baseline                                          | Viewport query                 |
| Container style queries              | Variant by custom property              | Baseline since 2026                               | A class                        |
| `:has()`                             | Parent and state styling                | Baseline                                          | A class set in script          |
| Subgrid                              | Align card internals across siblings    | Baseline                                          | Fixed row heights              |
| CSS nesting                          | Co-located states                       | Baseline                                          | Flat selectors                 |
| `@starting-style`, `allow-discrete`  | Entry and exit without script           | Baseline since 2024                               | No animation                   |
| `[popover]`, `dialog`                | Top layer, light dismiss                | Baseline                                          | A library primitive            |
| Anchor positioning                   | Tether popovers to triggers             | Limited: Chromium, recent Safari, partial Firefox | A positioning library          |
| Scroll-driven animations             | Scroll reveals, progress                | Baseline since late 2026                          | Static, visible content        |
| View transitions, same document      | State and route morphs                  | Baseline since 2025                               | Instant update                 |
| View transitions, cross document     | Page navigation morphs                  | Limited: no Firefox                               | Normal navigation              |
| `linear()` easing                    | Spring-like curves                      | Baseline                                          | A cubic-bezier                 |
| `sibling-index()`                    | Stagger without `nth-child` lists       | Baseline since 2026                               | No stagger                     |
| `@property`                          | Animate a gradient angle or number      | Baseline since 2024                               | Static value                   |
| `text-wrap: balance`                 | Even heading lines                      | Baseline                                          | Unbalanced lines               |
| `text-wrap: pretty`                  | Fewer orphans                           | Limited: no Firefox                               | Ignored                        |
| `text-box` trim                      | Optical vertical centering              | Limited: no Firefox                               | Keep symmetric padding         |
| `field-sizing: content`              | Auto-growing inputs                     | Baseline since 2026                               | Fixed rows                     |
| `interpolate-size: allow-keywords`   | Animate to `height: auto`               | Limited: Chromium                                 | `grid-template-rows`           |
| `scrollbar-gutter: stable`           | No shift when a scrollbar appears       | Baseline                                          | Accept the shift               |
| `scrollbar-color`, `scrollbar-width` | Themed scrollbars                       | Baseline since 2025                               | Default scrollbars             |
| `accent-color`                       | Brand native checkboxes, radios, ranges | Current engines; older Safari ignores it          | Default controls               |
| `backdrop-filter`                    | Frosted bars                            | Baseline since 2024                               | Near-solid background          |
| `mask-image`                         | Edge fades on any ground                | Baseline                                          | Gradient overlay               |
| `corner-shape`                       | Squircle corners                        | Limited: Chromium                                 | `border-radius`                |
| `prefers-reduced-transparency`       | Drop blur on request                    | Limited: Chromium                                 | Not applied                    |

## 2. Color Tokens

Derive every state from one token so hue stays consistent.

```css
:root {
  --accent: oklch(58% 0.19 255);
  --accent-hover: oklch(from var(--accent) calc(l - 0.06) c h);
  --accent-active: oklch(from var(--accent) calc(l - 0.1) c h);
  --accent-tint: oklch(from var(--accent) 96% calc(c * 0.25) h);
  --accent-ring: oklch(from var(--accent) l c h / 0.35);
  --on-accent: oklch(99% 0.01 255); /* check 4.5:1 by hand */
  --border-soft: color-mix(in oklch, var(--text) 12%, transparent);
  --shadow-ink: oklch(from var(--surface) calc(l - 0.6) calc(c + 0.02) h);
}
```

- High-chroma OKLCH values can leave sRGB; browsers clip them. Keep chroma under about 0.2 for UI colors, or test on an sRGB display.
- `contrast-color(var(--accent))` returns black or white; verify the ratio, it does not guarantee AA.
- Building a ramp: hold hue, step lightness evenly, raise chroma slightly toward the ends, drift hue a few degrees warmer for light steps and cooler for dark ones.
- Theme switch by attribute, with the system as default:

```css
:root {
  color-scheme: light dark;
}
:root[data-theme="light"] {
  color-scheme: light;
}
:root[data-theme="dark"] {
  color-scheme: dark;
}
:root[data-theme-switching] * {
  transition: none !important; /* set for one frame while flipping */
}
```

## 3. Layout

```css
/* self-adjusting grid, no breakpoints */
.auto-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(18rem, 100%), 1fr));
  gap: 1.5rem;
}
/* asymmetric split that stacks */
.split {
  display: grid;
  grid-template-columns: minmax(0, 7fr) minmax(0, 5fr);
  gap: clamp(1.5rem, 4vw, 4rem);
}
@media (max-width: 48rem) {
  .split {
    grid-template-columns: minmax(0, 1fr);
  }
}
/* full-bleed band with a constrained inner column */
.band {
  display: grid;
  grid-template-columns: minmax(1rem, 1fr) minmax(0, 72rem) minmax(1rem, 1fr);
}
.band > * {
  grid-column: 2;
}
.band > .bleed {
  grid-column: 1 / -1;
}
/* overlap: an element straddling two sections */
.straddle {
  margin-block-end: -4rem;
  position: relative;
  z-index: 1;
}
@media (max-width: 48rem) {
  .straddle {
    margin-block-end: 0;
  }
}
```

Component-level response with container queries:

```css
.card-host {
  container: card / inline-size;
}
@container card (min-width: 28rem) {
  .card {
    grid-template-columns: 8rem 1fr;
  }
}
```

Aligned card internals with subgrid (titles, bodies and footers line up across a row):

```css
.cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr));
  gap: 1.5rem;
}
.cards > article {
  display: grid;
  grid-row: span 3;
  grid-template-rows: subgrid;
  gap: 0.75rem;
}
```

State styling without script:

```css
.field:has(:user-invalid) {
  --field-border: var(--danger);
}
label:has(input:checked) {
  background: var(--accent-tint);
  border-color: var(--accent);
}
```

Tethered menu with anchor positioning (limited support; keep the library fallback):

```css
@supports (position-area: block-end) {
  .trigger {
    anchor-name: --menu;
  }
  .menu {
    position: fixed;
    position-anchor: --menu;
    position-area: block-end span-inline-end;
    position-try-fallbacks: flip-block, flip-inline;
    margin-block: 6px;
  }
}
```

Stability:

```css
html {
  scrollbar-gutter: stable;
}
.icon-button {
  inline-size: 2.5rem;
  aspect-ratio: 1;
}
.counter {
  min-inline-size: 4ch;
  font-variant-numeric: tabular-nums;
  text-align: end;
}
textarea {
  field-sizing: content;
  min-block-size: 3lh;
  max-block-size: 12lh;
}
.tab {
  display: inline-grid;
}
.tab::after {
  content: attr(
    data-label
  ); /* reserves the bold width so selection does not shift layout */
  grid-area: 1 / 1;
  font-weight: 600;
  visibility: hidden;
}
.tab > span {
  grid-area: 1 / 1;
}
```

Hit area extension for a small control (hit areas never overlap):

```css
.checkbox {
  position: relative;
  inline-size: 20px;
  block-size: 20px;
}
.checkbox::after {
  content: "";
  position: absolute;
  inset: -12px;
}
```

## 4. Typography

Variable font with a metric-matched fallback:

```css
@font-face {
  font-family: "Face";
  src: url("/fonts/face-var.woff2") format("woff2");
  font-weight: 100 900;
  font-stretch: 75% 125%;
  font-display: swap;
}
@font-face {
  font-family: "Face Fallback";
  src: local("Arial");
  size-adjust: 104%;
  ascent-override: 92%;
  descent-override: 24%;
}
body {
  font-family: "Face", "Face Fallback", sans-serif;
  font-weight: 420;
}
.label {
  font-weight: 550;
  font-stretch: 90%;
}
```

- Prefer `font-weight`, `font-stretch`, `font-optical-sizing` and `font-style` over `font-variation-settings`. That low-level property replaces its whole value on every declaration; set custom axes through custom properties in one rule.
- Tune the `size-adjust` and override numbers per face until the swap moves nothing.

OpenType features. Confirm the face ships each feature; stylistic set numbers differ per face:

```css
.num,
td[data-type="number"] {
  font-variant-numeric: tabular-nums lining-nums;
}
.code-ui {
  font-variant-numeric: slashed-zero;
  font-feature-settings: "ss02" 1; /* a disambiguation set, when the face has one */
}
.prose {
  font-variant-numeric: oldstyle-nums proportional-nums;
  hyphens: auto;
}
/* small caps stay available */
.caps {
  font-variant-caps: all-small-caps;
  letter-spacing: 0.05em;
}
/* all caps and the 0.05em tracking apply only when the brief asks for caps */
.caps-raw {
  text-transform: uppercase;
  letter-spacing: 0.05em;
  font-feature-settings: "case" 1; /* punctuation aligned to cap height */
}
.fraction {
  font-variant-numeric: diagonal-fractions;
}
```

Optical trim, as an enhancement over symmetric padding:

```css
@supports (text-box: trim-both cap alphabetic) {
  .badge,
  .button {
    text-box: trim-both cap alphabetic;
  }
}
```

One heading in two tones, in place of an eyebrow:

```html
<h2>
  Send invoices in minutes. <span class="muted">Clients pay by card.</span>
</h2>
```

Native hooks worth theming:

```css
li::marker {
  color: var(--muted);
}
::placeholder {
  color: var(--muted);
  opacity: 1;
}
kbd {
  padding: 0.1em 0.4em;
  border-radius: 4px;
  background: var(--raised);
  box-shadow:
    0 0 0 1px var(--border-soft),
    0 1px 0 var(--border-soft);
  font: 0.85em/1.4 var(--font-mono);
}
```

## 5. CSS Pitfalls

- A type-level selector and a component selector that both set section padding cancel each other. Give spacing one owner: the layout container sets gaps, components set none outside themselves.
- A hidden starting state outside `@supports` or outside a motion media query strands content when the animation never runs.
- `100vh` ignores mobile browser chrome. Use `100dvh` for app shells. A hero takes its height from its content and padding, never from a viewport unit.
- `overflow: hidden` on a tight line-height clips diacritics and descenders. Clip the container one level up or loosen the leading.
- Text in flex and grid children overflows without `min-width: 0`.
- Rapid state changes must set the final state explicitly and never wait for an animation-end event.
- Gradient text needs the gradient removed inside `::selection`.
- Dark gradients band. Add grain or use an image.

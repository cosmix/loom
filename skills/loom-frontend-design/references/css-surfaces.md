# Surface And Atmosphere Recipes

Elevation, border and background recipes for `SKILL.md` section 9. Tokens such as `--surface`, `--text`, `--accent`, `--accent-tint`, `--border-soft` and `--shadow-ink` come from `SKILL.md` section 8 and `css-toolbox.md` section 2. Support caveats are in the table at the top of `css-toolbox.md`.

## 1. Surfaces And Elevation

```css
:root {
  --ring: 0 0 0 1px color-mix(in oklch, var(--shadow-ink) 8%, transparent);
  --elev-1:
    var(--ring),
    0 1px 2px -1px color-mix(in oklch, var(--shadow-ink) 10%, transparent),
    0 2px 4px color-mix(in oklch, var(--shadow-ink) 6%, transparent);
  --elev-2:
    var(--ring),
    0 2px 4px color-mix(in oklch, var(--shadow-ink) 8%, transparent),
    0 6px 12px color-mix(in oklch, var(--shadow-ink) 8%, transparent);
  --elev-3:
    0 2px 4px color-mix(in oklch, var(--shadow-ink) 6%, transparent),
    0 8px 16px color-mix(in oklch, var(--shadow-ink) 8%, transparent),
    0 24px 48px color-mix(in oklch, var(--shadow-ink) 10%, transparent);
  --edge-top: inset 0 1px 0 rgb(255 255 255 / 0.08); /* lit top edge of a raised surface */
}
:root[data-theme="dark"] {
  --ring: 0 0 0 1px rgb(255 255 255 / 0.08);
  --elev-1: var(--ring);
  --elev-2: var(--ring), 0 8px 16px rgb(0 0 0 / 0.4);
  --elev-3: var(--ring), 0 24px 48px rgb(0 0 0 / 0.5);
}
.card {
  box-shadow: var(--elev-1);
}
.menu {
  box-shadow: var(--elev-2);
}
.modal {
  box-shadow: var(--elev-3);
}
.button-primary {
  box-shadow: var(--elev-1), var(--edge-top);
}
.button-primary:active {
  box-shadow: var(--ring);
}
.well {
  box-shadow: inset 0 1px 2px
    color-mix(in oklch, var(--shadow-ink) 12%, transparent); /* recessed */
}
```

| Level     | Use                                           |
| --------- | --------------------------------------------- |
| Ring only | Flat cards, inputs at rest in a flat system   |
| 1         | Cards, raised buttons                         |
| 2         | Dropdowns, popovers, sticky bars over content |
| 3         | Modals, command palettes                      |

- Flat direction: skip levels 1-3 and separate with tonal layers (surface lightness steps of 3-5%) and 1px rules.
- Fewer borders, in this order: a shadow ring, two slightly different surface colors, more spacing.
- Hairline dividers between grid cells without borders: a `1px` grid `gap` over a contrasting parent background.

```css
.cells {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 1px;
  background: var(--border-soft);
}
.cells > * {
  background: var(--surface);
}
```

- Image outline in both themes:

```css
img,
video {
  outline: 1px solid rgb(0 0 0 / 0.1);
  outline-offset: -1px;
}
:root[data-theme="dark"] :is(img, video) {
  outline-color: rgb(255 255 255 / 0.1);
}
```

## 2. Atmosphere

For Persuade and Experience surfaces, and only from the brief's world. Each recipe counts toward the limit of 2-4 decorative effects per page.

Grain (also hides gradient banding). Static, small tile, fixed layer:

```css
body::before {
  content: "";
  position: fixed;
  inset: 0;
  z-index: 50;
  pointer-events: none;
  opacity: 0.05;
  mix-blend-mode: overlay;
  background-image: url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='160' height='160'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='0.8' numOctaves='2' stitchTiles='stitch'/><feColorMatrix values='0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>");
}
```

Gradient mesh from layered radial gradients, hues within 30 degrees, anchored to the layout instead of floating as orbs:

```css
.mesh {
  background:
    radial-gradient(120% 80% at 0% 0%, oklch(86% 0.08 200) 0%, transparent 60%),
    radial-gradient(
      90% 70% at 100% 20%,
      oklch(82% 0.1 220) 0%,
      transparent 55%
    ),
    radial-gradient(
      100% 90% at 50% 100%,
      oklch(90% 0.06 185) 0%,
      transparent 60%
    ),
    oklch(95% 0.02 200);
}
```

Line and dot patterns at low contrast:

```css
.grid-paper {
  background-image:
    linear-gradient(var(--border-soft) 1px, transparent 1px),
    linear-gradient(90deg, var(--border-soft) 1px, transparent 1px);
  background-size: 24px 24px;
}
.dots {
  background-image: radial-gradient(var(--border-soft) 1px, transparent 1.5px);
  background-size: 16px 16px;
}
.hatch {
  background-image: repeating-linear-gradient(
    45deg,
    var(--border-soft) 0 1px,
    transparent 1px 8px
  );
}
```

Eased scrim for text over an image. A two-stop fade shows an edge; these stops follow a smooth curve:

```css
.scrim {
  background: linear-gradient(
    to bottom,
    rgb(12 16 22 / 0) 0%,
    rgb(12 16 22 / 0.03) 10%,
    rgb(12 16 22 / 0.09) 20%,
    rgb(12 16 22 / 0.19) 30%,
    rgb(12 16 22 / 0.32) 40%,
    rgb(12 16 22 / 0.45) 50%,
    rgb(12 16 22 / 0.58) 60%,
    rgb(12 16 22 / 0.71) 70%,
    rgb(12 16 22 / 0.81) 80%,
    rgb(12 16 22 / 0.88) 90%,
    rgb(12 16 22 / 0.9) 100%
  );
}
```

Other ways to hold text on an image: lower the image contrast, colorize it with one palette hue (`mix-blend-mode: multiply` over a color layer), or crop to a calm area.

Edge fade for scroll containers on any ground:

```css
.scroller {
  mask-image: linear-gradient(
    to bottom,
    transparent,
    #000 24px,
    #000 calc(100% - 24px),
    transparent
  );
}
```

The mask also fades the scrollbar and any focus outline at the edge; pad the content so focused items sit inside the solid zone.

Frosted bar, the functional form of glass. Small, fixed, over scrolling content:

```css
.bar {
  background: color-mix(in oklch, var(--surface) 88%, transparent);
}
@supports (backdrop-filter: blur(1px)) {
  .bar {
    background: color-mix(in oklch, var(--surface) 72%, transparent);
    backdrop-filter: blur(16px) saturate(160%);
  }
}
@media (prefers-reduced-transparency: reduce), (prefers-contrast: more) {
  .bar {
    background: var(--surface);
    backdrop-filter: none;
    border-bottom: 1px solid var(--border-soft);
  }
}
```

Never stack two translucent surfaces. Text over the bar holds 4.5:1 against any content beneath.

Animated gradient angle with a typed property (decorative, one per page, stopped under reduced motion):

```css
@property --angle {
  syntax: "<angle>";
  inherits: false;
  initial-value: 0deg;
}
.halo {
  background: conic-gradient(
    from var(--angle),
    var(--accent),
    var(--accent-tint),
    var(--accent)
  );
}
@media (prefers-reduced-motion: no-preference) {
  .halo {
    animation: turn 8s linear infinite;
  }
  @keyframes turn {
    to {
      --angle: 360deg;
    }
  }
}
```

Custom cursor, Experience only, with the system cursor as fallback: `cursor: url("/cursor.svg") 4 4, auto;`. Never hide the cursor over controls.

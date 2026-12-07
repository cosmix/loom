# Motion Recipes

Component snippets for `SKILL.md` section 13. Each assumes the tokens in `motion.md` section 1 (`--ease-out`, `--ease-in-out`, `--ease-drawer`, `--ease-icon`, the `--dur-*` set, `--press-scale`, `--stagger`) and leaves content visible when the animation never runs. Pass the frequency gate and the purpose test before using any of them.

## 1. Press and hover

```css
.button {
  transition:
    transform var(--dur-press) var(--ease-out),
    background-color var(--dur-state) ease;
}
.button:active {
  transform: scale(var(--press-scale));
}
.button[data-static]:active {
  transform: none; /* opt-out where motion distracts */
}
@media (hover: hover) and (pointer: fine) {
  .button:hover {
    background-color: var(--accent-hover);
  }
}
```

`:active` needs no hover gate; it is a real press on touch. Hover displacement stays under 2px.

## 2. Popover, menu, dropdown

Grows from its trigger, enters without script, exits with a transition. `@starting-style` and `allow-discrete` are Baseline since 2024; older browsers show the popover with no animation.

```css
[popover] {
  opacity: 0;
  transform: scale(0.95);
  transform-origin: var(--origin, top left); /* set to the trigger's corner */
  transition:
    opacity var(--dur-popover) var(--ease-out),
    transform var(--dur-popover) var(--ease-out),
    overlay var(--dur-popover) allow-discrete,
    display var(--dur-popover) allow-discrete;
}
[popover]:popover-open {
  opacity: 1;
  transform: scale(1);
  @starting-style {
    opacity: 0;
    transform: scale(0.95);
  }
}
```

Component libraries that expose the anchor point (`--transform-origin` or similar) supply the origin; use it. Context menus get an exit only. Menus opened by keyboard appear instantly.

## 3. Tooltip

Delay the first one about 400ms. While one is open, neighbors open instantly: the script sets `data-instant` on the group.

```css
.tooltip {
  transform-origin: var(--origin, bottom center);
  transition:
    opacity var(--dur-tooltip) var(--ease-out),
    transform var(--dur-tooltip) var(--ease-out);
}
.tooltip[data-state="closed"] {
  opacity: 0;
  transform: scale(0.97);
}
.tooltip[data-instant] {
  transition-duration: 0ms;
}
```

## 4. Modal dialog

Centered origin. Backdrop and surface share one duration so they read as one event.

```css
dialog {
  opacity: 0;
  transform: scale(0.96);
  transition:
    opacity var(--dur-surface-exit) var(--ease-out),
    transform var(--dur-surface-exit) var(--ease-out),
    overlay var(--dur-surface-exit) allow-discrete,
    display var(--dur-surface-exit) allow-discrete;
}
dialog[open] {
  opacity: 1;
  transform: scale(1);
  transition-duration: var(--dur-surface-enter);
  @starting-style {
    opacity: 0;
    transform: scale(0.96);
  }
}
dialog::backdrop {
  background-color: rgb(0 0 0 / 0);
  transition:
    background-color var(--dur-surface-exit) var(--ease-out),
    overlay var(--dur-surface-exit) allow-discrete,
    display var(--dur-surface-exit) allow-discrete;
}
dialog[open]::backdrop {
  background-color: rgb(0 0 0 / 0.5);
  transition-duration: var(--dur-surface-enter);
}
@starting-style {
  dialog[open]::backdrop {
    background-color: rgb(0 0 0 / 0);
  }
}
```

## 5. Toast

Transitions, so a new toast retargets a moving stack. Percent translation follows the element's own size.

```css
.toast {
  opacity: 1;
  transform: translateY(0);
  transition:
    opacity 400ms ease,
    transform 400ms ease;
  @starting-style {
    opacity: 0;
    transform: translateY(100%);
  }
}
.toast[data-leaving] {
  opacity: 0;
  transform: translateY(40%);
  transition-duration: 200ms;
}
```

Toasts auto-dismiss in 3-5 seconds, pause on hover and when the tab is hidden, and never steal focus. Errors stay until dismissed.

## 6. Drawer or edge sheet

```css
.sheet {
  transform: translateX(100%);
  transition: transform var(--dur-sheet) var(--ease-drawer);
}
.sheet[data-open] {
  transform: translateX(0);
}
.sheet[data-dragging] {
  transition: none; /* the sheet follows the finger 1:1 */
}
```

A small floating panel that is not attached to an edge uses 200ms. One component uses one timing family: a drawer that opens in 500ms and resizes in 200ms reads as two objects.

## 7. Disclosure and accordion

```css
.disclosure {
  display: grid;
  grid-template-rows: 0fr;
  transition: grid-template-rows 200ms var(--ease-out);
}
.disclosure[data-open] {
  grid-template-rows: 1fr;
}
.disclosure > div {
  overflow: hidden;
}
```

Script-driven height: measure an inner element with `ResizeObserver`, animate the outer one, guard a zero measurement on first render.

## 8. Tabs with an exact color change

Duplicate the tab list, style the copy as active, and clip the copy to the active tab. One element is revealed, so text and ground change in perfect sync.

```css
.tabs {
  position: relative;
}
.tabs-active {
  position: absolute;
  inset: 0;
  pointer-events: none;
  background: var(--accent);
  color: var(--on-accent);
  clip-path: inset(
    0 var(--right) 0 var(--left) round 999px
  ); /* script sets --left and --right */
  transition: clip-path 250ms var(--ease-in-out);
}
```

Mark the copy `aria-hidden="true"`. Tabs switched by keyboard skip the transition.

## 9. Hold to confirm

Press fills slowly, release snaps back.

```css
.hold::after {
  content: "";
  position: absolute;
  inset: 0;
  background: var(--danger);
  clip-path: inset(0 100% 0 0);
  transition: clip-path 200ms var(--ease-out);
}
.hold:active::after {
  clip-path: inset(0);
  transition: clip-path 2s linear;
}
```

Pair it with a keyboard path (a confirm step) and a visible instruction.

## 10. Shadow on hover

Use it only on a card that is itself the interaction (a link or a selectable card). A hover transition on every card is a tell.

Fade a pseudo-element that holds the larger shadow (`--elev-*` tokens from `css-surfaces.md`); animating `box-shadow` repaints every frame.

```css
.card {
  position: relative;
  box-shadow: var(--elev-1);
}
.card::after {
  content: "";
  position: absolute;
  inset: 0;
  z-index: -1;
  border-radius: inherit;
  box-shadow: var(--elev-3);
  opacity: 0;
  transition: opacity 200ms var(--ease-out);
  pointer-events: none;
}
@media (hover: hover) and (pointer: fine) {
  .card:hover::after {
    opacity: 1;
  }
}
```

## 11. Icon swap (play to pause, copy to check)

Both icons stay in the DOM, stacked. A 2-4px blur bridges the two shapes.

```css
.swap {
  display: inline-grid;
}
.swap > svg {
  grid-area: 1 / 1;
  transition:
    opacity 300ms var(--ease-icon),
    transform 300ms var(--ease-icon),
    filter 300ms var(--ease-icon);
}
.swap > svg[data-hidden] {
  opacity: 0;
  transform: scale(0.25);
  filter: blur(4px);
}
```

Animate icons only for state changes, hover-revealed actions and loading or success indicators. Navigation icons stay still. Keep animated blur at 8px or less.

## 12. Staged entrance for a Persuade hero

Content is visible at rest; the animation only supplies a starting state. Use it once per page.

```css
@media (prefers-reduced-motion: no-preference) {
  .stage > * {
    animation: rise 500ms var(--ease-out) both;
  }
  .stage > :nth-child(2) {
    animation-delay: 100ms;
  }
  .stage > :nth-child(3) {
    animation-delay: 180ms; /* gaps shrink: uniform stagger reads as a metronome */
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(12px);
      filter: blur(4px);
    }
  }
}
```

Keep the offset at 8-16px so it reads as a settle. Split a title into words at about 80ms only for a rare, first-run moment.

## 13. List stagger in product UI

```css
@supports (transition-delay: calc(sibling-index() * 1ms)) {
  .menu[data-open] > li {
    transition-delay: calc(min(sibling-index(), 6) * var(--stagger));
  }
}
```

`sibling-index()` reached Baseline in 2026; without it the items appear together, which is the correct fallback. Total stagger stays under 300ms, first six items only, never on keyboard-triggered UI.

## 14. Leaving items

An element that leaves stops taking space at once, so siblings close the gap while it fades: set it to `position: absolute` at its current box before animating out (in Motion, `AnimatePresence mode="popLayout"`). Exit with a small fixed move (`translateY(-12px)`, opacity, optional `blur(4px)`) over 150ms. A full slide-out only when the destination matters (a card returning to its list, a drawer closing). Disable pointer events on exiting elements.

## 15. Skeleton

A background-position sweep reads as loading more clearly than an opacity pulse. Loop of 1.2-1.5 seconds, stopped under reduced motion.

```css
.skeleton {
  background: linear-gradient(
      90deg,
      var(--raised) 25%,
      var(--surface) 37%,
      var(--raised) 63%
    )
    0 0 / 400% 100%;
}
@media (prefers-reduced-motion: no-preference) {
  .skeleton {
    animation: sweep 1.4s ease-in-out infinite;
  }
  @keyframes sweep {
    from {
      background-position: 100% 0;
    }
    to {
      background-position: 0 0;
    }
  }
}
```

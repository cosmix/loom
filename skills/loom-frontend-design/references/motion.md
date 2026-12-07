# Motion Kit

Tokens and long-form rules for `SKILL.md` section 13: easing choices, scroll and navigation motion, springs, gestures, choreography, performance and the motion review checklist. Run the frequency gate and the purpose test there first: most motion ideas end at that step. Component snippets are in `motion-recipes.md`.

## 1. Tokens

```css
:root {
  --ease-out: cubic-bezier(0.22, 1, 0.36, 1); /* enter, exit, state change */
  --ease-in-out: cubic-bezier(0.77, 0, 0.175, 1); /* on-screen moves */
  --ease-drawer: cubic-bezier(0.32, 0.72, 0, 1); /* edge sheets */
  --ease-icon: cubic-bezier(0.2, 0, 0, 1); /* icon cross-fade */
  --dur-state: 120ms;
  --dur-press: 140ms;
  --dur-tooltip: 125ms;
  --dur-popover: 180ms;
  --dur-surface-enter: 260ms;
  --dur-surface-exit: 180ms;
  --dur-sheet: 500ms;
  --press-scale: 0.97;
  --stagger: 40ms; /* product UI; 80-150ms for a Persuade hero */
}
```

`--ease-drawer` starts steep and lands soft, which lets a 500ms sheet still feel quick. Keep one `--ease-out` per project. The built-in `ease-out` and `ease-in-out` keywords are too weak to read as intentional; use the curves above.

| Choice                                  | Rule                                                                          |
| --------------------------------------- | ----------------------------------------------------------------------------- |
| Entering or exiting                     | `--ease-out`; exit at 60-75% of the enter duration                            |
| Moving or morphing on screen            | `--ease-in-out`                                                               |
| Hover, color, opacity                   | `ease`, 100-160ms                                                             |
| Progress, hold-to-confirm fill, marquee | `linear`                                                                      |
| Gesture release                         | Spring seeded with release velocity, bounce 0.1-0.3                           |
| Never                                   | `ease-in` on UI; bounce or elastic outside gesture release; `transition: all` |

Asymmetric timing: slow where the person is deciding, fast where the system responds. Scale duration with distance for resizing containers: `clamp(150ms, calc(var(--delta-px) * 0.5ms), 270ms)` computed in script.

## 2. Scroll And Navigation

### Scroll-driven reveal and progress

Runs on the compositor with no observers. Baseline since late 2026; gate with `@supports` and keep the hidden starting state inside the gate so content is visible everywhere else.

```css
@supports (animation-timeline: view()) {
  @media (prefers-reduced-motion: no-preference) {
    .reveal {
      animation: reveal linear both;
      animation-timeline: view();
      animation-range: entry 0% entry 60%;
    }
    .progress {
      transform-origin: left;
      animation: grow linear both;
      animation-timeline: scroll(root);
    }
  }
}
@keyframes reveal {
  from {
    opacity: 0;
    transform: translateY(16px);
  }
}
@keyframes grow {
  from {
    transform: scaleX(0);
  }
}
```

One scroll-linked effect per page. Image reveals use `clip-path: inset(0 0 100% 0)` to `inset(0)`.

### View transitions

Same-document transitions are Baseline since 2025. Cross-document (`@view-transition`) lacks Firefox support: enhancement only. Use for navigation-level changes and shared-element morphs.

```css
.thumb[data-active] {
  view-transition-name: hero; /* unique while transitioning; remove afterwards */
}
::view-transition-group(hero) {
  animation-duration: 300ms;
  animation-timing-function: var(--ease-out);
}
@media (prefers-reduced-motion: reduce) {
  ::view-transition-group(*),
  ::view-transition-old(*),
  ::view-transition-new(*) {
    animation: none;
  }
}
```

```js
if (document.startViewTransition)
  document.startViewTransition(() => updateDom());
else updateDom();
```

Direction follows the mental model: forward moves content left or up, back moves it right or down. In-page anchors use `scroll-behavior: smooth` with `scroll-margin-top`, disabled under reduced motion.

## 3. Springs And Gestures

Use a spring for drag release, interruptible gestures and overshoot-and-settle. Springs keep velocity when interrupted; keyframes restart from zero.

CSS approximation with `linear()` (Baseline). Fixed duration, no velocity handoff, adequate for non-drag UI:

```css
:root {
  --spring-settle: linear(
    0,
    0.173,
    0.442,
    0.657,
    0.801,
    0.888,
    0.939,
    0.967,
    0.983,
    0.991,
    0.995,
    0.998,
    0.999,
    1
  );
  --spring-bounce: linear(
    0,
    0.222,
    0.584,
    0.855,
    0.996,
    1.043,
    1.042,
    1.026,
    1.011,
    1.002,
    0.999,
    0.998,
    0.999,
    1
  );
}
.sheet-settle {
  transition: transform 600ms var(--spring-settle);
}
```

`--spring-settle` has no overshoot. `--spring-bounce` overshoots about 4% and belongs to gesture release only.

Library springs (Motion and similar):

| Use                      | Config                                           |
| ------------------------ | ------------------------------------------------ |
| Default UI spring        | `{ type: "spring", duration: 0.5, bounce: 0 }`   |
| Gesture release, playful | `{ type: "spring", duration: 0.5, bounce: 0.2 }` |
| Icon swap                | `{ type: "spring", duration: 0.3, bounce: 0 }`   |
| Drag release, stiff      | `{ stiffness: 500, damping: 30 }`                |
| Interruptible panel      | `{ stiffness: 400, damping: 25 }`                |

Gesture rules:

- Track the pointer 1:1 while it is down: no easing, no spring, no transition.
- `setPointerCapture` on drag start; ignore extra touch points after it.
- Write the transform to the element's own style. A custom property on a parent restyles every child each frame.
- Dismiss on velocity as well as distance: `velocity = distance / elapsedMs`; dismiss above about 0.11 px/ms or past 40-50% of travel.
- Rubber-band past the edge with friction instead of a hard stop. Snap back fast.
- A swipe dismisses along the axis the element entered on.
- A sheet closed by a button gets no bounce: no force was applied.
- During drag, disable text selection. Custom pan and zoom regions set `touch-action: none`.
- Every gesture has a tap or keyboard alternative.
- Squash and stretch stay within 0.95-1.05.

## 4. Choreography

Cast every element of a group before writing delays:

| Role       | Behavior                                     |
| ---------- | -------------------------------------------- |
| Lead       | Moves first, travels farthest; one per group |
| Support    | Follows the lead with smaller motion         |
| Decoration | Fades only, or does nothing                  |
| Static     | Does not animate                             |

Relationships between any two moving things: together (the default), overlap (stagger), sequence (only when overlap looks broken; let the handoff overlap slightly), carry (animate the parent and let children ride along).

- One entrance per container. Never slide a panel in and stagger its children.
- Two elements that both want the lead reveal a hierarchy problem; fix the layout.
- Exits are simultaneous, shorter and simpler than entrances, with no reverse stagger. An exit leaves the way the element came in.
- Attention loops (a nudging hand, a pulsing dot): wait 2.5s before the first run, repeat about every 6s, stop on interaction.
- Default-state elements get no entrance on first render (`AnimatePresence initial={false}` in Motion).
- With wait-mode presence the total time doubles; halve each leg.
- Under reduced motion: drop delays and movement, keep opacity, the group appears together.
- Motion matches the brief's tone across every component.

Storyboard format for a sequence with more than two stages. Write it as a comment above the code and keep every delay in one named constant block, in milliseconds after the trigger:

```text
STORYBOARD (ms after trigger: hero enters viewport)
   0  chart ground fades in
 150  product name rises 12px, blur clears
 250  supporting sentence rises
 330  primary action rises
 700  tide curve draws left to right (700ms, ease-in-out)
```

Feel-dependent values (spring, stagger, blur, radius) are named constants at the top of the file so a person can tune them. One integer stage drives the sequence; clear timers on unmount.

## 5. Performance

- Frame budget: 16.7ms at 60Hz, 8ms at 120Hz. Design against 8ms.
- Cost order: composite (`transform`, `opacity`) under paint (color, shadow, gradient, filter, clip) under layout (size, position, flow). Downgrade the technique before removing the motion.
- Predetermined motion in CSS or the Web Animations API runs on the compositor and survives a busy main thread. Script-driven frames are for dynamic, interruptible motion.
- Animated `filter: blur()` at 8px or less. `backdrop-filter` on small fixed elements only; never animate its radius.
- `will-change: transform` only after seeing a dropped frame or a 1px shift, on that element, for the duration.
- Animating text: animate a wrapper. SVG parts: transform a `g` with `transform-box: fill-box; transform-origin: center`.
- In component frameworks write per-frame values to the element through a ref; no state update per pointer move.
- Pause loops off-screen. Cap autoplaying video and unmount it off-screen on mobile.
- Test on a real phone, in low-power mode and in Safari.

## 6. Debugging And Review

- Replay at 10% speed in the browser's animation panel, or raise durations 2-5x temporarily, and step frame by frame.
- Interrupt every animation halfway: reverse it, re-trigger it, navigate away.
- Look again the next day.

Motion review checklist. Each hit is a finding:

| Check                                                        | Fix                        |
| ------------------------------------------------------------ | -------------------------- |
| `transition: all`                                            | Name the properties        |
| Entry from `scale(0)`                                        | Start at 0.95 with opacity |
| `ease-in` or `linear` on UI movement                         | `--ease-out`               |
| `transform-origin: center` on a popover                      | Origin at the trigger      |
| Animation on a keyboard-initiated action                     | Remove                     |
| Duration over 300ms outside modals and sheets                | Shorten                    |
| Hover motion without the hover media query                   | Gate it                    |
| Keyframes on a rapidly re-triggered element                  | Transition                 |
| Same speed for enter and exit                                | Exit at 60-75%             |
| All items appear at once, or with uniform stagger, in a hero | Roles and shrinking gaps   |
| Content at `opacity: 0` until script runs                    | Visible at rest            |
| Motion as the only signal of a state change                  | Add a static cue           |
| No reduced-motion path                                       | Opacity only, no delays    |

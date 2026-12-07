# Review And Critique Method

Long forms for `SKILL.md` section 18: how to critique a rendered UI, the full worst-case fixture catalog, the break-it pass, mechanical self-checks, report formats and the UX laws table. A reviewer needs the design brief, the screenshots and this file.

## 1. Two Assessments, Then Synthesis

Run the design assessment and the mechanical scan separately, design first. A scan read beforehand anchors the judgment on what a search can find. A clean scan is a floor; it proves nothing about whether the design is good.

| Assessment    | Input                                    | Output                                                   |
| ------------- | ---------------------------------------- | -------------------------------------------------------- |
| A. Design     | Screenshots, the brief, the running page | Findings from sections 2-4 below                         |
| B. Mechanical | Source and computed styles               | Hits from section 6 and the severity table in `SKILL.md` |
| Synthesis     | Both                                     | One ranked list; note what each assessment caught alone  |

An independent reviewer gets the code and the brief, never the author's conclusions.

## 2. Critique Order

Keep the steps separate and in this order.

| Step                 | Ask                                                                                                                               | Evidence to write down                                                        |
| -------------------- | --------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| 0. Context           | What is it, who uses it, in what state of mind? A filing form for a stressful life event needs different care than a music player | One sentence                                                                  |
| 1. First impression  | What does the eye do in the first two seconds?                                                                                    | One direct sentence, written before analysis                                  |
| 2. Structure         | Does the layout match the mental model of the task? Is there an entry point that says "start here"? Is disclosure progressive?    | The path a first-time visitor takes, step by step                             |
| 3. Behavior          | Does every action answer? Are states complete? Does the flow set expectations and reward completion?                              | States seen and states missing                                                |
| 4. Visual            | Hierarchy, color, type, spacing, depth, icons                                                                                     | Counts: background colors, accents, type sizes, weights, radii, shadow styles |
| 5. Consistency       | Same thing, same look, same name? Conventions of the category respected?                                                          | Each deviation with its location                                              |
| 6. Brief audit       | Does the render deliver each field of the brief?                                                                                  | The score table in section 3                                                  |
| 7. Top opportunities | The 3-5 changes that would improve it most, ranked                                                                                | Each with its impact on the person using it                                   |

Lenses for step 4:

- **Noticing:** count and name things before judging them. "Four competing background colors" is a finding; "feels busy" is not one.
- **Category standard:** what would the best product of this category do at this spot? Compare a notes app with the best notes apps, a dashboard with the best dashboards.
- **Facets:** pick the 3-5 qualities that matter for this surface (speed, calm, trust, play) and check each is executed consistently.
- **Care at the edges:** empty states, error messages, transitions, long content. Care there marks finished work.
- **Squint:** blur the screenshot. The primary element, the second and the groups must survive.
- **Redundancy:** labels and copy that repeat what the person already knows.

Severity order: a wrong mental model outranks a missing state, which outranks a muddy shadow.

Voice: specific, decisive, factual first, with counts and measurements. No hedging, no praise padding, no "feels off", no change request without its reason. Issue format:

```text
Issue name. Observation with a count or measurement. Effect on the person using it. What it could be instead.
```

## 3. Scoring The Render Against The Brief

Score each field of the brief 0, 1 or 2 from the screenshots. Any 0 is a finding. A field that reads like a mood cannot be scored: send the brief back.

| Brief field        | 2                                                        | 1                                        | 0                                           |
| ------------------ | -------------------------------------------------------- | ---------------------------------------- | ------------------------------------------- |
| Mode               | Every mode rule holds                                    | One lapse (a decorative band in Operate) | Wrong register for the surface              |
| Thesis             | Visible in the first viewport without reading            | Visible after reading the copy           | Could be any product of the category        |
| Signature move     | Present, loud, the only loud thing                       | Present and competing with other effects | Absent or diluted                           |
| Content plan       | One job per section, in the planned order                | A section does two jobs                  | Sections repeat or have no job              |
| Interaction thesis | Each planned motion is there and passes the purpose test | Some missing or generic                  | Scattered default motion                    |
| Color strategy     | Regions match the named strategy                         | Strategy readable, accents scattered     | A neutral page with sprinkled accent        |
| Type               | Faces and roles as stated, scale clear                   | Roles blurred                            | Reflex faces or one undifferentiated weight |
| Shape, elevation   | One shape idea, concentric radii, one light direction    | Minor mixes                              | Mixed radii and shadow styles               |
| Voice              | Every string in voice, canonical terms                   | A few generic strings                    | Filler copy                                 |
| Do, Don't          | All hold                                                 | One broken                               | Several broken                              |
| Constraints        | All met                                                  | One exceeded with reason                 | Exceeded silently                           |

For a build with no prior brief, write a rubric of 5-7 categories from the request before judging, then score against it. Iterate until no category sits at 0 and the thesis, signature and mode rows are at 2.

Distinctiveness re-check on the render, from `SKILL.md` section 4: similar prompt, category guess, skeleton, memory, content removed.

## 4. Litmus Lists

Persuade:

- Is the brand or product unmistakable in the first screen with the nav hidden?
- Does the first viewport fail when the image is removed? (It should.)
- Is there one visual anchor and one primary action?
- Can the page be understood from headlines alone?
- Does each section have one job?
- Does every card pass the card test?
- Does each motion improve hierarchy or atmosphere? Is non-user-triggered motion limited to one orchestrated moment?
- Is the hero sized to its content, with the next section peeking?
- Does the page still look finished with decorative shadows and effects removed?
- Would deleting 30% of the copy improve it?

Operate:

- Do headings, labels and numbers alone explain the screen?
- Is what needs attention visible without scrolling or hovering?
- Could any sentence run in an advertisement? (None should.)
- Can the main task be done by keyboard?
- Does color do jobs (region, state, selection, series) beyond one accent?
- Is there a signature move, and does it carry real data?
- With the product name covered, does it read as a product of its category, and as a distinct one?

Read:

- Is the measure under 80 characters at every width (65ch default; serif slightly longer)?
- Do headings alone give the outline?
- Do three screens read without a UI element pulling the eye?
- Are code, tables and figures inside their containers at 375px?

## 5. Worst-Case Fixture Catalog

Realistic values that break layouts. Use `example.com` and `.test` domains. Load them through the project's own fixtures, stories or seed data.

| Kind        | Values                                                                                                                                                                                                                    | What breaks                                                                         |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| Names       | `J`; a 60-character hyphenated name; a name with stacked diacritics; a CJK name with no spaces; an RTL name; a name starting with an emoji or a joined emoji sequence; leading, trailing and doubled spaces; missing name | Avatars from the first character, clipped accents, truncation, bidirectional layout |
| Identifiers | A 60+ character email with no break points; `a@b.test`; plus-addressing; a 200-character URL; a UUID; a long file name whose version and extension sit at the end; a 30-character compound word                           | Overflow, end truncation hiding the meaningful part                                 |
| Numbers     | 0; 1 (plural forms); 1284 (separator); 1000000 (compact form); -42.5; 0.1 + 0.2; 142% in a progress bar; null and `NaN`; a locale with comma decimals; a live change from 99 to 100                                       | "1 members", literal `NaN`, bars past their track, jitter without tabular figures   |
| Collections | 0 items; 1; exactly a page; a page + 1; 1000+; one item 10x the size of the rest; items with identical names; 12 tags on one row                                                                                          | Empty states, pagination edges, uneven grids, wrapping                              |
| Time        | Seconds ago; a future date; the epoch; a date that changes day across time zones; a duration of 1,284 hours; an item 340 days old                                                                                         | "0 seconds ago", relative time that should be absolute                              |
| Media       | Avatar URL that fails; a panorama; a very tall image; a transparent logo on the dark theme; an image that loads slowly                                                                                                    | Fallback size mismatch, squashed crops, invisible logos, layout shift               |
| States      | An error carrying a raw exception string; partial data; every status value at once; no permission; the current user inside a list; stale data                                                                             | Badge widths, leaked internals, missing variants                                    |
| Text length | Each slot at one word, at the average, and at 5x the average; a translation 40% longer                                                                                                                                    | Buttons, tabs, table headers, toasts                                                |
| Space       | 320px viewport; the component in a 280px column; 200% zoom; largest system text size; ultra-wide at 2560px                                                                                                                | Fixed widths, absolute positioning, unbounded line length                           |
| Environment | Slow network; offline; reduced motion; forced colors; a touch-only device; scrollbars always visible                                                                                                                      | Missing progress, motion-only cues, hover-only actions, overflow                    |

## 6. Mechanical Self-Checks

Run from the project root over the changed files. Each hit is a candidate to inspect; a hit can be a stated choice of the brief.

```text
rg -n 'background-clip:\s*text|bg-clip-text'                     # gradient text
rg -n 'border-(left|right|inline-start):\s*[3-9]px|border-l-[48]' # side stripe on a box
rg -n 'transition:\s*all|transition-all'                         # unnamed transitions
rg -n 'outline:\s*(none|0)|outline-none'                         # focus removal; needs a replacement
rg -n 'scale\(0\)|scale-0'                                       # entry from nothing
rg -n 'ease-in\b|cubic-bezier\(0\.4, ?0, ?1, ?1\)'               # ease-in on UI
rg -n 'bounce|elastic|back\.out'                                 # banned easing
rg -n 'text-transform:\s*uppercase|\buppercase\b'                # all-caps labels; each hit is a finding unless the brief asks for caps
rg -n 'z-index:\s*[0-9]{3,}|z-\[[0-9]+\]'                        # arbitrary z-index
rg -n '100vh|100svh|h-screen|min-h-screen'                       # a hero takes no height from the viewport; shells use dvh
rg -n 'user-scalable=no|maximum-scale=1'                         # zoom disabled
rg -n '#[0-9a-fA-F]{3,8}\b' -g '*.tsx' -g '*.jsx' -g '*.vue' -g '*.svelte' # raw hex in components
rg -n 'opacity:\s*0[;}]' -g '*.css'                              # hidden base state; check each has a visible fallback
rg -n -i 'lorem ipsum|john doe|jane doe|acme'                    # placeholder content
rg -n -i 'something went wrong|click here|learn more'            # vague copy
rg -n '<div[^>]*onClick|<span[^>]*onClick'                       # non-semantic controls
rg -n '<img(?![^>]*\b(width|aspect))' -P                         # images without dimensions
rg -n 'rounded-(xl|2xl|3xl)' -c                                  # one radius everywhere; compare counts
rg -n 'font-family' -g '*.css' | sort -u                         # more than two families
```

Also read the computed values in the browser: font family actually rendered (a failed load falls back silently), contrast of the composed colors, the real spacing between a heading and its neighbors.

## 7. Break-It Pass

Adversarial use of the running UI. Each line names an action and what must hold.

| Action                                                     | Must hold                                                                                          |
| ---------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| Double-click and triple-click every submit                 | One request; the button shows progress and keeps its width                                         |
| Click during a transition; toggle a control ten times fast | Final state matches the last input; nothing stuck half-way                                         |
| Resize the window with a menu, modal or tooltip open       | Overlay stays attached or closes; no orphaned layer                                                |
| Press Back mid-request; reload on every route              | State restores from the URL; no duplicate mutation                                                 |
| Tab through with a sticky header and an open drawer        | Focus visible, never under a bar, trapped only inside a modal                                      |
| Escape on every overlay                                    | Closes, focus returns to the trigger                                                               |
| Go offline, then submit                                    | A clear message, input kept, retry offered                                                         |
| Throttle to a slow connection                              | Progress appears after a short delay; skeletons match the final layout; no layout shift on arrival |
| Zoom to 200%; set the largest system text size             | Reflow without horizontal scroll or clipped text                                                   |
| Paste each fixture from section 5 into every field         | Layout intact, validation messages specific                                                        |
| Switch theme mid-flow                                      | No transition flash, every state legible on both grounds                                           |
| Turn on reduced motion                                     | Content visible at rest; opacity only; no loops                                                    |
| Use touch only                                             | Every hover-revealed action reachable; targets large enough                                        |
| Rotate a phone; open the on-screen keyboard                | Focused field visible; fixed bars respect safe areas                                               |

A layout-shift pass: record a load and each main interaction with the browser's performance tools; any shift not caused by the person's own action is a finding.

## 8. Report Formats

Line format, one finding per line, grouped by file, terse:

```text
src/ui/Queue.tsx:42  Major  centered hero + three equal cards  -> left-align, vary spans 7+5, keep one card for the failing build
src/ui/Queue.css:118 Blocker  outline: none on .row:focus       -> :focus-visible 2px accent ring, offset 2px
src/ui/Toolbar.tsx  pass
```

Table format for polish and motion reviews:

| Severity | Location      | Before                                     | After                        | Why                                      |
| -------- | ------------- | ------------------------------------------ | ---------------------------- | ---------------------------------------- |
| Major    | `Menu.css:31` | `transform-origin: center` on the dropdown | Origin at the trigger corner | The menu should grow from what opened it |
| Minor    | `Card.css:12` | Inner and outer radius both 12px           | Outer `calc(12px + 8px)`     | Nested corners must be concentric        |

Every report ends with:

- **Considered and rejected:** 1-5 candidate findings that were examined and dropped, each with the reason. It shows the review looked beyond what it reported.
- **Dispositions** when findings return to the author: fix now, defer with a reason, dismiss with a reason. Nothing is dropped silently.
- **Verdict:** `Block` while any Blocker remains, `Needs changes`, or `Approve`.
- **Evidence:** the screenshots reviewed (widths, themes, states), or the statement that none were possible and what was checked instead.

## 9. UX Laws And Heuristics

Apply when judging a design. Each law is stated as a testable rule.

| Principle                | Apply as                                                             |
| ------------------------ | -------------------------------------------------------------------- |
| Hick                     | Fewer choices per screen; default the common one                     |
| Miller                   | Chunk long lists and forms into groups of 5-9                        |
| Fitts                    | Large, near targets for frequent actions; extend hit areas           |
| Postel                   | Accept input liberally (spaces, case, formats), output strictly      |
| Proximity, common region | Group by distance and shared background                              |
| Peak-end                 | Polish the success state and the last step                           |
| Goal gradient            | Show progress toward completion: "Step 1 of 4" over "10 of 47 tasks" |
| Zeigarnik                | Show what is incomplete so it gets finished                          |
| Von Restorff             | Make the one important element distinct; only one                    |
| Serial position          | Key items first or last in a list                                    |
| Tesler                   | Move unavoidable complexity into the system                          |
| Aesthetic-usability      | Polish raises perceived usability; it does not excuse a broken flow  |
| Doherty                  | Respond under 400ms or show progress                                 |
| Jakob                    | Follow conventions users know from other products                    |
| Nielsen 1                | Visibility of system status: always show what is happening           |
| Nielsen 2                | Match the real world: use the user's words                           |
| Nielsen 3                | User control: undo, cancel, back out                                 |
| Nielsen 4                | Consistency: same thing, same look, same name                        |
| Nielsen 5                | Error prevention: constrain input, confirm irreversible actions      |
| Nielsen 6                | Recognition over recall: show options, do not make users remember    |
| Nielsen 7                | Flexibility: shortcuts for experts, defaults for novices             |
| Nielsen 8                | Minimalism: remove what does not serve the task                      |
| Nielsen 9                | Error recovery in plain language, with a fix                         |
| Nielsen 10               | Help in context, beside the task                                     |

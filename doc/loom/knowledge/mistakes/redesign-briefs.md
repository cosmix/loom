# Redesign Briefs

> Redesigns that tuned a broken mechanism or ignored an earlier implementation

## Fix plans that tune a broken mechanism instead of replacing it

**What happened:** The planner-hosted-review plan answered "pointers move erratically, stop suddenly, lack names" by tuning the existing pointer (20 Hz sampling, constant-speed glide, replay, name chip). The pointer is a text caret (`caretPositionFromPoint` → anchor + character offset, `web/src/plan/live/pointer-input.ts`), so it still snapped between characters and vanished over whitespace; the operator reported the same issues after the plan merged. The same plan kept colour assignment keyed on the person id and left two own-avatars in the header (`PresenceBar` plus `PersonMenu`).
**Why:** Grounding read the pointer pipeline's knobs but never asked what a sample represents, and no stage reproduced the complaint in a real two-person browser session before or after the change.
**Prevention:** For a UX complaint, the plan states the mechanism's model (what is sent, what is drawn) and checks it against the complaint before choosing fixes; acceptance includes a reproduction of the reported symptom in the real UI (two browser contexts for presence), failing at base.
**Fix:** Pointers rebuilt on position coordinates; colours hashed from the display name with a hue shift; the header shows you once.

## Pointer redesign briefed without the operator's earlier implementation

**What happened:** the shared-pointer redesign (block-relative coordinates, 8 Hz, curve playback) was briefed to a worker that built it from scratch over about an hour. The operator already had a working coordinate pointer implementation in a sibling project, which the brief never mentioned.
**Why:** the main agent briefed from this repository's code alone and did not ask whether a reference implementation existed elsewhere.
**Prevention:** before briefing a redesign of a common feature (live pointers, presence, editors), ask the operator once whether a prior implementation exists in another project, and point the worker at it to port and correct rather than invent.
**Fix:** none in the tree; the redesign was kept.

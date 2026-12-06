import { createStore } from "jotai";
import type { Atom } from "jotai";
import { Provider } from "jotai/react";
import { INTERNAL_getBuildingBlocksRev4, INTERNAL_KEY_atomStateMap } from "jotai/vanilla/internals";
import { useState } from "react";
import type { JSX } from "react";

import { pageHref, summaryKey } from "@/plan/api/page-key";
import type { ConceptPage, Mark, Sentence } from "@/plan/api/schema-concept";
import type { DocView } from "@/plan/api/schema-files";
import { conceptPageAtom } from "@/plan/concept/page-state";
import { docLoadable } from "@/plan/concept/passage-doc";
import { ReadingColumn } from "@/plan/concept/reading-column";
import type { OpenRun } from "@/plan/concept/types";
import { openRunsAtom } from "@/plan/concept/view-state";
import type { PlannerHelpScene } from "@/plan/help/pinned-scene";
import { createSampleStore, samplePath } from "@/plan/help/sample";
import { SceneRouter } from "@/plan/help/scene-router";

const SOURCE_TEXT =
  "## Saved places\n\nSave a place from the map to find it again on your next visit.";

interface Source {
  path: string;
  anchor: string;
}

/** The passage the scene's sentences rest on, under the docs root in force when it mounts. */
function sampleSource(): Source {
  return { path: samplePath("product/map-view.md"), anchor: "saved-places" };
}

function currentMark(source: Source): Mark {
  return {
    doc: {
      id: summaryKey("help", "product", "map-view"),
      title: "Map view",
      path: source.path,
      page: summaryKey("help", "product", "map-view"),
    },
    colour: 1,
    out_of_date: null,
  };
}

function outdatedMark(): Mark {
  return {
    doc: {
      id: summaryKey("help", "product", "offline-access"),
      title: "Offline access",
      path: samplePath("product/offline-access.md"),
      page: summaryKey("help", "product", "offline-access"),
    },
    colour: 2,
    out_of_date: { reason: "rebuilding", detail: null },
  };
}

function summarySentence(source: Source): Sentence {
  const outdated = outdatedMark();
  return {
    id: "help-summary",
    text: "People can **save places** and keep their maps available offline.",
    marks: [currentMark(source), outdated],
    citations: [
      { kind: "source", ...source },
      { kind: "source", path: outdated.doc.path, anchor: "offline-maps" },
    ],
    rests_on: [source],
    plans: [],
  };
}

// Opened in place of its text, so the page shows a cap, the source chip and the excerpt.
function openSentence(source: Source): Sentence {
  return {
    id: "help-saved-places",
    text: "Saved places stay on the map for the next visit.",
    marks: [currentMark(source)],
    citations: [{ kind: "source", ...source }],
    rests_on: [source],
    plans: [],
  };
}

function sourceDoc(source: Source): DocView {
  return {
    feature: "atlas",
    misplaced: false,
    path: source.path,
    title: "Map view",
    text: SOURCE_TEXT,
    hash: "help-map-view",
    kind: "section",
    editable: false,
    lock: null,
    sections: [
      { level: 2, title: "Saved places", anchor: source.anchor, start_line: 1, end_line: 3 },
    ],
    plan: null,
    last_change: null,
    too_large: false,
    truncated: false,
    size: SOURCE_TEXT.length,
  };
}

function samplePage(key: string, path: string, sentences: Sentence[]): ConceptPage {
  return {
    feature: "help",
    key,
    title: "Map view",
    path,
    file_hash: "help-map-view",
    colour: 1,
    state: { state: "current", out_of_date: null },
    plan_state: null,
    last_pressure: null,
    key_chips: [],
    // One paragraph per sentence: sentences that rest on one passage merge into a fragment only
    // inside a paragraph, and the scene shows a closed sentence above an opened one.
    blocks: sentences.map((sentence) => ({ kind: "paragraph", sentences: [sentence] })),
    unlisted: [],
    implements: null,
    implemented_by: [],
    empty: null,
    building: null,
    estimate: null,
  };
}

/** Everything the scene shows, built when it mounts so its paths follow the docs root. */
function readingFixture() {
  const source = sampleSource();
  const open = openSentence(source);
  const page = samplePage(summaryKey("help", "product", "reading"), source.path, [
    summarySentence(source),
    open,
  ]);
  const run: OpenRun = { level: 1, sentenceId: open.id, restsOn: [source], parent: null };
  return { source, page, run, doc: sourceDoc(source) };
}

type ReadingFixture = ReturnType<typeof readingFixture>;

// docViewAtom is a read-only derived atom that fetches when read, so no public setter can
// preload it; seed this store's cache directly. The seed reaches the reader because
// concept/passage-doc.ts memoizes one loadable atom per path and the scene seeds that same
// atom (`docLoadable`). This cache shape is tied to the pinned Jotai
// 3.0.2 internal API: revisit on any Jotai major upgrade, or
// when docViewAtom exposes a writable seed or Jotai a public one. openRunsAtom is seeded the
// same way, because its setter would write sessionStorage on every mount of the dialog.
function seedSample<Value>(
  store: ReturnType<typeof createStore>,
  target: Atom<Value>,
  value: Value,
): void {
  const states = INTERNAL_getBuildingBlocksRev4(store)[INTERNAL_KEY_atomStateMap];
  states.set(target, { d: new Map(), p: new Set(), n: 1, v: value });
}

function sampleStore({ page, run, source, doc }: ReadingFixture): ReturnType<typeof createStore> {
  const store = createSampleStore();
  store.set(conceptPageAtom(page.key), { page, previous: null, error: null });
  seedSample(store, openRunsAtom(page.key), [run]);
  seedSample(store, docLoadable(source.path), { state: "hasData", data: doc });
  return store;
}

export function ReadingScene(): JSX.Element {
  const [fixture] = useState(readingFixture);
  const [store] = useState(() => sampleStore(fixture));
  const { page } = fixture;
  return (
    <Provider store={store}>
      <SceneRouter initialEntries={[pageHref(page.key)]}>
        {/* The column's own text sits at the stage edge in production, where the page pads it. */}
        <div data-loom-plan inert style={{ maxWidth: 640, padding: "14px 16px" }}>
          <ReadingColumn pageKey={page.key} page={page} />
        </div>
      </SceneRouter>
    </Provider>
  );
}

export const READING_SCENES: readonly PlannerHelpScene[] = [
  {
    title: "A sentence, its marks and its source",
    Scene: ReadingScene,
    notes: [
      {
        target: '.concept-sentence[data-sentence-id="help-summary"]',
        text: "A sentence that opens. Hover shows its document's colour; click or press Enter.",
      },
      {
        target: ".concept-marks",
        text: "Which document the sentence draws on. A dashed mark is being rebuilt.",
      },
      {
        target: '.concept-run-cap[data-side="start"]',
        text: "Fold back to the sentence you opened. Esc folds one level, Shift+Esc all.",
      },
      {
        target: ".concept-passage-chip",
        text: "The source passage, with its file and heading. It opens the full source, and Summary brings you back.",
      },
    ],
  },
];

// Verified against marks.tsx, sentence.tsx and column-focus.ts in plan/concept.
export const READING_TIPS: readonly string[] = [
  "A dashed mark can mean that a source changed, a rebuild is running, approval is pending, or a build cannot finish.",
  "Selecting text in a summary sentence leaves its detail closed so you can use the selection in chat.",
  "The Sources line above a summary names each document it draws on by number and title, and says changed beside one that changed since you looked.",
];

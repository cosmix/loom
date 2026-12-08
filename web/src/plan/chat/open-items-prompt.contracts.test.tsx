import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it } from "vitest";

import hello from "@/plan/api/fixtures/hello.json";
import traceFixture from "@/plan/api/fixtures/trace.json";
import { checklistViewSchema } from "@/plan/api/schema";
import { traceViewSchema } from "@/plan/api/schema-trace";
import { featureRolesAtom, roleFeatureAtom } from "@/plan/members/role-atoms";
import { openQuestionsAtom } from "@/plan/review/live";
import { planSocketAtom, projectAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { traceAtom } from "@/plan/trace/state";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { focusComposerAtom } from "./composer-hooks";
import { ContextPrompts } from "./context-prompts";
import { draftAtom } from "./drafts";
import { snapshotAtom } from "./model";
import { storeFor } from "./panel-test-kit";
import RoomContent from "./room-content";
import { roomLobbyAtom } from "./room-panel-state";
import { screenAtom } from "./screen";
import { viewedDocumentAtom, type ViewedKind } from "./viewed-document";

afterEach(cleanup);

const SECTION = "doc/product/alpha/section_01.md";
const PLAN = "doc/plans/alpha/PLAN-alpha.md";
const VISION = "doc/product/alpha/index.md";
const SECTION_PILL = "Address all open items in this section";
const PLAN_PILL = "Address all open items in this plan";

type Store = ReturnType<typeof createStore>;

function view(store: Store, kind: ViewedKind, path: string) {
  store.set(viewedDocumentAtom, { kind, path, name: "page" });
}

function mount(kind: ViewedKind, path: string, open: Record<string, number>) {
  const store = createStore();
  view(store, kind, path);
  store.set(snapshotAtom, { session: null, turns: [], queue: [], previous: null });
  store.set(openQuestionsAtom, open);
  render(
    <Provider store={store}>
      <ContextPrompts />
    </Provider>,
  );
  return store;
}

/** The alpha trace holding one document, copied from the fixture, with its counts set. */
function setTrace(store: Store, path: string, myCalls: number, openQuestions: number) {
  const trace = traceViewSchema.parse(traceFixture);
  const [first] = trace.documents;
  if (!first) throw new Error("trace fixture has no document");
  const document = { ...first, path, my_calls: myCalls, open_questions: openQuestions };
  act(() =>
    store.set(traceAtom("alpha"), { trace: { ...trace, documents: [document] }, error: null }),
  );
}

const buttons = () =>
  within(screen.getByRole("list", { name: "Suggested prompts" }))
    .getAllByRole("button")
    .map((button) => button.textContent);

it("the open-items pill leads a section's prompts while it has open questions", () => {
  const store = mount("section", SECTION, { [SECTION]: 2 });
  expect(buttons()[0]).toBe(SECTION_PILL);
  expect(buttons()).toContain("What does this section decide?");
  fireEvent.click(screen.getByRole("button", { name: SECTION_PILL }));
  expect(store.get(draftAtom).text).toBe(SECTION_PILL);
  expect(store.get(focusComposerAtom)).toBe(true);
  cleanup();

  mount("plan", PLAN, { [PLAN]: 1 });
  expect(buttons()[0]).toBe(PLAN_PILL);
});

it("the open-items pill counts My calls and is absent when nothing is open", () => {
  const store = mount("section", SECTION, {});
  setTrace(store, SECTION, 1, 0);
  expect(buttons()[0]).toBe(SECTION_PILL);

  setTrace(store, SECTION, 0, 0);
  expect(buttons()).not.toContain(SECTION_PILL);
  expect(buttons()[0]).toBe("What does this section decide?");
  cleanup();

  mount("vision", VISION, { [VISION]: 2 });
  const listed = screen.queryAllByRole("button").map((button) => button.textContent ?? "");
  expect(listed.some((text) => text.startsWith("Address all open items"))).toBe(false);
});

/** The hosted store of rooms-composer.test.tsx, on feature alpha, in the new-chat view. */
function hostedNewChat() {
  const store = storeFor();
  const server = store.get(serverInfoAtom);
  if (!server) throw new Error("Missing test server info");
  store.set(serverInfoAtom, {
    ...server,
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  const dana = { id: "dana", display_name: "Dana", email: "dana@example.test" };
  store.set(youAtom, { public_id: dana.id, name: dana.display_name, person: dana });
  store.set(roleFeatureAtom, "alpha");
  store.set(featureRolesAtom, new Map([["alpha", "editor"]]));
  const [checklist] = hello.checklists.map((item) => checklistViewSchema.parse(item));
  if (!checklist) throw new Error("hello fixture has no checklist");
  store.set(projectAtom, {
    checklists: [{ ...checklist, feature: "alpha" }],
    standalone: [],
    moves: [],
  });
  store.set(screenAtom, { feature: "alpha", plan: null });
  store.set(roomLobbyAtom, "new");
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  return { store, fake };
}

it("a hosted feature's new-chat view leads with the open-items pill and fills the room's box", async () => {
  const { store, fake } = hostedNewChat();
  view(store, "section", SECTION);
  store.set(openQuestionsAtom, { [SECTION]: 2 });
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/alpha"]}>
        <RoomContent feature="alpha" />
      </MemoryRouter>
    </Provider>,
  );
  const box = await screen.findByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  expect(buttons()[0]).toBe(SECTION_PILL);
  const before = fake.sent.length;
  fireEvent.click(screen.getByRole("button", { name: SECTION_PILL }));
  await waitFor(() => expect(box.value).toBe(SECTION_PILL));
  await waitFor(() => expect(document.activeElement).toBe(box));
  const sent = fake.sent.slice(before);
  expect(sent.filter((message) => message.type === "chat")).toEqual([]);
});

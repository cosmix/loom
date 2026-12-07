import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider, createStore } from "jotai";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import overviewFixture from "@/plan/api/fixtures/concept-overview.json";
import summaryFixture from "@/plan/api/fixtures/concept-summary.json";
import { conceptPageSchema, type ConceptPage } from "@/plan/api/schema-concept";
import { pressureWhen } from "@/plan/files/pressure-words";

import { useBuiltChips } from "./built-marker";
import { hashesAtom } from "./live";

vi.mock("@/plan/diff/diff-view", () => ({
  DiffView: ({ before }: { before: string | null }) => (
    <div role="group" aria-label="Loaded diff">
      {before}
    </div>
  ),
}));

const sectionPage = conceptPageSchema.parse(summaryFixture);
const section = sectionPage.path!;
const builtUrl = "/api/built?section=product%2Fdemo%2Fsection_01.md";
const changedAfter = {
  kind: "changed_after",
  slug: "feat-review",
  built: "2026-10-17",
  base_commit: "base",
};
const WHY = "What this means";
/** The build date as the statement reads it, in the test machine's locale. */
const STATEMENT = `Changed since feat-review was built on ${pressureWhen("2026-10-17", new Date(2026, 11, 7))}`;
let notes: unknown[];
let builtStatus: number;
let builtCalls: number;
let asked: string[];
let gate: Promise<void> | null;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"], now: new Date(2026, 11, 7) });
  notes = [changedAfter];
  builtStatus = 200;
  builtCalls = 0;
  asked = [];
  gate = null;
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: string) => {
      asked.push(input);
      if (input.startsWith("/api/at-commit")) {
        return new Response(
          JSON.stringify({ path: section, text: "The section before the build." }),
        );
      }
      if (input !== builtUrl) return new Response("{}", { status: 404 });
      builtCalls += 1;
      if (builtCalls > 1) await gate;
      if (builtStatus !== 200) {
        return new Response(JSON.stringify({ error: "git", message: "git log failed" }), {
          status: builtStatus,
        });
      }
      return new Response(JSON.stringify({ notes }));
    }),
  );
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

/** The heading's status list, holding the notes as it does on a summary page. */
function Status({ page }: { page: ConceptPage }) {
  const chips = useBuiltChips(page);
  return (
    <ul aria-label="Status">
      {chips.map((chip) => (
        <li key={chip.key}>{chip.control}</li>
      ))}
    </ul>
  );
}

function mount(page: ConceptPage = sectionPage) {
  const store = createStore();
  store.set(hashesAtom, { head: "c1", docs: { [section]: "one" } });
  const view = render(
    <Provider store={store}>
      <Status page={page} />
    </Provider>,
  );
  return { store, ...view };
}

/** The statement's line: the words and, inside it, the explanation button (which has no text). */
const isStatement = (_: string, node: Element | null) =>
  node?.classList.contains("status-note__words") === true && node.textContent === STATEMENT;

const statement = () => screen.findByText(isStatement);

async function openWhy() {
  await statement();
  fireEvent.click(screen.getByRole("button", { name: WHY }));
  return screen.findByRole("dialog", { name: WHY });
}

it("says which plan the section changed after and when that plan was built", async () => {
  mount();

  const note = await screen.findByRole("note");

  expect(within(note).getByText(isStatement)).toBeTruthy();
  expect(note.getAttribute("data-tone")).toBe("warning");
  // A glyph leads the words, so the state does not rest on its colour.
  expect(note.querySelector('[aria-hidden="true"] svg')).not.toBeNull();
});

it("the explanation opens on a press and holds every fact the old tooltip held", async () => {
  mount();

  const dialog = await openWhy();

  const text = dialog.textContent ?? "";
  expect(text).toMatch(
    /Running loom run again on a done plan regenerates its review and moves the build date later/,
  );
  expect(text).toMatch(/A done plan without a review never shows this note/);
});

it("the explanation says what the state means for the reader before the rule behind it", async () => {
  mount();

  const text = (await openWhy()).textContent ?? "";

  const meaning = text.indexOf("may no longer match what the section says");
  const rule = text.indexOf("Running loom run again");
  expect(meaning).toBeGreaterThan(-1);
  expect(rule).toBeGreaterThan(meaning);
  expect(text).toContain("a change that should reach the code goes into a new plan");
});

it("the explanation opens from the keyboard and Escape returns focus to its button", async () => {
  mount();
  await statement();
  const button = screen.getByRole("button", { name: WHY });
  button.focus();
  expect(document.activeElement).toBe(button);

  // Enter and Space on a native button arrive as a click.
  button.click();
  const dialog = await screen.findByRole("dialog", { name: WHY });
  fireEvent.keyDown(dialog, { key: "Escape" });

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(document.activeElement).toBe(button);
});

it("the note has no button but What this means, and the explanation points to See what changed", async () => {
  mount();
  await statement();
  const note = screen.getByRole("note");

  expect(
    within(note)
      .getAllByRole("button")
      .map((button) => button.getAttribute("aria-label")),
  ).toEqual([WHY]);
  expect(within(note).queryByRole("link")).toBeNull();
  fireEvent.click(within(note).getByRole("button", { name: WHY }));
  const dialog = await screen.findByRole("dialog", { name: WHY });

  expect(dialog.textContent).toContain(
    "See what changed, above, compares the section as it is now with its text at the last commit before the build date.",
  );
  expect(asked.some((url) => url.startsWith("/api/at-commit"))).toBe(false);
});

it("a build with no earlier commit says in the explanation that See what changed has nothing to compare", async () => {
  notes = [{ ...changedAfter, base_commit: null }];
  mount();

  const dialog = await openWhy();

  expect(dialog.textContent).toContain(
    "No commit was made before the build date, so See what changed has nothing to compare for this plan.",
  );
  expect(dialog.textContent).not.toContain("compares the section as it is now");
});

it("a done plan without a review, for which the server sends no note, draws nothing", async () => {
  notes = [];
  mount();
  await waitFor(() => expect(builtCalls).toBe(1));
  await act(async () => {});

  expect(screen.queryByRole("note")).toBeNull();
  expect(screen.queryByRole("button")).toBeNull();
  expect(screen.getByRole("list", { name: "Status" }).childElementCount).toBe(0);
});

it("says nothing by hover on the words; the button's tooltip only names it", async () => {
  const { container } = mount();
  const words = await statement();

  fireEvent.pointerMove(words);
  fireEvent.mouseEnter(words);
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(screen.queryByRole("tooltip")).toBeNull();

  fireEvent.focus(screen.getByRole("button", { name: WHY }));
  expect((await screen.findByRole("tooltip")).textContent).toBe(WHY);
  expect(container.querySelectorAll("[title]")).toHaveLength(0);
  expect(container.querySelectorAll("[tabindex]:not(button, a)")).toHaveLength(0);
});

it("a running plan gets a note that changes here do not reach it, with nothing to compare", async () => {
  notes = [{ kind: "running", slug: "feat-running" }];
  mount();

  const note = await screen.findByRole("note");

  expect(note.textContent).toContain("feat-running is running; changes here do not reach it");
  expect(within(note).queryByRole("button", { name: "Compare" })).toBeNull();
  expect(within(note).queryByRole("link")).toBeNull();
  fireEvent.click(within(note).getByRole("button", { name: WHY }));
  const dialog = await screen.findByRole("dialog", { name: WHY });
  expect(dialog.textContent).toContain("A running plan has no recorded start");
});

it("one note per plan, in the order the server names them", async () => {
  notes = [changedAfter, { ...changedAfter, slug: "feat-second" }, { kind: "running", slug: "c" }];
  mount();
  await statement();

  const texts = screen.getAllByRole("note").map((note) => note.textContent ?? "");

  expect(texts).toHaveLength(3);
  expect(texts[0]).toContain("feat-review");
  expect(texts[1]).toContain("feat-second");
  expect(texts[2]).toContain("c is running");
});

it("a failed answer says so in a note and Retry asks again", async () => {
  builtStatus = 500;
  mount();
  const note = await screen.findByRole("note");
  expect(note.getAttribute("data-tone")).toBe("danger");
  expect(note.textContent).toContain("Changes since the builds could not be checked");
  expect(note.textContent).toContain("git log failed");

  builtStatus = 200;
  fireEvent.click(within(note).getByRole("button", { name: "Retry" }));

  await statement();
  expect(builtCalls).toBe(2);
});

it("a page that is not a product section asks for no build notes", async () => {
  mount(conceptPageSchema.parse(overviewFixture));
  await act(async () => {});

  expect(builtCalls).toBe(0);
  expect(screen.queryByRole("note")).toBeNull();
});

it("a hashes change keeps the note on show while the refetch is pending", async () => {
  const { store } = mount();
  await statement();
  let release: () => void = () => {};
  gate = new Promise<void>((resolve) => (release = resolve));

  act(() => store.set(hashesAtom, { head: "c1", docs: { [section]: "two" } }));

  await waitFor(() => expect(builtCalls).toBe(2));
  expect(screen.getAllByRole("note")).toHaveLength(1);
  expect(screen.queryByRole("status")).toBeNull();
  await act(async () => release());
  expect(screen.getAllByRole("note")).toHaveLength(1);
});

const PLAN = "doc/plans/feat-review/IN_PROGRESS-PLAN-feat-review.md";

it("asks again when a plan document changes, since a note reads the plans and their reviews", async () => {
  const { store } = mount();
  await statement();

  act(() => store.set(hashesAtom, { head: "c1", docs: { [section]: "one", [PLAN]: "started" } }));

  await waitFor(() => expect(builtCalls).toBe(2));
  act(() => store.set(hashesAtom, { head: "c1", docs: { [section]: "one", [PLAN]: "edited" } }));
  await waitFor(() => expect(builtCalls).toBe(3));
});

it("does not ask again for a hashes answer that says what the last one did", async () => {
  const { store } = mount();
  await statement();

  act(() => store.set(hashesAtom, { head: "c1", docs: { [section]: "one" } }));
  await act(async () => {});

  expect(builtCalls).toBe(1);
});

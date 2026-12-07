import { readFileSync } from "node:fs";
import { join } from "node:path";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { useState, type ReactNode } from "react";
import { afterEach, expect, it, vi } from "vitest";

import { NARROW_HELP, PlannerHelpDialog } from "@/plan/help/help-dialog";
import { readingFaceAtom, readingSizeAtom } from "@/plan/settings/preferences";

vi.mock("@/plan/help/topics", async () => {
  const { BookOpenIcon, CompassIcon, KeyboardIcon } = await import("lucide-react");
  return {
    PLANNER_HELP_TOPICS: [
      {
        id: "around",
        label: "Getting around",
        description: "Planner navigation",
        Icon: CompassIcon,
        intro: "Find your way through the planner.",
        scenes: [
          {
            title: "The planner header",
            notes: [],
            scale: 0.74,
            Scene: () => (
              <div>
                Header preview
                <textarea aria-label="Example text" />
              </div>
            ),
          },
        ],
        tips: ["Your work is saved as you go."],
      },
      {
        id: "reading",
        label: "Reading summaries",
        description: "Passage guide",
        Icon: BookOpenIcon,
        intro: "Follow excerpts back to the source.",
        scenes: [],
        Body: () => <p>Reading details</p>,
      },
      {
        id: "keys",
        label: "Shortcuts",
        description: "Keyboard guide",
        Icon: KeyboardIcon,
        intro: "Keys for the planner.",
        scenes: [],
        Body: () => <p>Key details</p>,
      },
    ],
  };
});

vi.mock("@/plan/help/pinned-scene", () => ({
  PinnedScene: ({ title, children }: { title: string; children: ReactNode }) => (
    <section>
      <h3>Scene: {title}</h3>
      {children}
    </section>
  ),
}));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function show(onOpenChange = vi.fn()) {
  render(<PlannerHelpDialog open onOpenChange={onOpenChange} />);
  return {
    onOpenChange,
    search: screen.getByRole<HTMLInputElement>("searchbox", { name: "Search help" }),
  };
}

function topicNav() {
  return within(screen.getByRole("navigation", { name: "Help topics" }));
}

function row(name: RegExp) {
  return topicNav().getByRole("button", { name });
}

function current() {
  return topicNav()
    .getAllByRole("button")
    .filter((button) => button.getAttribute("aria-current") === "page")
    .map((button) => button.textContent);
}

function sheet(name: string) {
  return readFileSync(join(import.meta.dirname, name), "utf8");
}

/** The declarations of the first rule whose selector is exactly `selector`. */
function rule(css: string, selector: string) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return css.match(new RegExp(`(?:^|\\n)${escaped}\\s*\\{([^}]*)\\}`))?.[1] ?? "";
}

function HelpLauncher() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Open help
      </button>
      <PlannerHelpDialog open={open} onOpenChange={setOpen} />
    </>
  );
}

it("renders the dialog title, first topic, scene, tips and its place in the guide", () => {
  show();

  expect(screen.getByRole("dialog", { name: "Help" })).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Getting around" })).toBeTruthy();
  expect(screen.getByText("Topic 1 of 3")).toBeTruthy();
  expect(screen.getByText("Find your way through the planner.")).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Scene: The planner header" })).toBeTruthy();
  expect(screen.getByText("Header preview")).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Good to know" })).toBeTruthy();
  expect(screen.getByText("Your work is saved as you go.")).toBeTruthy();
  expect(screen.getByText("?").tagName).toBe("KBD");
  expect(screen.getByText("Esc").tagName).toBe("KBD");
  expect(screen.getByText(/opens this guide/)).toBeTruthy();
  expect(screen.getByPlaceholderText("Search help")).toBeTruthy();
});

it("applies reading preferences and the wide layout to the portalled dialog content", () => {
  const store = createStore();
  store.set(readingFaceAtom, "literata");
  store.set(readingSizeAtom, 21);

  render(
    <Provider store={store}>
      <PlannerHelpDialog open onOpenChange={vi.fn()} />
    </Provider>,
  );

  const dialog = screen.getByRole("dialog", { name: "Help" });
  expect(dialog.hasAttribute("data-loom-plan")).toBe(true);
  expect(dialog.getAttribute("data-reading-face")).toBe("literata");
  expect(dialog.getAttribute("data-reading-size")).toBe("21");
  expect(dialog.getAttribute("data-layout")).toBe("wide");
});

it("switches topics through the rail and marks only the current topic", () => {
  show();
  expect(current()).toEqual(["Getting around"]);

  fireEvent.click(row(/Reading summaries/));

  expect(screen.getByRole("heading", { name: "Reading summaries" })).toBeTruthy();
  expect(screen.getByText("Topic 2 of 3")).toBeTruthy();
  expect(screen.getByText("Follow excerpts back to the source.")).toBeTruthy();
  expect(screen.getByText("Reading details")).toBeTruthy();
  expect(current()).toEqual(["Reading summaries"]);
  expect(screen.queryByText("Header preview")).toBeNull();
});

it("draws a rail row as its label alone, with the description as its hover text", () => {
  show();
  const reading = row(/Reading summaries/);

  expect(reading.textContent).toBe("Reading summaries");
  expect(reading.getAttribute("title")).toBe("Passage guide");
  expect(topicNav().queryByText("Passage guide")).toBeNull();
});

it("keeps the rail rows to one Tab stop, the current topic's", () => {
  show();
  const stops = () =>
    topicNav()
      .getAllByRole("button")
      .filter((button) => button.tabIndex === 0)
      .map((button) => button.textContent);
  expect(stops()).toEqual(["Getting around"]);

  fireEvent.click(row(/Shortcuts/));

  expect(stops()).toEqual(["Shortcuts"]);
});

it("moves through the topics with the arrow keys, Home and End, wrapping at the ends", () => {
  show();
  const press = (key: string) => fireEvent.keyDown(document.activeElement!, { key });
  row(/Getting around/).focus();

  press("ArrowDown");
  expect(document.activeElement).toBe(row(/Reading summaries/));
  expect(current()).toEqual(["Reading summaries"]);
  expect(screen.getByRole("heading", { name: "Reading summaries" })).toBeTruthy();

  press("End");
  expect(document.activeElement).toBe(row(/Shortcuts/));
  expect(current()).toEqual(["Shortcuts"]);

  press("ArrowDown");
  expect(document.activeElement).toBe(row(/Getting around/));
  expect(current()).toEqual(["Getting around"]);

  press("ArrowUp");
  expect(document.activeElement).toBe(row(/Shortcuts/));

  press("Home");
  expect(document.activeElement).toBe(row(/Getting around/));
  expect(screen.getByRole("heading", { name: "Getting around" })).toBeTruthy();
});

it("leaves an arrow key pressed with a modifier to the browser", () => {
  show();
  const first = row(/Getting around/);
  first.focus();

  fireEvent.keyDown(first, { key: "ArrowDown", altKey: true });

  expect(document.activeElement).toBe(first);
  expect(current()).toEqual(["Getting around"]);
});

it.each(["rEaDiNg", "PASSAGE GUIDE", "excerpts"])(
  "matches labels, descriptions and intros case-insensitively: %s",
  (query) => {
    const { search } = show();

    fireEvent.change(search, { target: { value: query } });

    expect(topicNav().getAllByRole("button")).toHaveLength(1);
    expect(current()).toEqual(["Reading summaries"]);
    expect(row(/Reading summaries/).tabIndex).toBe(0);
    expect(screen.getByRole("heading", { name: "Reading summaries" })).toBeTruthy();
    expect(screen.getByText("Topic 2 of 3")).toBeTruthy();
  },
);

it("shows the empty state and restores topics with Clear search", () => {
  const { search } = show();

  fireEvent.change(search, { target: { value: "nothing matches" } });

  expect(topicNav().queryAllByRole("button")).toHaveLength(0);
  expect(screen.getByRole("status").textContent).toBe("No topics match your search.");
  expect(screen.queryByRole("article")).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Clear search" }));

  expect(search.value).toBe("");
  expect(topicNav().getAllByRole("button")).toHaveLength(3);
  expect(screen.getByRole("heading", { name: "Getting around" })).toBeTruthy();
});

it("focuses search with / outside text fields", () => {
  const { search } = show();
  const button = row(/Getting around/);
  button.focus();

  fireEvent.keyDown(button, { key: "/" });

  expect(document.activeElement).toBe(search);
});

it("leaves / available to a text field", () => {
  const { search } = show();
  const field = screen.getByRole("textbox", { name: "Example text" });
  field.focus();

  fireEvent.keyDown(field, { key: "/" });

  expect(document.activeElement).toBe(field);
  expect(document.activeElement).not.toBe(search);
});

it("steps from the search down to the matching rows, and opens the first match on Enter", () => {
  const { search } = show();
  search.focus();
  fireEvent.change(search, { target: { value: "guide" } });
  expect(current()).toEqual(["Reading summaries"]);

  fireEvent.keyDown(search, { key: "ArrowDown" });
  expect(document.activeElement).toBe(row(/Reading summaries/));

  fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });
  expect(document.activeElement).toBe(row(/Shortcuts/));
  expect(current()).toEqual(["Shortcuts"]);

  search.focus();
  fireEvent.change(search, { target: { value: "keyboard" } });
  fireEvent.keyDown(search, { key: "Enter" });
  expect(screen.getByRole("heading", { name: "Shortcuts" })).toBeTruthy();
  expect(search.value).toBe("keyboard");
});

it("clears a focused search on Escape before closing the dialog", () => {
  const { search, onOpenChange } = show();
  search.focus();
  fireEvent.change(search, { target: { value: "missing" } });

  fireEvent.keyDown(search, { key: "Escape" });

  expect(search.value).toBe("");
  expect(onOpenChange).not.toHaveBeenCalled();
  expect(screen.getByRole("dialog", { name: "Help" })).toBeTruthy();

  fireEvent.keyDown(search, { key: "Escape" });

  expect(onOpenChange).toHaveBeenCalledWith(false);
});

it("moves with next and previous cards and hides unavailable ends", () => {
  show();
  expect(screen.queryByRole("button", { name: /^Previous topic:/ })).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Next topic: Reading summaries" }));
  fireEvent.click(screen.getByRole("button", { name: "Next topic: Shortcuts" }));

  expect(screen.getByRole("heading", { name: "Shortcuts" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Next topic:/ })).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Previous topic: Reading summaries" }));

  expect(screen.getByRole("heading", { name: "Reading summaries" })).toBeTruthy();
  expect(current()).toEqual(["Reading summaries"]);
});

it("lets the pager leave the current search results", () => {
  const { search } = show();
  fireEvent.change(search, { target: { value: "planner navigation" } });

  fireEvent.click(screen.getByRole("button", { name: "Next topic: Reading summaries" }));

  expect(search.value).toBe("");
  expect(screen.getByText("Topic 2 of 3")).toBeTruthy();
  expect(topicNav().getAllByRole("button")).toHaveLength(3);
});

it("resets article scrolling when selecting another topic", () => {
  show();
  const article = screen.getByRole("article");
  article.scrollTop = 180;

  fireEvent.click(row(/Reading summaries/));

  expect(article.scrollTop).toBe(0);
});

it("titles the rail with the word Help alone, no wordmark", () => {
  show();
  const rail = screen.getByRole("dialog", { name: "Help" }).querySelector("aside");

  const title = within(rail as HTMLElement).getByRole("heading", { name: "Help" });

  expect(title.textContent).toBe("Help");
  // The search glyph is the header's only drawing: none stands in or beside the title.
  expect(rail?.querySelector("header > svg, header > img, header h2 svg")).toBeNull();
  expect(within(rail as HTMLElement).queryByRole("img", { name: "loom" })).toBeNull();
});

it("starts focus on the current topic's row and returns it to the opener", async () => {
  render(<HelpLauncher />);
  const opener = screen.getByRole("button", { name: "Open help" });
  opener.focus();
  fireEvent.click(opener);

  await waitFor(() => expect(document.activeElement).toBe(row(/Getting around/)));

  fireEvent.click(screen.getByRole("button", { name: "Close" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(opener));
});

// ── The narrow dialog: the topic list, and a topic opened over it ────────────

function narrow() {
  vi.spyOn(window, "matchMedia").mockImplementation((query) => ({
    matches: query === NARROW_HELP,
    media: query,
    onchange: null,
    addListener() {},
    removeListener() {},
    addEventListener() {},
    removeEventListener() {},
    dispatchEvent: () => true,
  }));
}

const back = () => screen.getByRole("button", { name: "All topics" });

it("opens a narrow dialog on the topic list alone, each row with its description", () => {
  narrow();
  show();

  expect(screen.getByRole("dialog", { name: "Help" }).getAttribute("data-layout")).toBe("narrow");
  expect(topicNav().getAllByRole("button")).toHaveLength(3);
  expect(topicNav().getByText("Passage guide")).toBeTruthy();
  expect(row(/Reading summaries/).hasAttribute("title")).toBe(false);
  expect(current()).toEqual([]);
  expect(screen.queryByRole("article")).toBeNull();
  expect(screen.queryByRole("button", { name: "All topics" })).toBeNull();
});

it("opens a topic over the list in a narrow dialog and focuses its article", () => {
  narrow();
  show();

  fireEvent.click(row(/Reading summaries/));

  const article = screen.getByRole("article", { name: "Reading summaries" });
  expect(document.activeElement).toBe(article);
  expect(screen.getByText("Topic 2 of 3")).toBeTruthy();
  expect(screen.queryByRole("navigation", { name: "Help topics" })).toBeNull();
  expect(screen.queryByRole("searchbox")).toBeNull();
  expect(back()).toBeTruthy();
});

it("goes back to the list with focus on the row of the topic just left", () => {
  narrow();
  show();
  fireEvent.click(row(/Reading summaries/));

  fireEvent.click(back());

  expect(screen.queryByRole("article")).toBeNull();
  expect(topicNav().getAllByRole("button")).toHaveLength(3);
  expect(document.activeElement).toBe(row(/Reading summaries/));
  expect(current()).toEqual([]);
});

it("moves focus through a narrow list with the arrow keys without opening a topic", () => {
  narrow();
  show();
  row(/Getting around/).focus();

  fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });

  expect(document.activeElement).toBe(row(/Reading summaries/));
  expect(screen.queryByRole("article")).toBeNull();
});

it("keeps a narrow dialog on the topic while the pager moves, and focuses each one", () => {
  narrow();
  show();
  fireEvent.click(row(/Getting around/));

  fireEvent.click(screen.getByRole("button", { name: "Next topic: Reading summaries" }));

  expect(document.activeElement).toBe(screen.getByRole("article", { name: "Reading summaries" }));
  expect(back()).toBeTruthy();
});

it("shows the empty search in the narrow list, under the search field", () => {
  narrow();
  const { search } = show();

  fireEvent.change(search, { target: { value: "nothing matches" } });

  expect(screen.getByRole("status").textContent).toBe("No topics match your search.");
  expect(document.activeElement).not.toBe(screen.queryByRole("article"));

  fireEvent.click(screen.getByRole("button", { name: "Clear search" }));

  expect(topicNav().getAllByRole("button")).toHaveLength(3);
});

it("does not take focus while a narrow reader types a search", () => {
  narrow();
  const { search } = show();
  search.focus();

  fireEvent.change(search, { target: { value: "passage" } });

  expect(topicNav().getAllByRole("button")).toHaveLength(1);
  expect(document.activeElement).toBe(search);
  expect(screen.queryByRole("article")).toBeNull();
});

// ── Stylesheet contracts ────────────────────────────────────────────────────

it("runs a topic row edge to edge across the rail: no inset, no corners", () => {
  const css = sheet("help-dialog.css");
  const topic = rule(css, ".planner-help .planner-help-topic");
  const nav = rule(css, ".planner-help .planner-help-nav");
  const rail = rule(css, ".planner-help .planner-help-rail");

  expect(topic).toMatch(/width:\s*100%;/);
  expect(topic).not.toMatch(/border-radius|margin/);
  // Only block padding: an inline one would hold the rows off the rail's edges.
  expect(nav).toMatch(/padding-block:/);
  expect(nav).not.toMatch(/padding(-inline)?:/);
  expect(rail).not.toMatch(/padding|gap/);
});

it("marks the current topic with the muted wash at 600, and no edge marker", () => {
  const css = sheet("help-dialog.css");
  const selected = rule(css, '.planner-help .planner-help-topic[aria-current="page"]');

  expect(selected).toMatch(/background:\s*var\(--muted\);/);
  expect(selected).toMatch(/font-weight:\s*600;/);
  expect(selected).not.toMatch(/border|box-shadow|--primary/);
});

it("draws the focused search as one outline: the ring replaces the resting edge", () => {
  const css = sheet("help-dialog.css");
  const focused = css.match(/\.planner-help-search:focus-within\s*\{([^}]*)\}/g) ?? [];

  expect(focused.join("")).toMatch(/outline:\s*2px solid var\(--ring\)/);
  expect(focused.join("")).toMatch(/border-color:\s*transparent/);
});

it("insets the focus ring of the rows and the article, which fill scroll boxes", () => {
  const row = rule(sheet("help-dialog.css"), ".planner-help .planner-help-topic:focus-visible");
  const article = rule(
    sheet("help-dialog-topic.css"),
    ".planner-help .planner-help-article:focus-visible",
  );

  for (const ring of [row, article]) {
    expect(ring).toMatch(/outline:\s*2px solid var\(--ring\);/);
    expect(ring).toMatch(/outline-offset:\s*-2px;/);
  }
});

it("scrolls the rail's rows and the article separately and contains their overscroll", () => {
  const nav = rule(sheet("help-dialog.css"), ".planner-help .planner-help-nav");
  const article = rule(sheet("help-dialog-topic.css"), ".planner-help .planner-help-article");

  for (const scroller of [nav, article]) {
    expect(scroller).toMatch(/overflow-y:\s*auto;/);
    expect(scroller).toMatch(/overscroll-behavior:\s*contain;/);
  }
  expect(rule(sheet("help-dialog.css"), ".planner-help")).toMatch(/overflow:\s*hidden;/);
});

it("takes the layout from data-layout alone: no stylesheet repeats the breakpoint", () => {
  for (const name of ["help-dialog.css", "help-dialog-topic.css"]) {
    expect(sheet(name), name).not.toMatch(/@media[^{]*(max|min)-width/);
  }
  expect(NARROW_HELP).toBe("(max-width: 879px)");
});

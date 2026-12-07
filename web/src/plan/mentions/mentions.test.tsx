import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { getDefaultStore } from "jotai";
import { Dialog } from "radix-ui";
import { useRef, useState } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { presenceByFeatureAtom, presenceRouteFeatureAtom } from "@/plan/live/presence-atoms";
import { presentPeopleAtom } from "@/plan/members/presence";

import { MentionList } from "./mention-list";
import { useMentions } from "./use-mentions";

const PEOPLE = [
  { id: "ada", display_name: "Ada Lovelace", email: "ada@example.test", avatar: null },
  { id: "bo", display_name: "Bo Reyes", email: "bo@example.test", avatar: null },
  { id: "cy", display_name: "Cy Young", email: null, avatar: null },
];

function Field({ claude = true }: { claude?: boolean }) {
  const [text, setText] = useState("");
  const field = useRef<HTMLTextAreaElement>(null);
  const mentions = useMentions({ field, text, claude, onPick: (value) => setText(value) });
  return (
    <>
      <textarea
        aria-label="Note"
        ref={field}
        value={text}
        {...mentions.fieldProps}
        onChange={(event) => {
          setText(event.currentTarget.value);
          mentions.sync(event.currentTarget);
        }}
        onKeyDown={mentions.onKeyDown}
      />
      <MentionList menu={mentions} />
    </>
  );
}

function mountField(claude = true) {
  render(<Field claude={claude} />);
  return screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Note" });
}

/** Typing: the text with the caret at its end, as the browser leaves it after a key. */
function type(box: HTMLTextAreaElement, value: string) {
  box.focus();
  fireEvent.change(box, {
    target: { value, selectionStart: value.length, selectionEnd: value.length },
  });
}

const press = (box: HTMLElement, key: string) => fireEvent.keyDown(box, { key });
/** Each row as its name and hint (the avatar's initials are not part of its name). */
const listed = () =>
  screen.queryAllByRole("option").map((row) => {
    const [name, hint] = ["name", "hint"].map((part) => row.querySelector(`.mentions-${part}`));
    return `${name?.textContent} · ${hint?.textContent}`;
  });
/** The rows once the lookup has answered (`count` of them), or whatever is there when `count` is 0. */
const rows = async (count = 1) => {
  await waitFor(() => expect(listed().length).toBeGreaterThanOrEqual(count));
  return listed();
};

beforeEach(() => {
  // The server answers a name-prefix query, ten at a time, like `/api/people`.
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: RequestInfo | URL) => {
      const q = (
        new URL(String(input), "http://planner.test").searchParams.get("q") ?? ""
      ).toLowerCase();
      const people = PEOPLE.filter((person) => person.display_name.toLowerCase().startsWith(q));
      return Response.json({ people });
    }),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  getDefaultStore().set(presentPeopleAtom, new Set());
  getDefaultStore().set(presenceByFeatureAtom, new Map());
  getDefaultStore().set(presenceRouteFeatureAtom, undefined);
});

function presence(person: string, name: string, claude = false): LivePresenceEntry {
  return {
    person,
    name,
    claude,
    colour: { hue: 40 },
    location: { kind: "page", label: "Vision" },
    away: false,
    role: "editor",
    slot: 1,
    sharing: true,
  };
}

/** The presence list for `alpha`, the tab's feature, as the server pushes it, with their ids marked here. */
function present(...entries: LivePresenceEntry[]) {
  const store = getDefaultStore();
  store.set(presenceRouteFeatureAtom, "alpha");
  store.set(presenceByFeatureAtom, new Map([["alpha", entries]]));
  store.set(
    presentPeopleAtom,
    new Set(entries.filter((entry) => !entry.claude).map((entry) => entry.person)),
  );
}

it("opens at once on a bare @ and lists everyone, Claude first, with who is here now", async () => {
  getDefaultStore().set(presentPeopleAtom, new Set(["cy"]));
  const box = mountField();
  type(box, "hello @");
  expect(await rows(4)).toEqual([
    "Claude · ask in this chat",
    "Cy Young · here now",
    "Ada Lovelace · ada@example.test",
    "Bo Reyes · bo@example.test",
  ]);
  const list = screen.getByRole("listbox", { name: "Mentions" });
  expect(box.getAttribute("aria-controls")).toBe(list.id);
  expect(box.getAttribute("aria-activedescendant")).toBe(`${list.id}-0`);
  expect(within(list).getAllByRole("option")[0].getAttribute("aria-selected")).toBe("true");
});

it("filters as letters follow, on any word of a name, and says when no one matches", async () => {
  const box = mountField(false);
  type(box, "@re");
  await waitFor(() => expect(listed()).toEqual(["Bo Reyes · bo@example.test"]));
  type(box, "@zzz");
  expect(await screen.findByText("No one matches")).toBeTruthy();
  expect(screen.queryByRole("option")).toBeNull();
  expect(box.getAttribute("aria-controls")).toBeNull();
});

it("does not open for an email address or a space after the @", () => {
  const box = mountField();
  type(box, "me@example");
  type(box, "me @ ");
  expect(screen.queryByRole("listbox")).toBeNull();
  expect(fetch).not.toHaveBeenCalled();
});

it("moves with the arrows and inserts the highlighted name on Tab, caret after it", async () => {
  const box = mountField(false);
  type(box, "hi @");
  await rows(3);
  press(box, "ArrowDown");
  const list = screen.getByRole("listbox");
  expect(box.getAttribute("aria-activedescendant")).toBe(`${list.id}-1`);
  press(box, "ArrowUp");
  press(box, "ArrowUp");
  expect(box.getAttribute("aria-activedescendant")).toBe(`${list.id}-2`);
  press(box, "Tab");
  expect(box.value).toBe("hi @Cy Young ");
  expect(box.selectionStart).toBe(box.value.length);
  expect(screen.queryByRole("listbox")).toBeNull();
  expect(document.activeElement).toBe(box);
});

it("inserts on Enter and on a click, and Shift+Tab and Shift+Enter are left to the field", async () => {
  const box = mountField(false);
  type(box, "@b");
  await rows();
  expect(fireEvent.keyDown(box, { key: "Tab", shiftKey: true })).toBe(true);
  expect(fireEvent.keyDown(box, { key: "Enter", shiftKey: true })).toBe(true);
  expect(fireEvent.keyDown(box, { key: "Enter" })).toBe(false);
  expect(box.value).toBe("@Bo Reyes ");
  type(box, "@c");
  fireEvent.click(await screen.findByRole("option", { name: /^Cy Young/ }));
  expect(box.value).toBe("@Cy Young ");
});

it("inserts @claude where the field may address Claude", async () => {
  const box = mountField();
  type(box, "@cl");
  await rows();
  press(box, "Enter");
  expect(box.value).toBe("@claude ");
});

it("keeps the Enter of a field with no matches for the field itself", async () => {
  const box = mountField(false);
  type(box, "@zzz");
  await screen.findByText("No one matches");
  expect(fireEvent.keyDown(box, { key: "Enter" })).toBe(true);
  expect(fireEvent.keyDown(box, { key: "Tab" })).toBe(true);
});

it("closes on Escape without closing the dialog around the field, and stays shut for that @", async () => {
  const closed = vi.fn();
  render(
    <Dialog.Root open onOpenChange={closed}>
      <Dialog.Portal>
        <Dialog.Content aria-describedby={undefined}>
          <Dialog.Title>Comment</Dialog.Title>
          <Field />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>,
  );
  const box = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Note" });
  type(box, "@");
  await rows();
  press(box, "Escape");
  expect(screen.queryByRole("listbox")).toBeNull();
  expect(closed).not.toHaveBeenCalled();
  fireEvent.select(box);
  expect(screen.queryByRole("listbox")).toBeNull();
  // With no list open, Escape is the dialog's again.
  press(box, "Escape");
  expect(closed).toHaveBeenCalledWith(false);
});

it("lets a click on a row pick a person inside a modal dialog", async () => {
  render(
    <Dialog.Root open>
      <Dialog.Portal>
        <Dialog.Content aria-describedby={undefined}>
          <Dialog.Title>Comment</Dialog.Title>
          <Field />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>,
  );
  const box = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Note" });
  type(box, "@ad");
  fireEvent.click(await screen.findByRole("option", { name: /^Ada Lovelace/ }));
  expect(box.value).toBe("@Ada Lovelace ");
  expect(screen.getByRole("dialog")).toBeTruthy();
});

it("says so when the people could not be read", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response("{}", { status: 500 })),
  );
  const box = mountField(false);
  type(box, "@");
  expect(await screen.findByText("Could not look up people")).toBeTruthy();
});

it("lists the people present beside the lookup's, once each, and not Claude's presence twice", async () => {
  present(presence("cy", "Cy Young"), presence("dot", "Dot Fenn"), presence("", "Claude", true));
  const box = mountField();
  type(box, "@");
  expect(await rows(5)).toEqual([
    "Claude · ask in this chat",
    "Cy Young · here now",
    "Dot Fenn · here now",
    "Ada Lovelace · ada@example.test",
    "Bo Reyes · bo@example.test",
  ]);
});

it("lists the people present when the lookup finds no one, as on an open planner", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json({ people: [] })),
  );
  present(presence("nick:1", "Dot Fenn"));
  const box = mountField(false);
  type(box, "@do");
  expect(await rows()).toEqual(["Dot Fenn · here now"]);
  expect(screen.queryByText("Could not look up people")).toBeNull();
  press(box, "Enter");
  expect(box.value).toBe("@Dot Fenn ");
});

it("leaves out a present person with no name, and people present in another feature", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json({ people: [] })),
  );
  present(presence("nick:1", ""), presence("dot", "Dot Fenn"));
  getDefaultStore().set(
    presenceByFeatureAtom,
    (previous) => new Map([...previous, ["beta", [presence("eve", "Eve Hart")]]]),
  );
  const box = mountField(false);
  type(box, "@");
  expect(await rows()).toEqual(["Dot Fenn · here now"]);
});

it("keeps the people present in the list when the lookup fails, and says it failed", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response("{}", { status: 500 })),
  );
  present(presence("dot", "Dot Fenn"));
  const box = mountField(false);
  type(box, "@");
  expect(await screen.findByText("Could not look up people")).toBeTruthy();
  expect(listed()).toEqual(["Dot Fenn · here now"]);
});

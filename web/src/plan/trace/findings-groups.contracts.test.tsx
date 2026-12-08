import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import traceFixture from "@/plan/api/fixtures/trace.json";
import { pendingAttachmentsAtom } from "@/plan/attachments/atoms";
import { ATTACHMENT_LIMIT_NOTE, draftAtom, MAX_ATTACHMENTS } from "@/plan/chat/drafts";
import { offerErrorAtom } from "@/plan/chat/offer-error";
import { atlas, renderPage } from "@/plan/feature/pages-kit";

import { FindingsPage } from "./findings-page";

type Group = { id: string; title: string; summary: string; members: string[] };
type Post = { path: string; body: Record<string, unknown> };

const LEDGER_HASH = "sha256:ledger";
const PLAN_A_FIX = "Write a follow-up plan that fixes these.";

/** The groups the regenerated trace fixture carries; G-1 holds two entries, G-2 one. */
function groupsOf(): [Group, Group] {
  const groups = (traceFixture as unknown as { finding_groups?: Group[] }).finding_groups;
  if (!groups || groups.length < 2) throw new Error("the trace fixture holds no finding_groups");
  return [groups[0]!, groups[1]!];
}

let posts: Post[] = [];

function json(body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status: 200,
    headers: { "content-type": "application/json" },
  });
}

beforeEach(() => {
  posts = [];
  localStorage.clear();
  vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const { pathname } = new URL(String(input), "http://localhost");
    if (init?.body !== undefined) {
      posts.push({ path: pathname, body: JSON.parse(String(init.body)) as Post["body"] });
      return Promise.resolve(json({ result: "saved", hash: "sha256:after", validation: null }));
    }
    if (pathname === "/api/doc") return Promise.resolve(json({ ...docFixture, hash: LEDGER_HASH }));
    if (pathname === "/api/trace/atlas") return Promise.resolve(json(traceFixture));
    return Promise.resolve(new Response("{}", { status: 404 }));
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

/** A press as a pointer makes it, so a Radix trigger (pointerdown) and a plain button both act. */
function press(element: HTMLElement) {
  fireEvent.pointerDown(element, { button: 0, pointerId: 1 });
  fireEvent.mouseDown(element, { button: 0 });
  fireEvent.pointerUp(element, { button: 0, pointerId: 1 });
  fireEvent.mouseUp(element, { button: 0 });
  fireEvent.click(element);
}

/** The page, mounted with a checklist that carries no offers. */
async function mountPage() {
  const view = renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}), { holder: "me" });
  const [first, second] = groupsOf();
  await screen.findByRole("region", { name: new RegExp(first.title) });
  return { ...view, first, second };
}

/** A group's block: the region named by its title. */
function regionOf(group: Group): HTMLElement {
  return screen.getByRole("region", { name: new RegExp(group.title) });
}

/** The group's own action: the first button of that name in its block, ahead of its rows'. */
function groupButton(group: Group, name: string): HTMLElement {
  return within(regionOf(group)).getAllByRole("button", { name })[0]!;
}

/** A button of `name` that belongs to no group block and no finding row: the selection bar's. */
function barButton(name: string): HTMLElement {
  const blocks = groupsOf().map(regionOf);
  const found = screen
    .getAllByRole("button", { name })
    .filter((button) => !blocks.some((block) => block.contains(button)));
  expect(found).toHaveLength(1);
  return found[0]!;
}

/** Ticks the finding `id` in its row (`id="finding-<id>"`). */
function tick(id: string) {
  const row = document.getElementById(`finding-${id}`);
  expect(row, `the row of ${id}`).not.toBeNull();
  fireEvent.click(within(row!).getByRole("checkbox"));
}

const sorted = (ids: unknown) => [...(ids as string[])].sort();

describe("the findings page groups", () => {
  it("page acts without offers", async () => {
    const { store, first, second } = await mountPage();
    for (const group of [first, second]) {
      expect(within(regionOf(group)).getByText(group.summary)).toBeTruthy();
      expect(
        within(regionOf(group)).getAllByRole("button", { name: "Discuss in chat" }),
      ).not.toEqual([]);
    }
    press(groupButton(first, "Discuss in chat"));
    const pending = store.get(pendingAttachmentsAtom);
    expect(pending).toHaveLength(1);
    expect(pending[0]).toMatchObject({ kind: "findings", feature: "atlas", group: first.id });
    expect(sorted((pending[0] as { ids: string[] }).ids)).toEqual(sorted(first.members));
    // Discuss in chat preloads the composer; nothing is sent until the person sends.
    expect(posts).toEqual([]);
  });

  it("plan a fix prefills selection", async () => {
    const { store, first, second } = await mountPage();
    const ids = [first.members[0]!, second.members[0]!];
    ids.forEach(tick);
    press(barButton("Plan a fix"));
    expect(store.get(draftAtom).text).toBe(PLAN_A_FIX);
    const pending = store.get(pendingAttachmentsAtom);
    expect(pending).toHaveLength(1);
    expect(pending[0]).toMatchObject({ kind: "findings", feature: "atlas" });
    expect(sorted((pending[0] as { ids: string[] }).ids)).toEqual(sorted(ids));
    expect((pending[0] as { group?: string | null }).group ?? null).toBeNull();
    expect(posts).toEqual([]);

    // A full draft refuses the chip instead of cutting it silently.
    const files = Array.from({ length: MAX_ATTACHMENTS }, (_, n) => ({
      kind: "file" as const,
      id: `f${n}`,
      name: `notes-${n}.txt`,
      media_type: "text/plain",
      bytes: 1,
    }));
    store.set(draftAtom, { text: "", attachments: files });
    store.set(pendingAttachmentsAtom, []);
    press(groupButton(first, "Discuss in chat"));
    expect(store.get(pendingAttachmentsAtom)).toEqual([]);
    expect(store.get(offerErrorAtom)).toBe(ATTACHMENT_LIMIT_NOTE);
  });

  it("drop and move post once", async () => {
    const { first, second } = await mountPage();
    press(groupButton(first, "Drop"));
    const confirm = await screen.findByRole("button", { name: /^confirm/i });
    await waitFor(() => expect(confirm.getAttribute("aria-disabled")).toBeNull());
    press(confirm);
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]!.path).toBe("/api/findings/status-many");
    expect(posts[0]!.body).toMatchObject({
      feature: "atlas",
      hash: LEDGER_HASH,
      status: { kind: "dropped" },
    });
    expect(sorted(posts[0]!.body.ids)).toEqual(sorted(first.members));

    const moved = first.members[0]!;
    posts = [];
    tick(moved);
    press(barButton("Move to group"));
    press(await screen.findByRole("menuitem", { name: new RegExp(second.title) }));
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]).toEqual({
      path: "/api/findings/move",
      body: { feature: "atlas", ids: [moved], hash: LEDGER_HASH, group: second.id },
    });
  });
});

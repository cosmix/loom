import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import checklistFixture from "@/plan/api/fixtures/checklist.json";
import { checklistViewSchema, rolesViewSchema } from "@/plan/api/schema";
import { desktopMedia } from "@/plan/header/shell-contracts-kit";
import { disposeSockets, hostedInfo, renderShell } from "@/plan/hosted/hosted-core-contracts-kit";
import { handlePresenceList } from "@/plan/live/presence-atoms";
import { offsetAt, pointAt } from "@/plan/live/source-map";
import { Markdown } from "@/plan/markdown";
import { projectAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";

// The panel's desktop region, without its socket and transcript; the dock decides where it mounts.
vi.mock("@/plan/chat/panel", async (original) => ({
  ...(await original<typeof import("@/plan/chat/panel")>()),
  ChatPanel: () => <aside aria-label="Chat" />,
  ChatRegistrations: () => null,
}));

beforeEach(() => {
  localStorage.clear();
  desktopMedia();
});

afterEach(() => {
  disposeSockets();
  cleanup();
  localStorage.clear();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("pointers", () => {
  const SOURCE = "# T\n\nSome **bold** retention text.";

  function renderAt(width: number): HTMLElement {
    const { container } = render(
      <div style={{ width }}>
        <Markdown
          source={SOURCE}
          path="doc/notes.md"
          sections={[]}
          onNavigate={vi.fn()}
          docPaths={new Set(["doc/notes.md"])}
          anchorsOf={() => null}
        />
      </div>,
    );
    return container;
  }

  function textNodeHolding(root: HTMLElement, word: string): Text {
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (node.textContent?.includes(word)) return node as Text;
    }
    throw new Error(`no text node holds ${word}`);
  }

  it("a source offset maps to the same word in two renderings", () => {
    const narrow = renderAt(240);
    const wide = renderAt(900);
    const node = textNodeHolding(narrow, "retention");
    const source = offsetAt(node, node.data.indexOf("retention"));
    // The Markdown source offset, which differs from the offset in the rendered text.
    expect(source).toBe(SOURCE.indexOf("retention"));

    const point = pointAt(wide, source!);
    expect(point).not.toBeNull();
    expect(wide.contains(point!.node)).toBe(true);
    expect(point!.node.textContent!.slice(point!.offset)).toMatch(/^retention/);
  });
});

describe("presence", () => {
  const ADA = { id: "p-ada", display_name: "Ada Lovelace", email: "ada@example.test" };
  const BO = { id: "p-bo", display_name: "Bo Lee", email: "bo@example.test" };
  const ALPHA = checklistViewSchema.parse({
    ...checklistFixture.checklists[0]!,
    feature: "alpha",
  });

  type Message = Parameters<typeof handlePresenceList>[1];

  /** A PresenceList frame as the server sends it: one entry per person, whatever their tabs. */
  function presenceList(feature: string, people: string[]): Message {
    const entries = people.map((person, index) => ({
      person,
      colour: { hue: (index + 1) * 40 },
      location: { kind: "document", path: `product/${feature}/index.md`, editing: false },
      away: false,
    }));
    return {
      type: "live_presence",
      event: "presence_list",
      feature,
      entries,
    } as unknown as Message;
  }

  /** Opens the Roles dialog of alpha through the header, /api/roles answering ada and bo. */
  async function openRoles() {
    const info = hostedInfo();
    const roles = rolesViewSchema.parse({
      owners: [{ person: ADA }],
      grants: [{ person: BO, role: "editor" }],
      groups: [],
      pending: [],
      log: [],
      may_manage: false,
      groups_known: false,
    });
    const answers: Record<string, unknown> = { "/api/server": info, "/api/roles": roles };
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const raw =
          typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
        const body = answers[new URL(raw, "http://localhost").pathname];
        return new Response(JSON.stringify(body ?? { error: "not_found", message: "none" }), {
          status: body === undefined ? 404 : 200,
          headers: { "content-type": "application/json" },
        });
      }),
    );
    const store = createStore();
    store.set(serverInfoAtom, info);
    store.set(youAtom, info.you);
    store.set(projectAtom, { checklists: [ALPHA], standalone: [], moves: [] });
    renderShell(store, "/f/alpha");
    fireEvent.click(await screen.findByRole("button", { name: /^roles$/i }));
    const dialog = await screen.findByRole("dialog", { name: /roles/i });
    await within(dialog).findByText(BO.display_name);
    return { dialog, store };
  }

  /** Whether a "Here now" mark sits in bo's row: the largest ancestor that does not name ada. */
  function boMarked(dialog: HTMLElement): boolean {
    return within(dialog)
      .queryAllByLabelText("Here now")
      .some((mark) => {
        let row: HTMLElement = mark;
        while (row.parentElement && !row.parentElement.textContent?.includes(ADA.display_name)) {
          row = row.parentElement;
        }
        return row.textContent?.includes(BO.display_name) ?? false;
      });
  }

  it("the roles dialog marks the people the presence list holds", async () => {
    const { dialog, store } = await openRoles();
    expect(boMarked(dialog)).toBe(false);

    // bo's second tab joined: the server still sends one entry for bo.
    act(() => handlePresenceList(store, presenceList("alpha", [ADA.id, BO.id])));
    await waitFor(() => expect(boMarked(dialog)).toBe(true));

    // bo's last tab closed; inside the 30 s grace the server's next list still holds bo.
    act(() => handlePresenceList(store, presenceList("alpha", [ADA.id, BO.id])));
    act(() => handlePresenceList(store, presenceList("beta", [ADA.id])));
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 50));
    });
    expect(boMarked(dialog)).toBe(true);

    // After the grace the list for alpha no longer holds bo.
    act(() => handlePresenceList(store, presenceList("alpha", [ADA.id])));
    await waitFor(() => expect(boMarked(dialog)).toBe(false));
  });
});

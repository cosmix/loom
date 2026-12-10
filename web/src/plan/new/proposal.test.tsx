import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider, createStore } from "jotai";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import snapshotFixture from "@/plan/api/fixtures/chat-snapshot.json";
import hello from "@/plan/api/fixtures/hello.json";
import { chatSnapshotSchema } from "@/plan/api/schema-chat";
import type { KickoffShape } from "@/plan/api/schema-kickoff";
import { snapshotAtom } from "@/plan/chat/model";
import { Proposal } from "@/plan/new/proposal";
import { WriteKickoff } from "@/plan/new/write-kickoff";
import {
  authoringAtom,
  connectionAtom,
  planSocketAtom,
  serverInfoAtom,
  youAtom,
} from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

const featureShape: KickoffShape = {
  size: "feature",
  name: "planner-search",
  proposal: true,
  problem: "Finding plans takes too long.",
  decisions: [],
  questions: [],
  sections: [],
};
const session = chatSnapshotSchema.parse(snapshotFixture).session!;
const clientId = "00000000-0000-4000-8000-000000000001";

function proposalStore() {
  const store = createStore();
  store.set(serverInfoAtom, { ...hello.server, read_only: [] });
  store.set(youAtom, hello.you);
  store.set(authoringAtom, { holder: { ...hello.you, away_since: null, frees_at: null } });
  store.set(connectionAtom, { phase: "open", everOpen: true, lastMessageAt: null });
  store.set(snapshotAtom, { session, turns: [], queue: [], previous: null });
  return store;
}

function mount(shape = featureShape, store = proposalStore()) {
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  const view = render(
    <Provider store={store}>
      <Proposal shape={shape} />
    </Provider>,
  );
  const result = async (error: string | null = null) => {
    const sent = fake.sent.at(-1);
    if (sent?.type !== "chat") throw new Error("Expected a chat command");
    await act(async () => {
      fake.receive({
        type: "chat",
        frame: "result",
        client_id: sent.client_id,
        ok: error === null,
        error,
      });
    });
  };
  return { ...view, store, send: fake.send, result };
}

beforeEach(() => {
  vi.spyOn(crypto, "randomUUID").mockReturnValue(clientId);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

it.each([{ proposal: false }, { name: null }, { size: null }])(
  "renders nothing for an incomplete proposal: %j",
  (fields) => {
    const { container } = mount({ ...featureShape, ...fields });

    expect(container.childElementCount).toBe(0);
  },
);

it("states the proposed feature and offers only Change sections", () => {
  mount();

  const section = screen.getByRole("region", { name: "Proposal" });
  expect(section.textContent).toContain("Proposed: a feature");
  expect(section.textContent).toContain("Name planner-search.");
  expect(section.classList.contains("font-sans")).toBe(true);
  expect(screen.getByText("planner-search").parentElement?.classList.contains("font-mono")).toBe(
    true,
  );
  expect(screen.getAllByRole("button").map((button) => button.textContent)).toEqual([
    "Change sections",
  ]);
});

it("states the proposed standalone plan with no control at all", () => {
  mount({ ...featureShape, size: "plan" });

  expect(screen.getByRole("region", { name: "Proposal" }).textContent).toContain(
    "Proposed: a standalone plan",
  );
  expect(screen.queryAllByRole("button")).toEqual([]);
});

it.each(["Use this", "Rename", "Make standalone", "Make a feature"])(
  "draws no %s control for either size",
  (label) => {
    for (const size of ["feature", "plan"] as const) {
      const { unmount } = mount({ ...featureShape, size });
      expect(screen.queryByRole("button", { name: label })).toBeNull();
      unmount();
    }
  },
);

it("sends the Change sections message once and waits for the result", async () => {
  const { send, result } = mount();
  const button = () => screen.getByRole("button", { name: "Change sections" });

  fireEvent.click(button());
  fireEvent.click(button());

  expect(send).toHaveBeenCalledExactlyOnceWith({
    type: "chat",
    command: "send",
    session: session.id,
    text: "I want to change the proposed sections.",
    attachments: [],
    client_id: clientId,
  });
  expect(button().getAttribute("aria-disabled")).toBe("true");
  await result();
  expect(button().hasAttribute("aria-disabled")).toBe(false);
});

it("shows a refusal from Change sections and allows retry", async () => {
  const { send, result } = mount();
  fireEvent.click(screen.getByRole("button", { name: "Change sections" }));

  await result("<b>Name\u202e refused</b>");

  const status = screen.getByRole("status");
  expect(status.textContent).toBe("<b>Name⟨U+202E⟩ refused</b>");
  expect(status.firstElementChild?.getAttribute("style")).toContain("unicode-bidi: isolate");
  expect(status.querySelector("b")).toBeNull();
  const button = screen.getByRole("button", { name: "Change sections" });
  expect(button.hasAttribute("aria-disabled")).toBe(false);
  fireEvent.click(button);
  expect(send).toHaveBeenCalledTimes(2);
  expect(screen.queryByRole("status")).toBeNull();
  await result();
});

it("lists the proposed sections after the name, each through Untrusted", () => {
  mount({
    ...featureShape,
    sections: [
      { title: "Scope", state: "open" },
      { title: "<i>Order\u202e</i>", state: "open" },
    ],
  });

  const section = screen.getByRole("region", { name: "Proposal" });
  expect(section.textContent).toContain(
    "Name planner-search and 2 sections: Scope, <i>Order⟨U+202E⟩</i>.",
  );
  expect(screen.getByText("<i>Order⟨U+202E⟩</i>").style.unicodeBidi).toBe("isolate");
});

it("renders the model's proposed name through Untrusted", () => {
  mount({ ...featureShape, name: "<b>search\u202e</b>" });

  const name = screen.getByText("<b>search⟨U+202E⟩</b>");
  expect(name.style.unicodeBidi).toBe("isolate");
  expect(name.style.direction).toBe("ltr");
  expect(name.childElementCount).toBe(0);
});

it("shows the authoring holder's reason safely and sends nothing in read-only mode", () => {
  const store = proposalStore();
  store.set(authoringAtom, {
    holder: { public_id: "other", name: "Dana\u202e", away_since: null, frees_at: null },
  });
  const { send } = mount(featureShape, store);

  for (const button of screen.getAllByRole("button")) {
    expect(button.getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(button);
  }

  const reason = screen.getByText("Dana⟨U+202E⟩ holds authoring");
  expect(reason.style.unicodeBidi).toBe("isolate");
  expect(send).not.toHaveBeenCalled();
});

it("confirming a kickoff names its session", async () => {
  const store = proposalStore();
  const session = {
    ...chatSnapshotSchema.parse(snapshotFixture).session!,
    state: "idle" as const,
    feature: null,
    plan: null,
  };
  store.set(snapshotAtom, { session, turns: [], queue: [], previous: null });
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  const view = (target: string | null) => (
    <Provider store={store}>
      <WriteKickoff size="feature" name="planner-search" target={target} />
    </Provider>
  );
  const { rerender } = render(view(null));
  const answer = async () => {
    const sent = fake.sent.at(-1);
    if (sent?.type !== "chat") throw new Error("Expected a chat command");
    await act(async () => {
      fake.receive({
        type: "chat",
        frame: "result",
        client_id: sent.client_id,
        ok: true,
        error: null,
      });
    });
  };

  fireEvent.click(screen.getByRole("button", { name: "Write the vision" }));
  expect(fake.sent.at(-1)).toMatchObject({ command: "confirm_kickoff", session: session.id });
  await answer();

  rerender(view("doc/product/planner-search/index.md"));
  fireEvent.click(screen.getByRole("button", { name: "Write the vision" }));
  expect(fake.sent.at(-1)).toMatchObject({ command: "send", session: session.id });
  await answer();
});

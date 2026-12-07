import { act, fireEvent, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { beforeAll, expect, it } from "vitest";

import hello from "@/plan/api/fixtures/hello.json";
import { planMessageSchema, type HostedView } from "@/plan/api/schema";
import { featureRolesAtom, roleFeatureAtom } from "@/plan/members/role-atoms";
import { authoringAtom, projectAtom, serverInfoAtom } from "@/plan/state/atoms";
import { snapshotAtom } from "./model";
import { ChatPanel } from "./panel";
import { media } from "./panel-test-kit";
import { harness, installStartChatLifecycle, session } from "./start-chat-test-kit";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./room-content");
});

installStartChatLifecycle();

const noLevel: HostedView = {
  open: false,
  may_create: false,
  needs_nickname: false,
  email_identifies: true,
};
const planner = { ...noLevel, may_create: true, level: "owner" as const };

function setup(hosted: HostedView | null) {
  const h = harness(null, []);
  const message = planMessageSchema.parse(hello);
  if (message.type !== "hello") throw new Error("Expected the hello fixture");
  const { checklists, standalone, moves, server } = message;
  h.store.set(projectAtom, { checklists, standalone, moves });
  h.store.set(serverInfoAtom, { ...server, read_only: [], hosted });
  if (hosted) h.store.set(authoringAtom, { holder: null });
  const mount = (path: string) => {
    media(true);
    h.mount(
      <MemoryRouter initialEntries={[path]}>
        <ChatPanel />
      </MemoryRouter>,
    );
    return within(screen.getByRole("complementary", { name: "Chat" }));
  };
  return { ...h, mount };
}

function conclude(h: ReturnType<typeof setup>) {
  act(() =>
    h.store.set(snapshotAtom, (snapshot) => ({
      ...snapshot,
      session: null,
      previous: { session: { ...session, feature: null, plan: null, state: "ended" }, turns: [] },
    })),
  );
}

it.each(["/", "/plans/example"])(
  "hides fresh chat starts without a planner level on %s",
  (path) => {
    const h = setup(noLevel);
    const chat = h.mount(path);
    expect(chat.queryByRole("heading", { name: "New chat" })).toBeNull();
    expect(chat.queryByRole("textbox", { name: "Message" })).toBeNull();
    expect(chat.queryByRole("list", { name: "Suggested prompts" })).toBeNull();

    conclude(h);
    expect(chat.getByText("This chat has ended.")).toBeTruthy();
    expect(chat.queryByRole("button", { name: /new chat/i })).toBeNull();
  },
);

it.each([
  { mode: "hosted with creation access", hosted: planner, path: "/" },
  {
    mode: "on a hosted standalone plan with creation access",
    hosted: planner,
    path: "/plans/example",
  },
  { mode: "solo", hosted: null, path: "/" },
])("offers a new chat $mode", ({ hosted, path }) => {
  const h = setup(hosted);
  const chat = h.mount(path);
  expect(chat.getByRole("heading", { name: "New chat" })).toBeTruthy();
  expect(chat.getByRole("textbox", { name: "Message" })).toBeTruthy();

  conclude(h);
  expect(chat.getByRole("button", { name: "Start a new chat" })).toBeTruthy();
});

it("hides chat starts when the feature role has arrived but the start target is still missing", () => {
  const h = setup(noLevel);
  h.store.set(roleFeatureAtom, "demo");
  h.store.set(featureRolesAtom, new Map([["demo", "editor"]]));
  h.store.set(projectAtom, null);
  const chat = h.mount("/f/demo");
  expect(chat.queryByRole("textbox", { name: "Message" })).toBeNull();

  conclude(h);
  expect(chat.getByText("This chat has ended.")).toBeTruthy();
  expect(chat.queryByRole("button", { name: "Start a new chat" })).toBeNull();
});

it.each(["editor", "owner"] as const)(
  "keeps feature chat starts for an %s without a planner level",
  async (role) => {
    const h = setup(noLevel);
    h.store.set(roleFeatureAtom, "demo");
    h.store.set(featureRolesAtom, new Map([["demo", role]]));
    const chat = h.mount("/f/demo");
    conclude(h);
    await act(async () => fireEvent.click(chat.getByRole("button", { name: "Start a new chat" })));
    fireEvent.change(await chat.findByRole("textbox", { name: "Message" }), {
      target: { value: "Review this feature" },
    });
    await act(async () => {
      fireEvent.click(chat.getByRole("button", { name: /^(?:Send|Ask Claude)$/ }));
      expect(h.send).toHaveBeenCalledWith(
        expect.objectContaining({
          command: "post",
          chat: null,
          feature: "demo",
          text: "Review this feature",
        }),
      );
      h.result();
    });
  },
);

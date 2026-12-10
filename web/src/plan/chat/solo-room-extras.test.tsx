// What a solo chat's room view keeps that its session body had: the fetch grant line, and a place
// for what is attached while an ended chat is open.
import { act, fireEvent, screen } from "@testing-library/react";
import { beforeAll, expect, it } from "vitest";

import fixture from "@/plan/api/fixtures/chat-snapshot.json";
import { sourceAttachment } from "@/plan/attachments/source-attachment";
import { attachTargetAtom, attachTo } from "./attach-target";
import { installPanelLifecycle } from "./panel-test-kit";
import { roomDraftAtom } from "./room-drafts";
import { selectRoomAtom } from "./room-model";
import { roomViewAtom } from "./room-panel-state";
import {
  chatRow,
  commandsOf,
  FEATURE,
  listOf,
  openChat,
  play,
  seat,
  soloRoom,
  soloStore,
} from "./solo-room-test-kit";

beforeAll(async () => {
  await import("./room-content");
});

installPanelLifecycle();

const GRANT = "Web fetches allowed for this session";

function grant(store: ReturnType<typeof soloStore>, chat: string) {
  const session = { ...fixture.session, state: "working", fetch_grant: true };
  play(store, { frame: "room", room: "turn", chat, delta: { op: "session", session } });
}

it("a solo chat draws the fetch grant and Ask again names the chat", async () => {
  const store = soloStore();
  const fake = seat(store);
  const row = chatRow("chat-a", "First chat", "idle");
  listOf(store, [row]);
  await openChat(store, soloRoom(row));
  grant(store, row.id);

  expect(await screen.findByText(GRANT)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Ask again" }));
  const [sent] = commandsOf(fake, "ask_fetches_again");
  expect(sent).toMatchObject({ chat: row.id });
  expect(sent).not.toHaveProperty("session");
});

it("a browser without authoring sees the grant but no Ask again", async () => {
  const store = soloStore({ public_id: "someone-else", name: "Other" });
  seat(store);
  const row = chatRow("chat-a", "First chat", "idle");
  listOf(store, [row]);
  await openChat(store, soloRoom(row));
  grant(store, row.id);

  expect(await screen.findByText(GRANT)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Ask again" })).toBeNull();
});

it("what is attached while an ended chat is open goes to the new chat, which shows it", async () => {
  const store = soloStore();
  seat(store);
  const row = chatRow("chat-ended", "Old chat", "ended");
  listOf(store, [row]);
  act(() => store.set(selectRoomAtom, row.id));
  play(store, { frame: "room", room: "snapshot", ...soloRoom(row), turns: [] });
  const target = { feature: FEATURE, chat: null };
  expect(store.get(attachTargetAtom)).toEqual(target);

  const passage = sourceAttachment("doc/product/alpha/section_01.md", "A passage", { hash: "h" });
  act(() => void attachTo(store, passage));

  expect(store.get(roomViewAtom)).toBe("new");
  expect(store.get(roomDraftAtom(target)).attachments).toHaveLength(1);
  expect(await screen.findByRole("textbox", { name: "Message" })).toBeTruthy();
  expect(screen.getByText(/section_01/)).toBeTruthy();
});

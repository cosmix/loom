import assert from "node:assert/strict";
import { startHosted } from "./harness.mjs";
import {
  grantRole,
  sendButton,
  showChatList,
  startFirstChat,
  visitDocument,
  withLiveJourney,
} from "./live-kit.mjs";

const OWNER = ["ada", { name: "Ada" }];
const EDITOR = ["bo", { name: "Bo" }];
const COMMENTER = ["cass", { name: "Cass" }];
const WAITING = /waiting for Claude(?: to be free)?/i;
const FIRST_REPLY = "The first room is ready.";
const SECOND_REPLY = "The second room is ready.";
const LONG_TURN_MS = 15_000;
const TURN_TIMEOUT_MS = 30_000;

export const options = {
  identity: "headers",
  claude: "fake",
  config: { superowners: "ada", claude_turns: 2 },
  script: [
    { reply: FIRST_REPLY },
    { reply: "Bo's room review is complete.", delayMs: LONG_TURN_MS },
    { reply: SECOND_REPLY, delayMs: 5_000 },
  ],
};

const chat = (page) => page.getByRole("complementary", { name: "Chat", exact: true });
const button = (page, name) => chat(page).getByRole("button", { name, exact: true });
const message = (page) => chat(page).getByRole("textbox", { name: "Message", exact: true });
const line = (page, text) => chat(page).getByText(text, { exact: true });
const stop = (page) => button(page, "Stop for everyone");

async function post(page, text) {
  await message(page).fill(text);
  await sendButton(chat(page)).click();
}

function reply(page, text) {
  return line(page, text).waitFor({ timeout: TURN_TIMEOUT_MS });
}

async function preparePage(h, person, identity, document) {
  const page = await person(...identity);
  const snapshots = [];
  page.on("websocket", (socket) => {
    socket.on("framereceived", ({ payload }) => {
      if (typeof payload !== "string") return;
      const frame = JSON.parse(payload);
      if (frame.type === "chat" && frame.frame === "room" && frame.room === "snapshot") {
        snapshots.push(frame.chat);
      }
    });
  });
  await visitDocument(h, page, document);
  return { page, snapshots };
}

async function newRoom(page) {
  await showChatList(page);
  await button(page, /^(?:New chat|Start a new chat)$/).click();
}

async function joinRoom(page, room, visibleMessage) {
  assert.ok(room?.name, "the opening tab received the room snapshot");
  await showChatList(page);
  await line(page, room.name).click();
  await line(page, visibleMessage).waitFor();
}

async function checkDiscussion(h, ada, cass) {
  const words = "The fixture glossary is ready for us to read.";
  await post(cass, words);
  await line(ada, words).waitFor();
  const answer = "I can read the glossary after lunch.";
  await post(ada, answer);
  await line(cass, answer).waitFor();
  await post(cass, "Could you read the glossary, @claude?");
  await line(ada, "Only editors and owners can address Claude.").waitFor();
  assert.equal(h.fakeClaudePrompts().length, 1, "the posts to people leave Claude idle");
}

async function checkParallelRooms(h, { person, shot }) {
  const first = await preparePage(h, person, OWNER, "product/alpha/index.md");
  await startFirstChat(first.page);
  await post(first.page, "@claude Open the glossary room.");
  await reply(first.page, FIRST_REPLY);
  const room = first.snapshots.at(-1);
  const bo = (await preparePage(h, person, EDITOR)).page;
  const cass = (await preparePage(h, person, COMMENTER)).page;
  await joinRoom(bo, room, FIRST_REPLY);
  await joinRoom(cass, room, FIRST_REPLY);
  await checkDiscussion(h, first.page, cass);

  const second = await preparePage(h, person, OWNER, "product/alpha/section_01.md");
  await newRoom(second.page);
  await post(bo, "@claude Review the glossary heading.");
  // A turn names whose message it answers; Cass sees Bo's turn begin in the shared room.
  await line(cass, "replying to Bo").waitFor();
  await stop(bo).waitFor();
  await post(second.page, "@claude Open an independent scope room.");
  await stop(second.page).waitFor();
  assert.ok(await stop(bo).isVisible(), "both rooms have an active turn at the same time");
  await Promise.all([reply(bo, "Bo's room review is complete."), reply(second.page, SECOND_REPLY)]);
  const otherRoom = second.snapshots.at(-1);
  assert.ok(otherRoom?.id, "the second opening tab received its room snapshot");
  assert.notEqual(otherRoom.id, room.id, "each turn ran in a different room");
  const prompts = h.fakeClaudePrompts();
  assert.equal(prompts.length, 3, "the openings and Bo's addressed post each start one turn");
  assert.match(prompts[1].prompt, /Review the glossary heading\./);
  assert.notEqual(prompts[1].session, prompts[2].session, "each room has its own Claude session");
  await shot(second.page, "parallel-rooms");
}

async function checkWaiting(ada, bo) {
  await post(ada, "@claude Hold the only turn slot for the glossary.");
  await stop(ada).waitFor();
  await post(bo, "@claude Take the slot after the glossary.");
  await line(bo, WAITING).waitFor();
  assert.equal(await stop(bo).count(), 0, "the scope turn waits for the glossary turn");
  await reply(ada, "The glossary released the turn slot.");
  await reply(bo, "The scope room took the turn slot.");
  await line(bo, WAITING).waitFor({ state: "hidden" });
}

function refill(page, text) {
  return page.waitForFunction(
    (expected) => document.querySelector('aside[aria-label="Chat"] textarea')?.value === expected,
    text,
  );
}

async function endRoom(page) {
  let nativeMessage;
  const confirmNative = async (dialog) => {
    nativeMessage = dialog.message();
    await dialog.accept();
  };
  page.once("dialog", confirmNative);
  try {
    await button(page, "End chat").click();
    if (nativeMessage !== undefined) {
      assert.match(nativeMessage, /End this chat/);
    } else {
      const confirmation = page.getByRole("alertdialog").or(page.getByRole("dialog"));
      await confirmation.getByRole("button", { name: "End chat", exact: true }).click();
    }
  } finally {
    page.off("dialog", confirmNative);
  }
}

async function checkStopAndEnd(ada, bo, cass, shot) {
  const forAda = "@claude Check the glossary links.";
  const forBo = "@claude Check the glossary spelling.";
  await post(ada, "@claude Keep reading until Cass stops this turn.");
  await stop(cass).waitFor();
  await post(ada, forAda);
  await post(bo, forBo);
  await line(cass, forAda).first().waitFor();
  await line(cass, forBo).first().waitFor();
  await stop(cass).click();
  await line(cass, "Stopped by Cass").waitFor();
  await Promise.all([refill(ada, forAda), refill(bo, forBo)]);
  assert.equal(await message(cass).inputValue(), "", "Cass receives neither author's text");
  await shot(cass, "stopped-by-commenter");

  await endRoom(ada);
  await line(cass, "Ended by Ada").waitFor({ timeout: TURN_TIMEOUT_MS });
  await shot(cass, "ended-room");
}

async function checkCappedRooms(h, { person, shot }) {
  const ada = await preparePage(h, person, OWNER, "product/alpha/index.md");
  await startFirstChat(ada.page);
  await post(ada.page, "@claude Open the capped glossary room.");
  await reply(ada.page, FIRST_REPLY);
  const room = ada.snapshots.at(-1);
  const bo = (await preparePage(h, person, EDITOR)).page;
  const cass = (await preparePage(h, person, COMMENTER)).page;
  await joinRoom(bo, room, FIRST_REPLY);
  await joinRoom(cass, room, FIRST_REPLY);

  const scope = (await preparePage(h, person, EDITOR, "product/alpha/section_01.md")).page;
  await newRoom(scope);
  await post(scope, "@claude Open the capped scope room.");
  await reply(scope, SECOND_REPLY);
  await checkWaiting(ada.page, scope);
  await checkStopAndEnd(ada.page, bo, cass, shot);
  const prompts = h.fakeClaudePrompts();
  assert.equal(prompts.length, 6, "Stop returns both pending posts before the closing turn");
}

async function grantParticipants(h) {
  await grantRole(h, "bo", "editor");
  await grantRole(h, "cass", "commenter");
}

export default async function (h) {
  await grantParticipants(h);
  await withLiveJourney(h, "rooms-parallel", (pages) => checkParallelRooms(h, pages));

  const capped = await startHosted({
    ...options,
    config: { ...options.config, claude_turns: 1 },
    script: [
      { reply: FIRST_REPLY },
      { reply: SECOND_REPLY },
      { reply: "The glossary released the turn slot.", delayMs: LONG_TURN_MS },
      { reply: "The scope room took the turn slot." },
      { reply: "Cass did not stop the turn in time.", delayMs: 60_000 },
      { reply: "The glossary closing write is complete." },
    ],
  });
  try {
    await grantParticipants(capped);
    await withLiveJourney(capped, "rooms-capped", (pages) => checkCappedRooms(capped, pages));
  } finally {
    await capped.stop();
  }
}

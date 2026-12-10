// J4 (the chat knows the page), J5 (start a new feature) and `two chats on one feature` of
// web/scripts/plan-journeys.mjs. Run directly (`node plan-journeys-chat.mjs before|after`), it
// prints the scripted responder's replies for that phase of the last one.
//
// Selectors the chat-redesign stage must honour (chat-redesign.md, Panel behaviour):
//   context line   [aria-label^="Viewing "]            (reads "About section_05")
//   dismiss        button named "Dismiss context"
//   prompts        [aria-label="Suggested prompts"]    (buttons that fill the composer)
//   composer       aside[aria-label="Chat"] textarea
// None of them exists before that stage; J4 prints PENDING until the context line does.

import { pathToFileURL } from "node:url";
import { showChatList } from "./hosted/live-kit.mjs";
import {
  NO_TMUX,
  Pending,
  ROOT,
  SECTION_5,
  blockedBy,
  chatEnded,
  chatFrames,
  clickSpineRow,
  fakeClaudePids,
  killSockets,
  newSockets,
  pathOf,
  planSockets,
  until,
  visit,
} from "./plan-journeys-kit.mjs";

// J4, J5 ----------------------------------------------------------------------------------------

const chat = (page) => page.locator('aside[aria-label="Chat"]');
const lineOf = (page) => page.locator('[aria-label^="Viewing "]').first();
const composerOf = (page) => chat(page).locator("textarea").first();

async function contextNow(page) {
  return {
    label: await lineOf(page).getAttribute("aria-label"),
    text: await lineOf(page).innerText(),
  };
}

const postsOf = (frames) => chatFrames(frames).filter((frame) => frame.command === "post");

async function sendTyped(env, text) {
  const { page, frames } = env;
  await composerOf(page).fill(text);
  const send = chat(page).getByRole("button", { name: "Send", exact: true });
  const blocked = await blockedBy(page, send);
  if (blocked !== null) throw new Error(`Send is blocked: ${blocked}`);
  const before = postsOf(frames).length;
  await send.click();
  await until("a post from Send", () => postsOf(frames).length > before);
  return postsOf(frames).at(-1);
}

async function j4Context(env) {
  const { page, origin, shot } = env;
  await visit(page, origin, `${ROOT}/product/section_05`);
  if ((await page.locator('[aria-label^="Viewing "]').count()) === 0) {
    throw new Pending('chat context line ([aria-label^="Viewing "]) not built yet (chat-redesign)');
  }
  await lineOf(page).waitFor();
  const here = await contextNow(page);
  if (![here.label, here.text].every((s) => s?.includes("section_05"))) {
    throw new Error(`the context line does not name section_05: ${JSON.stringify(here)}`);
  }
  await shot(page, "context-section-05");
  if ((await clickSpineRow(page, (href) => href.includes("/metaplan"))) === false) {
    await visit(page, origin, `${ROOT}/metaplan`);
  }
  await page.waitForFunction(
    (was) => document.querySelector('[aria-label^="Viewing "]')?.getAttribute("aria-label") !== was,
    here.label,
  );
  await shot(page, "context-metaplan");
}

async function j4Prompts(env) {
  const { page, origin, frames, shot } = env;
  await visit(page, origin, `${ROOT}/product/section_05`);
  const sockets = planSockets();
  const sent = postsOf(frames).length;
  const prompt = page.locator('[aria-label="Suggested prompts"] button').first();
  if ((await prompt.count()) === 0) throw new Error("no Suggested prompts on section_05");
  await prompt.click();
  if ((await composerOf(page).inputValue()) === "")
    throw new Error("a prompt did not fill the composer");
  if (postsOf(frames).length !== sent || newSockets(sockets).length) {
    throw new Error("clicking a prompt started a session");
  }
  await shot(page, "prompt-filled");
}

/** The session is up when tmux has a new socket and the fake claude runs more than before. */
async function sessionUp(before, claudes) {
  await until("a new tmux socket for the session", () => newSockets(before).length > 0, 20_000);
  await until("the fake claude to start", () => fakeClaudePids().length > claudes, 20_000);
}

async function j4Send(env, before, claudes) {
  const first = await sendTyped(env, "Journey check: which sections does this touch?");
  // A room post offers the page being read as `viewed`, apart from the attachments.
  if (first.viewed?.path !== SECTION_5) {
    throw new Error(
      `the first message viewed ${first.viewed?.path ?? "no page"}, not ${SECTION_5}`,
    );
  }
  if (!env.tmuxOk) return;
  await sessionUp(before, claudes);
  await env.shot(env.page, "session-started");
}

async function j4Dismiss(env) {
  const { page, shot } = env;
  await clickSpineRow(page, (href) => href.endsWith("/product/section_06"));
  await lineOf(page).waitFor();
  await page.getByRole("button", { name: "Dismiss context" }).click();
  const second = await sendTyped(env, "Journey check: and this one?");
  if (second.viewed || (second.attachments ?? []).length) {
    throw new Error("a dismissed context still sent the page");
  }
  await shot(page, "dismissed-sent");
}

export async function j4(env) {
  await j4Context(env);
  await j4Prompts(env);
  const before = planSockets();
  const claudes = fakeClaudePids().length;
  const sent = postsOf(env.frames).length;
  try {
    await j4Send(env, before, claudes);
    if (!env.tmuxOk) {
      throw new Pending(
        `${NO_TMUX}; the context, prompt and attachment steps passed, the session and dismissal steps did not run`,
      );
    }
    await j4Dismiss(env);
  } finally {
    // End the chat J4 started, so J5 counts its own session: kill its tmux.
    // Without tmux no session started, and an unscoped scan would reach the operator's sockets.
    if (env.tmuxOk) killSockets(newSockets(before));
    await until("the fake claude to exit", () => fakeClaudePids().length <= claudes).catch(
      () => {},
    );
    // Wait until the server reports the chat over. A chat that never ends must not replace the
    // Pending or the real error thrown above.
    if (postsOf(env.frames).length > sent) {
      await until("the server to end the chat", chatEnded, 20_000).catch(() => {});
    }
  }
  return "context, prompts, attachment and dismissal";
}

export async function j5(env) {
  const { page, origin, frames, shot } = env;
  await visit(page, origin, "/");
  if (pathOf(page.url()) !== "/")
    await page.getByRole("link", { name: "Loom planner home" }).click();
  const start = page.getByRole("link", { name: "Start a conversation" });
  if ((await start.count()) === 0)
    throw new Error("home has no Start a conversation link (authoring blocked?)");
  await start.click();
  await page.waitForURL((u) => u.pathname === "/new");
  const composer = page.getByRole("textbox", { name: /What do you want to build/ });
  await composer.focus();
  if (!(await composer.evaluate((el) => el === document.activeElement)))
    throw new Error("/new composer is not focusable");
  await composer.fill("Journey check: a feature that lists my reading.");
  await shot(page, "new-typed");
  const before = planSockets();
  const claudes = fakeClaudePids().length;
  const sent = chatFrames(frames).length;
  await page.getByRole("button", { name: /^Start( the conversation)?$/ }).click();
  await until("a chat start command", () => chatFrames(frames).length > sent);
  if (!env.tmuxOk) throw new Pending(`${NO_TMUX}; the composer and start command passed`);
  await sessionUp(before, claudes);
  await shot(page, "session-started");
}

// two chats on one feature ------------------------------------------------------------------------

// Operator steps 1 to 5 of the solo plan, on a planner whose `claude` is the hosted kit's scripted
// responder. scripts/plan-journeys.sh restarts that planner between the two phases.

const TURN_TIMEOUT_MS = 30_000;
const FIRST = { message: "Alpha: what does the product cover?", reply: "Alpha reply one." };
const SECOND = { message: "Beta: what is still open?", reply: "Beta reply two." };
const FOLLOW_UP = { message: "Alpha again: and after that?", reply: "Alpha reply three." };
const RESTARTED = { message: "Alpha after the restart: still there?", reply: "Reply four." };
// Ending a chat asks Claude for its closing write, which is a turn of its own.
const CLOSING = "Closing notes for the second chat are written.";

/** The responder's turns. The script restarts the count with the planner (`after`). */
function responderScript(phase) {
  const turns = {
    before: [FIRST.reply, SECOND.reply, FOLLOW_UP.reply, CLOSING],
    after: [RESTARTED.reply],
  };
  if (!Object.hasOwn(turns, phase)) throw new Error(`no responder script for phase ${phase}`);
  return turns[phase].map((reply) => ({ reply }));
}

const boxOf = (page) => chat(page).getByRole("textbox", { name: "Message", exact: true });
const chatButton = (page, name) => chat(page).getByRole("button", { name, exact: true });
const words = (page, text) => chat(page).getByText(text, { exact: true }).first();
const liveRows = (page) =>
  chat(page)
    .getByRole("list", { name: "Feature chats", exact: true })
    .locator(":scope > li:not(.chat-list-ended) button");
const endedRows = (page) =>
  chat(page)
    .getByRole("list", { name: /^Ended/ })
    .getByRole("button");

const shows = (page, text) => words(page, text).waitFor({ timeout: TURN_TIMEOUT_MS });

async function say(page, { message, reply }) {
  await boxOf(page).fill(message);
  const send = chatButton(page, "Send");
  const blocked = await blockedBy(page, send);
  if (blocked !== null) throw new Error(`Send is blocked: ${blocked}`);
  await send.click();
  await shows(page, message);
  await shows(page, reply);
}

async function reads(page, turns) {
  for (const { message, reply } of turns) {
    await shows(page, message);
    await shows(page, reply);
  }
}

async function endOpenChat(page) {
  let native = false;
  const accept = (dialog) => {
    native = true;
    return dialog.accept();
  };
  page.once("dialog", accept);
  try {
    await chatButton(page, "End chat").click();
    if (!native) {
      const confirmation = page.getByRole("alertdialog").or(page.getByRole("dialog"));
      await confirmation.getByRole("button", { name: "End chat", exact: true }).click();
    }
  } finally {
    page.off("dialog", accept);
  }
}

/** An ended chat is read, and offers no box; New chat stays in the bar. */
async function readsEnded(page) {
  await showChatList(page);
  await endedRows(page).first().click();
  await reads(page, [SECOND]);
  await chatButton(page, "New chat").waitFor();
  if ((await boxOf(page).count()) !== 0) throw new Error("an ended chat still draws a message box");
}

async function startTwoChats({ page, shot }) {
  await words(page, "Your first message starts the chat.").waitFor();
  await say(page, FIRST);
  await showChatList(page);
  await chatButton(page, "New chat").click();
  await say(page, SECOND);
  await shot(page, "second-chat");
  await showChatList(page);
  await liveRows(page).filter({ hasText: SECOND.reply }).waitFor();
  await shot(page, "two-chats-listed");
  await liveRows(page).filter({ hasText: FIRST.reply }).click();
  await reads(page, [FIRST]);
  await say(page, FOLLOW_UP);
  await shot(page, "follow-up");
}

async function endSecondChat({ page, shot }) {
  await showChatList(page);
  await liveRows(page).filter({ hasText: SECOND.reply }).click();
  await reads(page, [SECOND]);
  await endOpenChat(page);
  await showChatList(page);
  await endedRows(page).first().waitFor({ timeout: TURN_TIMEOUT_MS });
  const live = await liveRows(page).count();
  if (live !== 1) throw new Error(`${live} chats are listed as not ended, expected the first one`);
  await shot(page, "second-ended");
  await readsEnded(page);
  await shot(page, "ended-read-only");
}

async function otherBrowserReads({ page, shot }) {
  await liveRows(page).first().click();
  await reads(page, [FIRST, FOLLOW_UP]);
  await until("a disabled message box", async () => !(await boxOf(page).isEditable()));
  await words(page, /holds authoring/).waitFor();
  await shot(page, "other-browser-first-chat");
  await readsEnded(page);
  await shot(page, "other-browser-ended-chat");
}

/** `env.second` opens a page of an independent browser context on the same launch URL. */
async function twoChatsBefore(env) {
  await visit(env.page, env.origin, `${ROOT}/product`);
  await startTwoChats(env);
  await endSecondChat(env);
  await env.second(async ({ page, origin }) => {
    await visit(page, origin, `${ROOT}/product`);
    await otherBrowserReads({ page, shot: env.shot });
  });
  return "two chats ran side by side, one ended and stayed listed, a second browser only read";
}

async function twoChatsAfter({ page, origin, shot }) {
  await visit(page, origin, `${ROOT}/product`);
  await liveRows(page).first().waitFor();
  await endedRows(page).first().waitFor();
  const [live, ended] = [await liveRows(page).count(), await endedRows(page).count()];
  if (live !== 1 || ended !== 1) {
    throw new Error(
      `after the restart ${live} chats are open and ${ended} ended, expected 1 and 1`,
    );
  }
  await shot(page, "listed-after-restart");
  await liveRows(page).first().click();
  await reads(page, [FIRST, FOLLOW_UP]);
  await say(page, RESTARTED);
  await shot(page, "answered-after-restart");
  return "two chats ran side by side, one ended and stayed listed, a second browser only read, and both were there after a restart";
}

export async function twoChats(env) {
  if (!env.tmuxOk) throw new Pending(`${NO_TMUX}; no chat can start`);
  return env.phase === "before" ? twoChatsBefore(env) : twoChatsAfter(env);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  console.log(JSON.stringify(responderScript(process.argv[2])));
}

// Pending permission cards in short panels and sheets, for chat-layout-test.mjs: Allow and Deny are
// in view as the card opens, every control and both ends of the request are reachable the way a
// reader reaches them, by scrolling containers that scroll, and no card holds empty space.
// Room cards are pinned under the log, with the "New activity" pill shown over it; a session's
// card stands inside the log.

import { join } from "node:path";

import { openChat, SCENARIOS, settle } from "./chat-layout-kit.mjs";

const FEATURE = "demo";
const ROOM = "c1";
const AT = "2026-12-05T10:00:00Z";
const LOCAL = { id: "local", display_name: "Ada" };
const URL_TEXT = "https://docs.example.com/reference/" + "a-rather-long-path-segment/".repeat(6);

const lines = (count, text) => Array.from({ length: count }, (_, i) => text + " " + i).join("\n");

const CARDS = {
  fetch: {
    tool: "WebFetch",
    input: { url: URL_TEXT, prompt: lines(14, "Summarise the part about sessions, item") },
    fetch: { url: URL_TEXT, host: "docs.example.com", listable: true, matched: null, rule: null },
  },
  bash: {
    tool: "Bash",
    input: { command: lines(80, "cargo test --test plan_session_bridge_e2e") },
  },
  "bash-short": {
    tool: "Bash",
    input: { command: "ls -la" },
  },
  edit: {
    tool: "Edit",
    input: {
      file_path: "doc/plans/PLAN-bridge.md",
      old_string: lines(60, "the old sentence"),
      new_string: lines(60, "the new sentence"),
    },
  },
};

function permission(name, id) {
  const { tool, input, fetch = null } = CARDS[name];
  return {
    type: "permission",
    id: "permission-" + id,
    request_id: id,
    tool,
    input: JSON.stringify(input, null, 2),
    status: "pending",
    deny_reason: null,
    note: null,
    expires_at: "2099-01-01T00:00:00Z",
    fetch,
  };
}

function sessionScenario(name) {
  const frames = SCENARIOS.decision();
  const last = frames.turns.at(-1);
  last.items = [...last.items.slice(0, -1), permission(name, "request-1")];
  return frames;
}

function message(seq) {
  return {
    id: "m" + seq,
    chat: ROOM,
    seq,
    author: LOCAL,
    text: "A note for the plan, number " + seq,
    attachments: [],
    to_claude: false,
    note: null,
    state: "posted",
    turn: null,
    at: AT,
  };
}

function roomFrames(names) {
  const chat = {
    id: ROOM,
    feature: FEATURE,
    name: "Planning",
    offer: null,
    state: "working",
    people: [LOCAL],
    started_by: LOCAL,
    started_at: AT,
    last_message_at: AT,
    last_message: null,
    ended_by: null,
    ended_at: null,
  };
  const prompts = names.map((name, i) => ({
    chat: ROOM,
    request_id: "request-" + (i + 1),
    turn: "t1",
    asker: LOCAL,
    card: permission(name, "request-" + (i + 1)),
    answer: null,
    answered_by: null,
    note: null,
  }));
  return {
    list: { frame: "room", room: "list", feature: FEATURE, chats: [chat] },
    snapshot: {
      frame: "room",
      room: "snapshot",
      chat,
      messages: Array.from({ length: 24 }, (_, i) => message(i + 1)),
      turns: [],
      queue: [],
      prompts,
      returned: [],
    },
  };
}

const VIEWPORTS = [
  [1440, 900],
  [1296, 500],
  [1296, 360],
  [390, 600],
  [390, 420],
];

/** A reader at the top of a log that a new message reaches: the "New activity" pill shows. */
async function showPill(page, room) {
  await page.evaluate(() => {
    document.querySelector(".chat-panel .chat-transcript").scrollTop = 0;
  });
  await settle(page);
  const messages = [...room.snapshot.messages, message(room.snapshot.messages.length + 1)];
  room.push({ ...room.snapshot, messages });
  await page.waitForSelector(".chat-follow", { state: "attached" });
  await settle(page);
}

/** Runs in the page: as the card opens, its first Allow and Deny can be seen and clicked. */
function atRest() {
  const row = document.querySelector(".chat-decision-body > .chat-decision-actions");
  return [...row.querySelectorAll("button")].flatMap((button) => {
    const r = button.getBoundingClientRect();
    const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return button.contains(hit) ? [] : [button.textContent + " is not in view at rest"];
  });
}

/** Runs in the page: a card that shows all of its content ends where the content does. */
function emptyFoot() {
  return [...document.querySelectorAll(".chat-decision-body")].flatMap((body) => {
    if (body.scrollHeight > body.clientHeight + 1) return [];
    const last = body.lastElementChild.getBoundingClientRect();
    const padding = parseFloat(getComputedStyle(body).paddingBottom);
    const blank = body.getBoundingClientRect().bottom - last.bottom - padding;
    return blank > 2 ? [Math.round(blank) + "px empty under the card's content"] : [];
  });
}

/** Runs in the page: the pill lies on no card, wherever the room's frame is scrolled. */
function pillOnCard() {
  const frame = document.querySelector(".chat-room-frame");
  const pill = frame.querySelector(".chat-follow");
  const found = [];
  const rest = pill.getBoundingClientRect();
  const hit = document.elementFromPoint(rest.left + rest.width / 2, rest.top + rest.height / 2);
  // From 16rem of frame the log keeps room for the pill, however tall the cards are.
  if (frame.clientHeight >= 256 && hit !== pill) found.push("the pill is not in view over the log");
  for (const top of [frame.scrollHeight, 0]) {
    frame.scrollTop = top;
    const p = pill.getBoundingClientRect();
    for (const card of frame.querySelectorAll(":scope > .chat-decision")) {
      const c = card.getBoundingClientRect();
      if (p.top < c.bottom - 1 && p.bottom > c.top + 1)
        found.push("the pill covers a card with the frame at " + frame.scrollTop);
    }
  }
  return found;
}

/** Runs in the page: each end of the first request can be scrolled clear of what lies over it. */
function requestEnds() {
  const box = document.querySelector(".chat-decision-request");
  const chain = [];
  for (let node = box.parentElement; node; node = node.parentElement)
    if (/auto|scroll/.test(getComputedStyle(node).overflowY)) chain.push(node);
  const found = [];
  for (const end of ["top", "bottom"]) {
    box.scrollTop = end === "top" ? 0 : box.scrollHeight;
    const point = () => {
      const r = box.getBoundingClientRect();
      return [r.left + r.width / 2, end === "top" ? r.top + 4 : r.bottom - 4];
    };
    for (const node of chain) node.scrollTop += point()[1] - node.getBoundingClientRect().top - 16;
    if (!box.contains(document.elementFromPoint(...point())))
      found.push(
        "the request's " +
          end +
          " cannot be seen " +
          JSON.stringify({
            p: point().map(Math.round),
            hit: document.elementFromPoint(...point())?.className,
            box: [box.getBoundingClientRect().top, box.getBoundingClientRect().bottom].map(
              Math.round,
            ),
            chain: chain.map((n) => [
              n.className.slice(0, 20),
              Math.round(n.getBoundingClientRect().top),
              Math.round(n.getBoundingClientRect().bottom),
              Math.round(n.scrollTop),
              n.scrollHeight,
              n.clientHeight,
            ]),
          }),
      );
  }
  box.scrollTop = 0;
  for (const node of chain) node.scrollTop = 0;
  return found;
}

/** Runs in the page: scroll only what a reader could (auto and scroll boxes), then hit test. */
function reach() {
  const panel = document.querySelector(".chat-panel").getBoundingClientRect();
  const scrolls = (node) => /auto|scroll/.test(getComputedStyle(node).overflowY);
  const buttons = [...document.querySelectorAll(".chat-decision :is(button, input)")];
  return buttons.map((button) => {
    const chain = [];
    for (let node = button.parentElement; node; node = node.parentElement)
      if (scrolls(node)) chain.push(node);
    for (const node of chain) {
      const box = node.getBoundingClientRect();
      const own = button.getBoundingClientRect();
      node.scrollTop += own.top + own.height / 2 - (box.top + box.height / 2);
    }
    const r = button.getBoundingClientRect();
    const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return {
      name: button.textContent || "the note field",
      inside: r.top >= panel.top - 1 && r.bottom <= panel.bottom + 1 && r.bottom <= innerHeight + 1,
      hit: button.contains(hit),
    };
  });
}

/** Runs in the page: every box that cuts its content off scrolls, and a request box is named. */
function cuts() {
  const found = [];
  for (const card of document.querySelectorAll(".chat-decision")) {
    for (const node of [card, ...card.querySelectorAll("div, pre")]) {
      const over = node.scrollHeight > node.clientHeight + 1;
      const style = getComputedStyle(node).overflowY;
      if (over && style === "hidden") found.push("clipped " + node.className);
      const request = node.classList.contains("chat-decision-request");
      if (over && request && (node.tabIndex !== 0 || !node.getAttribute("aria-label")))
        found.push("unreachable by keyboard " + node.className);
    }
  }
  return found;
}

async function openCase(browser, origin, { viewport, room, card }) {
  if (!room) return openChat(browser, origin, { viewport, scenario: sessionScenario(card[0]) });
  const frames = roomFrames(card);
  const chat = await openChat(browser, origin, {
    viewport,
    scenario: "empty",
    route: "/f/" + FEATURE,
    draft: null,
    room: frames,
  });
  await showPill(chat.page, frames);
  return chat;
}

const PERMISSION_CASES = VIEWPORTS.flatMap(([width, height]) =>
  [
    { room: false, card: ["fetch"] },
    { room: true, card: ["fetch"] },
    { room: true, card: ["bash"] },
    { room: true, card: ["bash-short"] },
    { room: true, card: ["edit"] },
    { room: true, card: ["fetch", "bash"] },
  ].map((one) => ({ ...one, viewport: { width, height } })),
);

/** Runs in the page: from 19rem of column the card leaves the composer's Send in view. */
function sendInView() {
  const column = document.querySelector(".chat-panel").getBoundingClientRect();
  const send = document.querySelector(".chat-composer-send button")?.getBoundingClientRect();
  if (!send || column.height < 304) return true;
  return send.top >= column.top - 1 && send.bottom <= Math.min(column.bottom, innerHeight) + 1;
}

/** What holds as the card opens, before anything but the check itself has scrolled. */
async function asOpened(page, room) {
  const checks = room ? [atRest, emptyFoot, pillOnCard, requestEnds] : [emptyFoot, requestEnds];
  const found = [];
  for (const check of checks) found.push(...(await page.evaluate(check)));
  return found;
}

/** Failures of one opened card, before and after its deny-note form is opened. */
async function inspect(page, label, room) {
  const failures = (await asOpened(page, room)).map((found) => label + ": " + found);
  for (const state of ["asking", "deny note"]) {
    if (state === "deny note") {
      await page
        .locator(".chat-decision button", { hasText: /^Deny$/ })
        .first()
        .click();
      await settle(page);
    }
    const buttons = await page.evaluate(reach);
    if (!buttons.length) failures.push(label + " " + state + ": no buttons");
    for (const { name, inside, hit } of buttons)
      if (!inside || !hit) failures.push(label + " " + state + ": cannot reach " + name);
    for (const found of await page.evaluate(cuts))
      failures.push(label + " " + state + ": " + found);
  }
  return failures;
}

export async function checkPermissionCards(browser, origin, shots) {
  const failures = [];
  for (const one of PERMISSION_CASES) {
    const { width, height } = one.viewport;
    const label = [one.room ? "room" : "session", ...one.card, width + "x" + height].join(" ");
    const chat = await openCase(browser, origin, one);
    if (shots)
      await chat.page.screenshot({ path: join(shots, label.replaceAll(" ", "-") + ".png") });
    if (!(await chat.page.evaluate(sendInView))) failures.push(label + ": Send is out of view");
    failures.push(...(await inspect(chat.page, label, one.room)));
    failures.push(...chat.errors.map((error) => label + ": page error: " + error));
    await chat.close();
  }
  return { failures, checked: PERMISSION_CASES.length };
}

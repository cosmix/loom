// The planner's chat in a real browser with no server behind it: Vite serves `web/src`, the REST
// routes answer from `src/plan/api/fixtures`, and the plan socket is played by this file. Used by
// chat-layout-test.mjs, which measures the panel at short window heights.

import { readFileSync } from "node:fs";
import { chromium } from "playwright-core";
import { createServer } from "vite";

const fixture = (name) =>
  JSON.parse(
    readFileSync(new URL(`../src/plan/api/fixtures/${name}.json`, import.meta.url), "utf8"),
  );

const PROJECT_KEY = "chat-layout";
const REST = {
  "/api/server": () => ({ ...fixture("server-info"), project_key: PROJECT_KEY, read_only: [] }),
  "/api/tree": () => fixture("files-tree"),
  "/api/pressure/options": () => fixture("pressure-options"),
  "/api/run/state": () => fixture("run-state"),
  "/api/summaries/panel": () => fixture("summary-panel"),
};

const PROSE = [
  "The bridge keeps one session per project and replays its transcript to every tab that joins.",
  "A tab that falls behind asks for a snapshot; the server answers with the turns it holds and the queue.",
  "Nothing is written to the plan until you settle the section, so a refused edit leaves the file as it was.",
].join(" ");

/** A multi-line draft with more attachment rows than the composer shows at once. */
export const DRAFT = {
  text: Array.from(
    { length: 9 },
    (_, i) => `Line ${i + 1} of a draft the user is still writing`,
  ).join("\n"),
  attachments: Array.from({ length: 6 }, (_, i) => ({
    kind: "file",
    id: `file-${i}`,
    name: `notes-${i}.md`,
    media_type: "text/markdown",
    bytes: 2048 * (i + 1),
  })),
};

function helloFrame(more) {
  const hello = fixture("hello");
  return {
    ...hello,
    ...more,
    server: { ...hello.server, project_key: PROJECT_KEY, read_only: [] },
    presence: { entries: [] },
    authoring: { holder: { ...hello.you, away_since: null, frees_at: null } },
  };
}

function turns(count) {
  const [base] = fixture("chat-snapshot").turns;
  return Array.from({ length: count }, (_, i) => ({
    ...base,
    id: `t${i}`,
    started_at: new Date(Date.UTC(2026, 9, 17, 8, i)).toISOString(),
    open: false,
    changed_files: [],
    summaries_rebuilding: [],
    items: [
      {
        type: "user",
        id: `u${i}`,
        text: `Question ${i + 1}: how does the bridge recover?`,
        attachments: [],
        delivery: "delivered",
        origin: null,
        command: null,
      },
      { type: "text", id: `a${i}`, markdown: `${PROSE}\n\n${PROSE}` },
    ],
  }));
}

function pendingPermission() {
  return {
    type: "permission",
    id: "permission-1",
    request_id: "request-1",
    tool: "Bash",
    input: JSON.stringify(
      { command: "cargo test --test plan_session_bridge_e2e", description: "Run the bridge tests" },
      null,
      2,
    ),
    status: "pending",
    deny_reason: null,
    note: null,
    expires_at: "2099-01-01T00:00:00Z",
    fetch: null,
  };
}

/**
 * The chat state the layout is checked against: a long idle transcript, a session waiting on a
 * permission with a queue, no session at all (the empty state), and a pressure run (`run`, sent
 * as its own `pressure_run` frame) whose feed stands in the transcript's place.
 */
export const SCENARIOS = {
  long() {
    const base = fixture("chat-snapshot");
    return { session: { ...base.session, state: "idle", queued: 0 }, turns: turns(12), queue: [] };
  },
  decision() {
    const base = fixture("chat-snapshot");
    const all = turns(6);
    const last = all.at(-1);
    last.open = true;
    last.items.push(pendingPermission());
    const queue = Array.from({ length: 4 }, (_, i) => ({
      id: `queued-${i}`,
      first_line: `Queued message ${i + 1}`,
      text: `Queued message ${i + 1}\nwith a second line`,
    }));
    return {
      session: { ...base.session, state: "permission", queued: queue.length },
      turns: all,
      queue,
    };
  },
  empty() {
    return { session: null, turns: [], queue: [] };
  },
  pressure() {
    const base = fixture("chat-snapshot");
    const run = fixture("pressure-run");
    const session = {
      ...base.session,
      id: run.steps[0].session_id,
      kind: "pressure",
      state: "idle",
      queued: 0,
    };
    return { session, turns: [], queue: [], run };
  },
};

/** The chat column, wherever it is mounted: the panel (docked or in the sheet) or the kickoff. */
const COLUMN = ":is(.chat-panel, .kickoff-transcript)";

/** Vite on `web/src` in plan mode, on a free port. */
export async function startPlanner() {
  const server = await createServer({
    mode: "plan",
    logLevel: "error",
    server: { port: 0, open: false, proxy: {} },
  });
  await server.listen();
  return { origin: server.resolvedUrls.local[0].replace(/\/$/, ""), close: () => server.close() };
}

export function launchBrowser() {
  return chromium.launch({
    executablePath: process.env.CHROME_PATH ?? "/usr/bin/google-chrome",
    args: ["--no-sandbox"],
  });
}

function sessionFrame(chat) {
  const snapshot = { ...chat };
  return { type: "chat", frame: "session_snapshot", session_id: chat.session.id, snapshot };
}

/** A feature room: its list answers `list`, and opening the chat answers its snapshot. */
function playRoom(socket, room) {
  room.push = (frame) => socket.send(JSON.stringify({ type: "chat", ...frame }));
  socket.onMessage((data) => {
    const sent = JSON.parse(data);
    if (sent.type !== "chat") return;
    if (sent.command === "list") room.push(room.list);
    if (sent.command === "open") room.push(room.snapshot);
  });
}

async function mockServer(page, origin, frames, { rest, hello, room }) {
  const { run = null, ...chat } = frames;
  // Vite's fallback page is the dashboard; the planner server answers every route with plan.html,
  // a document's own route (`/files/plans/PLAN-a.md`) included.
  await page.route(
    (url) => !url.pathname.startsWith("/api/"),
    (route) =>
      route.request().resourceType() === "document"
        ? route.continue({ url: `${origin}/plan.html` })
        : route.fallback(),
  );
  await page.route(
    (url) => url.pathname.startsWith("/api/"),
    (route) => {
      const url = new URL(route.request().url());
      const reply = rest[url.pathname] ?? REST[url.pathname];
      return route.fulfill({
        status: reply ? 200 : 404,
        contentType: "application/json",
        body: JSON.stringify(reply ? reply(url) : {}),
      });
    },
  );
  await page.routeWebSocket(
    (url) => url.pathname === "/ws",
    (socket) => {
      if (room) playRoom(socket, room);
      socket.send(JSON.stringify(helloFrame(hello)));
      // A scenario with no session plays no frame: the panel starts with none.
      if (chat.session) socket.send(JSON.stringify(sessionFrame(chat)));
      if (run) socket.send(JSON.stringify({ type: "pressure_run", ...run }));
    },
  );
}

/** The kickoff conversation of the fixture's session: the chat column on the page, with no panel. */
export const KICKOFF = `/new?session=${fixture("chat-snapshot").session.id}`;

/** What the column shows once a scenario's frames have arrived. */
function shownBody(frames) {
  if (frames.run) return ".pressure-feed .pressure-rail";
  return frames.session ? ".chat-transcript .chat-turn" : ".chat-empty";
}

/**
 * Open `route` with the chat showing `scenario` (a name in `SCENARIOS`, or frames of the same
 * shape) and the saved draft in the composer; `draft: null` leaves the composer empty. On a panel
 * route below 1296px (81rem) the chat is a sheet, opened here from the header's Chat button. `storage`
 * seeds more of localStorage (a theme), `rest` answers more routes, each from the request URL,
 * and `hello` replaces fields of the hello frame (the project's plans).
 */
export async function openChat(
  browser,
  origin,
  {
    viewport,
    scenario,
    draft = DRAFT,
    route = "/files",
    storage = {},
    rest = {},
    hello = {},
    room,
  },
) {
  const frames = typeof scenario === "string" ? SCENARIOS[scenario]() : scenario;
  const context = await browser.newContext({ viewport, reducedMotion: "reduce" });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const seeded = { ...storage };
  if (draft) seeded[`loom-plan:${PROJECT_KEY}:draft`] = JSON.stringify(draft);
  await context.addInitScript((entries) => {
    for (const [key, value] of entries) localStorage.setItem(key, value);
  }, Object.entries(seeded));
  await mockServer(page, origin, frames, { rest, hello, room });
  await page.goto(origin + route, { waitUntil: "load" });
  if (route !== KICKOFF && viewport.width < 1296) await page.click("[data-chat-sheet-trigger]");
  if (room) await page.locator("button", { hasText: room.list.chats[0].name }).click();
  // An ended run's composer is the ended line, with no field to wait for.
  if (!frames.run?.ended) await page.waitForSelector(`${COLUMN} .chat-composer-field`);
  await page.waitForSelector(room ? ".chat-decision button" : shownBody(frames));
  await page.evaluate(() => document.fonts.ready);
  await settle(page);
  return { page, errors, close: () => context.close() };
}

/** Two frames: a resize observer answers a layout change in the frame after it. */
export function settle(page) {
  return page.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
  );
}

/**
 * The boxes the layout rules are about, in viewport pixels, with what each one holds beyond its
 * own height. Runs in the page.
 */
export function measure() {
  const box = (node) => {
    if (!node) return null;
    const r = node.getBoundingClientRect();
    return {
      top: Math.round(r.top),
      bottom: Math.round(r.bottom),
      left: Math.round(r.left),
      right: Math.round(r.right),
      height: Math.round(r.height),
      scrollHeight: node.scrollHeight,
      clientHeight: node.clientHeight,
      scrollTop: Math.round(node.scrollTop),
    };
  };
  const column = document.querySelector(".chat-panel, .kickoff-transcript");
  const one = (selector) => box(column.querySelector(selector));
  return {
    viewport: { width: innerWidth, height: innerHeight },
    page: { scrollHeight: document.documentElement.scrollHeight },
    column: box(column),
    head: one(".chat-panel-top, .kickoff-head"),
    body: one(".chat-transcript-frame, .pressure-feed-frame, .chat-empty"),
    log: one(".chat-transcript, .pressure-feed"),
    rail: one(".pressure-rail"),
    composer: one(".chat-composer"),
    box: one(".chat-composer-box"),
    field: one(".chat-composer-field"),
    send: one(".chat-composer-send button"),
    decision: one(".chat-decision"),
  };
}

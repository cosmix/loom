// Screenshots of the settle confirmation, in a real browser with no server behind it: a local
// document with a My call and an open question, and a hosted one whose reviews hold a stale
// approval, requested changes and open threads, each wide (the popover) and narrow (the sheet).
//
// Usage: bun web/scripts/settle-confirm-shots.mjs <out-dir>
// Vite serves `web/src`; the REST routes answer from `src/plan/api/fixtures`
// (`chat-layout-kit.mjs`). Exit 1 on a page error.

import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { launchBrowser, settle, startPlanner } from "./chat-layout-kit.mjs";

const fixture = (name) =>
  JSON.parse(
    readFileSync(new URL(`../src/plan/api/fixtures/${name}.json`, import.meta.url), "utf8"),
  );

const DOC = "doc/product/demo/section_02.md";
const ROUTE = "/f/demo/source/product/demo/section_02.md";
const TEXT = [
  "# Beta",
  "",
  "## Coverage",
  "",
  "Every heading is covered or a gap, and a gap is named in the ledger. (My call.)",
  "",
  "## Open questions",
  "",
  "- Should a dismissed finding come back when its passage changes?",
].join("\n");
const SECTIONS = [
  { level: 2, title: "Coverage", anchor: "coverage", start_line: 3, end_line: 5 },
  { level: 2, title: "Open questions", anchor: "open-questions", start_line: 7, end_line: 9 },
];

const VIEWPORTS = [
  { name: "wide", width: 1440, height: 900 },
  { name: "narrow", width: 390, height: 844 },
];
const person = (id, name) => ({ id, display_name: name });
const reviewer = (id, name, state) => ({
  ...fixture("reviews-settle-preview").reviewers[0],
  person: person(id, name),
  state,
});
const PREVIEW = {
  reviewers: [
    reviewer("p-ada", "Ada Lovelace", "stale"),
    reviewer("p-bo", "Bo Okafor", "changes_requested"),
    reviewer("p-carol", "Carol Danvers-Whitfield", "approved"),
    reviewer("p-dee", "Dee", "requested"),
  ],
  open_threads: 2,
  warnings: [
    "There is a stale approval.",
    "A reviewer has requested changes.",
    "Open threads will stay open after settling.",
  ],
};
const CASES = [
  { name: "local", hosted: false, points: 1 },
  { name: "hosted-reviews", hosted: true, points: 0 },
  { name: "hosted-both", hosted: true, points: 1 },
];
const THEMES = {
  midnight: { scheme: "dark", light: "ledger", dark: "midnight" },
  ledger: { scheme: "light", light: "ledger", dark: "gray" },
};

function trace(scenario) {
  const view = fixture("trace");
  const doc = view.documents.find((entry) => entry.path === DOC);
  Object.assign(doc, {
    settle: "draft",
    my_calls: scenario.points,
    open_questions: scenario.points,
  });
  return view;
}

function server(scenario) {
  const info = scenario.hosted ? fixture("server-info-hosted") : fixture("server-info");
  return { ...info, read_only: [] };
}

/** The hosted features answer with the one feature named `demo` and owned by the reader. */
function ownedFeatures() {
  const view = fixture("features-hosted");
  return { ...view, features: [{ ...view.features[0], name: "demo", role: "owner" }] };
}

function rest(scenario) {
  return {
    "/api/server": () => server(scenario),
    "/api/tree": () => fixture("files-tree"),
    "/api/trace/demo": () => trace(scenario),
    "/api/doc": () => ({ ...fixture("files-doc"), path: DOC, text: TEXT, sections: SECTIONS }),
    "/api/settled-version": () => ({ commit: null }),
    "/api/run/state": () => fixture("run-state"),
    "/api/pressure/options": () => fixture("pressure-options"),
    "/api/summaries/panel": () => fixture("summary-panel"),
    "/api/features": () => ownedFeatures(),
    "/api/reviews/settle-preview": () => PREVIEW,
  };
}

const UNRESOLVED = {
  error: "unresolved",
  message: "unresolved points",
  my_calls: 1,
  open_questions: 1,
};

function helloFrame(scenario) {
  const hello = fixture("hello");
  return {
    ...hello,
    server: { ...server(scenario), read_only: [] },
    presence: { entries: [] },
    authoring: { holder: { ...hello.you, away_since: null, frees_at: null } },
  };
}

async function mock(page, origin, scenario, unanswered) {
  const replies = rest(scenario);
  await page.route(
    (url) => url.pathname.startsWith("/f/"),
    async (route) =>
      route.request().resourceType() === "document"
        ? route.fulfill({ response: await route.fetch({ url: `${origin}/plan.html` }) })
        : route.fallback(),
  );
  await page.route(
    (url) => url.pathname.startsWith("/api/"),
    (route) => {
      const { pathname } = new URL(route.request().url());
      const json = (status, body) =>
        route.fulfill({ status, contentType: "application/json", body: JSON.stringify(body) });
      if (pathname === "/api/settle") return json(409, UNRESOLVED);
      const reply = replies[pathname];
      if (!reply) unanswered.add(pathname);
      return json(
        reply ? 200 : 404,
        reply ? reply() : { error: "not_found", message: "not mocked" },
      );
    },
  );
  await page.routeWebSocket(
    (url) => url.pathname === "/ws",
    (socket) => socket.send(JSON.stringify(helloFrame(scenario))),
  );
}

async function shoot(browser, origin, outDir, { scenario, viewport, theme }) {
  const context = await browser.newContext({ viewport, reducedMotion: "reduce" });
  const page = await context.newPage();
  const errors = [];
  const unanswered = new Set();
  page.on("pageerror", (error) => errors.push(error.message));
  await context.addInitScript(
    (entries) => {
      for (const [key, value] of entries) localStorage.setItem(key, JSON.stringify(value));
    },
    Object.entries({
      "loom:theme": THEMES[theme].scheme,
      "loom:light-variant": THEMES[theme].light,
      "loom:dark-variant": THEMES[theme].dark,
    }),
  );
  await mock(page, origin, scenario, unanswered);
  await page.goto(origin + ROUTE, { waitUntil: "load" });
  const opener = page.getByRole("button", { name: "Mark settled" });
  try {
    await opener.waitFor({ timeout: 8000 });
  } catch {
    await page.screenshot({ path: join(outDir, `stuck-${scenario.name}.png`) });
    throw new Error(
      `no settle button in ${scenario.name}; not mocked: ${[...unanswered].join(" ")}`,
    );
  }
  await opener.click();
  await page.getByRole("dialog", { name: "Settle with open items?" }).waitFor();
  await page.evaluate(() => document.fonts.ready);
  await settle(page);
  const file = join(outDir, `${scenario.name}-${theme}-${viewport.name}.png`);
  await page.screenshot({ path: file });
  await context.close();
  return { file, errors, unanswered: [...unanswered] };
}

async function main() {
  const outDir = process.argv[2];
  if (!outDir) throw new Error("usage: settle-confirm-shots.mjs <out-dir>");
  mkdirSync(outDir, { recursive: true });
  const planner = await startPlanner();
  const browser = await launchBrowser();
  let failed = false;
  try {
    for (const scenario of CASES) {
      for (const viewport of VIEWPORTS) {
        for (const theme of Object.keys(THEMES)) {
          const shot = await shoot(browser, planner.origin, outDir, { scenario, viewport, theme });
          console.log(shot.file);
          for (const error of shot.errors) console.error(`  page error: ${error}`);
          for (const path of shot.unanswered) console.error(`  not mocked: ${path}`);
          failed ||= shot.errors.length > 0;
        }
      }
    }
  } finally {
    await browser.close();
    await planner.close();
  }
  if (failed) process.exit(1);
}

await main();

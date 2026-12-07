// Screenshots of Home's standalone plans section in a real browser with no server behind it:
// closed, open, with plans selected, narrowed by state, narrowed to nothing, and empty, each wide,
// mid and narrow in a light and a dark theme, and a state group hovered and keyboard-focused (wide
// only). It also checks that the title's left edge is the section's, and exits 1 when it is not.
//
// Usage: bun web/scripts/home-shelf-shots.mjs <out-dir> [--browser=firefox] [--themes=ledger,graphite] [--scale=1.25]
// Vite serves `web/src`; the REST routes answer from `src/plan/api/fixtures`
// (`chat-layout-kit.mjs`). The viewports are tall so the whole section stands above the footer.
// `--cases=open,selected` shoots only those; `--scale=1.25` shoots at that device pixel ratio, where
// the state threads have to stay equal in width and gap. Exit 1 on a page error.

import { existsSync, mkdirSync, readdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { chromium, firefox } from "playwright-core";

import { settle, startPlanner } from "./chat-layout-kit.mjs";

const fixture = (name) =>
  JSON.parse(
    readFileSync(new URL(`../src/plan/api/fixtures/${name}.json`, import.meta.url), "utf8"),
  );

const HOUR = 3600 * 1000;
const ago = (hours) => new Date(Date.now() - hours * HOUR).toISOString();

/** Worst cases on purpose: a one-word title, a very long one, an unbroken slug, a missing date. */
const PLANS = [
  ["autonomous-recovery", "running", "Plan: Autonomous recovery of stalled stages", ago(0.4), null],
  ["live-test-lane", "running", "Live test lane", ago(3), "2026-12-01"],
  ["ignored-plan-inputs", "written", "Ignored plan inputs", ago(26), "2026-12-04"],
  [
    "web-host-graft-followthrough",
    "written",
    "Follow the web host graft through the dashboard, the planner shell and every embedded bundle check that still reads the old path",
    ago(50),
    null,
  ],
  ["model-router-hooks", "written", "Model router hooks", ago(96), null],
  ["vm-test-devices", "written", "VM test devices", ago(24 * 9), "2026-11-20"],
  ["planner-chat-guidance", "done", "Planner chat guidance", ago(24 * 12), "2026-11-18"],
  ["loom-ui-mods", "done", "Mods", ago(24 * 16), null],
  ["remove-legacy-codex-lane", "done", "Remove the legacy Codex lane", ago(24 * 21), "2026-11-10"],
  ["fewer-disputes", "done", "Fewer disputes", ago(24 * 30), null],
  ["gate-dedup", "done", "Gate deduplication", ago(24 * 44), "2026-10-19"],
  [
    "portal-token-savings-with-a-slug-long-enough-to-need-cutting-in-its-column",
    "done",
    "Portal token savings",
    ago(24 * 60),
    null,
  ],
  ["scheduler-busy-status", "retired", "Scheduler busy status", ago(24 * 90), null],
  ["test-git-support", "retired", "Test git support", null, null],
].map(([slug, state, title, last_change, pressure_date]) => ({
  slug,
  path: `doc/plans/PLAN-${slug}.md`,
  state,
  title,
  last_change,
  pressure_date,
  has_summary: state !== "retired",
}));

/** A long list: 11 written (4 pressure-tested), 72 done, 1 retired. */
const row = (slug, state, index, pressure_date = null) => ({
  slug,
  path: `doc/plans/PLAN-${slug}.md`,
  state,
  title: slug.replaceAll("-", " "),
  last_change: ago(index + 1),
  pressure_date,
  has_summary: state !== "retired",
});
const CROWD = [
  ...Array.from({ length: 11 }, (_, index) =>
    row(`written-${index}`, "written", index, index % 3 === 0 ? "2026-12-01" : null),
  ),
  ...Array.from({ length: 72 }, (_, index) => row(`done-${index}`, "done", 20 + index)),
  row("retired-0", "retired", 200),
];

const THEMES = {
  ledger: { scheme: "light", light: "ledger", dark: "gray" },
  harbor: { scheme: "light", light: "harbor", dark: "gray" },
  graphite: { scheme: "dark", light: "ledger", dark: "gray" },
  aubergine: { scheme: "dark", light: "ledger", dark: "aubergine" },
  midnight: { scheme: "dark", light: "ledger", dark: "midnight" },
  obsidian: { scheme: "dark", light: "ledger", dark: "obsidian" },
  indigo: { scheme: "dark", light: "ledger", dark: "indigo" },
};

const VIEWPORTS = [
  { name: "wide", width: 1440, height: 2400 },
  { name: "mid", width: 768, height: 2400 },
  { name: "narrow", width: 390, height: 2400 },
];

const open = (page) => page.click(".shelf__toggle");

/** Each case: the plans the project holds and what the reader did before the shot. */
const CASES = [
  { name: "closed", plans: PLANS, act: async () => {} },
  { name: "open", plans: PLANS, act: open },
  {
    name: "selected",
    plans: PLANS,
    act: async (page) => {
      await open(page);
      const boxes = page.locator('.shelf tbody input[type="checkbox"]');
      await boxes.nth(1).check({ force: true });
      await boxes.nth(2).check({ force: true });
    },
  },
  {
    name: "filtered",
    plans: PLANS,
    act: async (page) => {
      // Pressing a group while the section is closed opens it with that state pressed.
      await page.click('.state-ruler button[data-state="written"]');
      await page.hover(".shelf tbody tr:nth-child(2)");
    },
  },
  {
    name: "no-match",
    plans: PLANS,
    act: async (page) => {
      await open(page);
      await page.fill(".shelf input[type=search]", "nothing by this name");
    },
  },
  {
    name: "group-hover",
    plans: PLANS,
    viewports: ["wide"],
    act: (page) => page.hover('.state-ruler button[data-state="written"]'),
  },
  {
    name: "group-focus",
    plans: PLANS,
    viewports: ["wide"],
    act: async (page) => {
      // A key press first, so the browser treats the focus as the keyboard's and draws the ring.
      await page.keyboard.press("Shift");
      await page.focus('.state-ruler button[data-state="running"]');
    },
  },
  { name: "crowd", plans: CROWD, act: async () => {} },
  {
    name: "crowd-filtered",
    plans: CROWD,
    act: (page) => page.click('.state-ruler button[data-state="written"]'),
  },
  { name: "few", plans: PLANS.slice(1, 4), act: open },
  { name: "empty", plans: [], act: async () => {} },
];

/** The Playwright browser cache, or a clear error when there is none to search. */
function browserCache() {
  const cache = join(homedir(), ".cache", "ms-playwright");
  if (!existsSync(cache)) {
    throw new Error(
      `No Playwright browser cache at ${cache}: install a browser with "bunx playwright install chromium" (or firefox), or set CHROME_PATH to a Chromium binary.`,
    );
  }
  return cache;
}

function firefoxPath() {
  const pinned = firefox.executablePath();
  if (existsSync(pinned)) return pinned;
  const cache = browserCache();
  const builds = readdirSync(cache)
    .filter((name) => /^firefox-\d+$/.test(name))
    .sort((a, b) => Number(b.slice(8)) - Number(a.slice(8)));
  return builds.map((name) => join(cache, name, "firefox", "firefox")).find(existsSync);
}

function chromiumPath() {
  if (process.env.CHROME_PATH) return process.env.CHROME_PATH;
  const cache = browserCache();
  const builds = readdirSync(cache)
    .filter((name) => /^chromium_headless_shell-\d+$/.test(name))
    .sort((a, b) => Number(b.slice(24)) - Number(a.slice(24)));
  return builds
    .flatMap((name) => [
      join(cache, name, "chrome-headless-shell-linux64", "chrome-headless-shell"),
      join(cache, name, "chrome-linux", "headless_shell"),
    ])
    .find(existsSync);
}

function launch(name) {
  return name === "firefox"
    ? firefox.launch({ executablePath: firefoxPath() })
    : chromium.launch({ executablePath: chromiumPath(), args: ["--no-sandbox"] });
}

function helloFrame(plans) {
  const hello = fixture("hello");
  return {
    ...hello,
    server: { ...hello.server, read_only: [] },
    presence: { entries: [] },
    authoring: { holder: { ...hello.you, away_since: null, frees_at: null } },
    // With no plans and one feature Home opens that feature; a second one keeps Home on screen.
    checklists:
      plans.length === 0
        ? [...hello.checklists, { ...hello.checklists[0], feature: "second" }]
        : hello.checklists,
    standalone: plans,
    moves: [],
  };
}

const REST = {
  "/api/server": () => ({ ...fixture("server-info"), read_only: [] }),
  "/api/tree": () => fixture("files-tree"),
  "/api/pressure/options": () => fixture("pressure-options"),
  "/api/run/state": () => fixture("run-state"),
  "/api/summaries/panel": () => fixture("summary-panel"),
};

async function mock(page, origin, plans) {
  await page.route(
    (url) => !url.pathname.startsWith("/api/"),
    // Fetched and fulfilled, so the address stays the route's: Firefox shows a continued request's
    // new URL, and the router then has no such page.
    async (route) =>
      route.request().resourceType() === "document"
        ? route.fulfill({ response: await route.fetch({ url: `${origin}/plan.html` }) })
        : route.fallback(),
  );
  await page.route(
    (url) => url.pathname.startsWith("/api/"),
    (route) => {
      const reply = REST[new URL(route.request().url()).pathname];
      return route.fulfill({
        status: reply ? 200 : 404,
        contentType: "application/json",
        body: JSON.stringify(reply ? reply() : {}),
      });
    },
  );
  await page.routeWebSocket(
    (url) => url.pathname === "/ws",
    (socket) => socket.send(JSON.stringify(helloFrame(plans))),
  );
}

async function shoot(browser, origin, outDir, { scenario, viewport, themeName, scale }) {
  const theme = THEMES[themeName];
  const context = await browser.newContext({
    viewport,
    reducedMotion: "reduce",
    deviceScaleFactor: scale,
  });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await context.addInitScript(
    (entries) => {
      for (const [key, value] of entries) localStorage.setItem(key, JSON.stringify(value));
    },
    Object.entries({
      "loom:theme": theme.scheme,
      "loom:light-variant": theme.light,
      "loom:dark-variant": theme.dark,
    }),
  );
  await mock(page, origin, scenario.plans);
  // A second navigation entry, so Home does not redirect into the fixture's one feature.
  await page.goto(`${origin}/files`, { waitUntil: "load" });
  await page.goto(`${origin}/`, { waitUntil: "load" });
  // A page that never draws the section says why: its errors, and where it ended up.
  await page.waitForSelector(".shelf").catch((error) => {
    throw new Error(`no .shelf at ${page.url()}: ${errors.join("; ") || error.message}`);
  });
  await page.evaluate(() => document.fonts.ready);
  await scenario.act(page);
  await settle(page);
  const edges = await edgeCheck(page);
  const file = join(outDir, `${scenario.name}-${themeName}-${viewport.name}.png`);
  // A margin around the section, so a focus ring drawn outside its edge shows whole.
  const box = await page.locator(".shelf").boundingBox();
  const margin = 8;
  const clip = {
    x: Math.max(0, box.x - margin),
    y: Math.max(0, box.y - margin),
    width: box.width + 2 * margin,
    height: box.height + 2 * margin,
  };
  await page.screenshot({ path: file, clip });
  await context.close();
  return { file, errors, edges };
}

/** The left edges of the title text and the section, and whether the two are one (within a hair). */
const edgeCheck = (page) =>
  page.evaluate(() => {
    const left = (selector) => document.querySelector(selector)?.getBoundingClientRect().left;
    const title = left(".shelf__title");
    const section = left(".shelf");
    return { title, section, aligned: Math.abs(title - section) < 0.5 };
  });

function flag(name, fallback) {
  const found = process.argv.find((arg) => arg.startsWith(`--${name}=`));
  return found ? found.slice(name.length + 3) : fallback;
}

async function main() {
  const outDir = process.argv[2];
  if (!outDir) throw new Error("usage: home-shelf-shots.mjs <out-dir> [--browser=] [--themes=]");
  mkdirSync(outDir, { recursive: true });
  const themes = flag("themes", "ledger,graphite").split(",");
  const scale = Number(flag("scale", "1"));
  const only = flag("cases", "");
  const cases = only === "" ? CASES : CASES.filter((entry) => only.split(",").includes(entry.name));
  const planner = await startPlanner();
  const browser = await launch(flag("browser", "chromium"));
  let failed = false;
  try {
    for (const scenario of cases) {
      for (const themeName of themes) {
        for (const viewport of VIEWPORTS.filter(
          (entry) => !scenario.viewports || scenario.viewports.includes(entry.name),
        )) {
          const shot = await shoot(browser, planner.origin, outDir, {
            scenario,
            viewport,
            themeName,
            scale,
          });
          console.log(shot.file, JSON.stringify(shot.edges));
          for (const error of shot.errors) console.error(`  page error: ${error}`);
          if (!shot.edges.aligned) console.error("  title is not on the section's left edge");
          failed ||= shot.errors.length > 0 || !shot.edges.aligned;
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

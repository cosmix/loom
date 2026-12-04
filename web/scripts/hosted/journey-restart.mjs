import assert from "node:assert/strict";
import { appendFileSync } from "node:fs";
import { join } from "node:path";

export const options = { identity: "open" };

const NICKNAME = "River Reader";
const DOC_PATH = "product/alpha/index.md";
const SCROLL_TEXT = "End of the restart journey document.";
const MARKER = "open before restart";

async function openDocument(page, h) {
  const response = await page.goto(`${h.url}/f/alpha/source/${DOC_PATH}`);
  assert.equal(response?.status(), 200, "open planner document status");
  const prompt = page.getByRole("dialog", { name: "Choose a nickname", exact: true });
  await prompt.getByRole("textbox", { name: "Nickname" }).fill(NICKNAME);
  await prompt.getByRole("button", { name: "Save", exact: true }).click();
  await prompt.waitFor({ state: "hidden" });

  const document = page.locator("[data-doc-container]");
  await document.getByText(h.sentinel("alpha"), { exact: true }).waitFor();
  await document.getByText(SCROLL_TEXT, { exact: true }).waitFor();
  return document;
}

async function reconnect(page, h, document) {
  const reading = page.getByRole("main");
  const route = page.url();
  const scrollTop = await reading.evaluate((main, marker) => {
    main.scrollTop = 400;
    window.__hostedMarker = marker;
    return main.scrollTop;
  }, MARKER);
  assert.ok(scrollTop > 0, "the document should be scrolled before the restart");

  const disconnected = page.getByRole("alertdialog", {
    name: "Loom feature planner is not responding",
  });
  await h.kill("SIGKILL");
  await disconnected.waitFor();

  const deadline = performance.now() + 60_000;
  const remaining = () => {
    const timeout = deadline - performance.now();
    assert.ok(timeout > 0, "the planner should recover within 60 seconds of restart");
    return { timeout };
  };
  const [response] = await Promise.all([
    page.waitForResponse((response) => {
      const url = new URL(response.url());
      return url.pathname === "/api/doc" && url.searchParams.get("path") === DOC_PATH;
    }, remaining()),
    h.restart(),
  ]);
  assert.equal(response.status(), 200, "the existing tab should refetch the open document");
  await disconnected.waitFor({ state: "hidden", ...remaining() });
  await document.getByText(SCROLL_TEXT, { exact: true }).waitFor(remaining());
  assert.equal(page.url(), route, "the same document route should remain open");
  assert.equal(
    await page.evaluate(() => window.__hostedMarker),
    MARKER,
    "the tab should not reload",
  );
  assert.equal(
    await reading.evaluate((main) => main.scrollTop),
    scrollTop,
    "the scroll position should be preserved",
  );

  await page.getByRole("button", { name: "Account menu", exact: true }).click(remaining());
  await page
    .getByRole("dialog", { name: "Account", exact: true })
    .getByText(NICKNAME, { exact: true })
    .waitFor(remaining());
}

export default async function (h) {
  // The canned alpha document is too short to scroll reliably at desktop width.
  const padding = "\nA paragraph for the restart journey.\n".repeat(80);
  appendFileSync(join(h.repo, "doc", DOC_PATH), `${padding}\n${SCROLL_TEXT}\n`);
  const context = await h.as(null);
  try {
    const page = await context.newPage();
    await page.setViewportSize({ width: 1440, height: 900 });
    page.setDefaultTimeout(15_000);
    const document = await openDocument(page, h);
    await reconnect(page, h, document);
  } finally {
    await context.close();
  }
}

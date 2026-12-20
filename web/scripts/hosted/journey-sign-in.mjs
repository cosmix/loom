import assert from "node:assert/strict";
import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { STEP_TIMEOUT_MS } from "../plan-journeys-kit.mjs";

const DOCUMENT_PATH = "product/alpha/index.md";
const SENTENCE = "Sign-in journey document text 819c.";

async function checkAccount(h, id, name) {
  const context = await h.as(id, { name });
  try {
    const page = await context.newPage();
    page.setDefaultTimeout(15_000);
    const response = await page.goto(h.url);
    assert.equal(response?.status(), 200, `home status for ${id}`);
    const header = page.locator("header.plan-header");
    // The header folds the account button to its avatar, so the name is only in its accessible name.
    const trigger = header.getByRole("button", { name: `${name}, Account menu`, exact: true });
    await trigger.waitFor();
    await trigger.click();
    const account = page.getByRole("dialog", { name: "Account" });
    const link = account.getByRole("link", { name: "Sign out", exact: true });
    const href = await link.getAttribute("href");
    assert.ok(href, `sign-out href for ${id}`);
    assert.equal(new URL(href, h.origin).href, `${h.origin}/oauth2/sign_out`);
  } finally {
    await context.close();
  }
}

async function checkAnonymousPage(h) {
  const context = await h.as(null);
  try {
    const page = await context.newPage();
    page.setDefaultTimeout(15_000);
    const response = await page.goto(h.url);
    assert.equal(response?.status(), 401, "anonymous home status");
    await page.getByText("You are not signed in.", { exact: false }).waitFor();
    assert.doesNotMatch(await page.locator("body").innerText(), /\b(?:alpha|beta)\b/i);
  } finally {
    await context.close();
  }
}

async function checkDocument(h) {
  const deadline = Date.now() + STEP_TIMEOUT_MS;
  const path = `/api/doc?path=${encodeURIComponent(DOCUMENT_PATH)}`;
  // The planner picks up changes to the fixture on its next document scan.
  do {
    const response = await h.fetchAs("ada", path);
    assert.equal(response.status, 200, "signed-in document status");
    if ((await response.json()).text.includes(SENTENCE)) return;
    await Bun.sleep(100);
  } while (Date.now() < deadline);
  assert.fail("Updated document should contain the test sentence");
}

export default async function (h) {
  appendFileSync(join(h.repo, "doc", DOCUMENT_PATH), `\n${SENTENCE}\n`);
  await checkAnonymousPage(h);
  await Promise.all([checkAccount(h, "ada", "Ada Lovelace"), checkAccount(h, "bo", "Bo Rivera")]);
  await checkDocument(h);

  const log = h.log();
  const events = log
    .split("\n")
    .slice(0, -1)
    .map((line) => JSON.parse(line));
  assert.ok(
    events.some(({ event, reason }) => event === "refused" && reason === "missing"),
    "operator log should record the missing identity refusal",
  );
  for (const sentence of [SENTENCE, h.sentinel("alpha"), h.sentinel("beta")]) {
    assert.ok(!log.includes(sentence), "operator log leaked document text");
  }
}

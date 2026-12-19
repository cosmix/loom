import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { STEP_TIMEOUT_MS, until } from "../plan-journeys-kit.mjs";
import {
  documentPath,
  grantRole,
  liveOptions,
  presenceAvatar,
  renderedDocument,
  visitDocument,
  withLiveJourney,
  writeDocument,
} from "./live-kit.mjs";

export const options = liveOptions;

const VISION = "product/alpha/index.md";
const BETA = "product/beta/index.md";
const WORD = "cartographer";
const CHECKPOINT = "Reading checkpoint";
const PADDING = Array.from({ length: 28 }, (_, index) => `Field note ${index + 1}.`).join("\n\n");
const LEAD = "The expedition logged every landmark on the way from the far ridge to the river. ";
const SECTION_TEXT =
  [
    "# Scope",
    `${LEAD.repeat(2)}The **${WORD}** drew the final route.`,
    PADDING,
    `## ${CHECKPOINT}`,
    PADDING.replaceAll("Field note", "Survey note"),
  ].join("\n\n") + "\n";

// The avatar's label: name, role, the place's title as the planner names it (the vision's table
// gives section 01 its name), then ", away since ..." once the person is idle.
const ALICE_IN_SECTION = /^Alice, Editor, Section 01: Scope(?:, away.*)?$/;
const BO_IN_VISION = /^Bo, Editor, Vision(?:, away.*)?$/;
const CAROL_IN_VISION = /^Carol, Viewer, Vision(?:, away.*)?$/;
const PEOPLE = { name: "People here", exact: true };
const word = (page) => renderedDocument(page).getByText(WORD, { exact: true });
const following = (page, name = "Alice") =>
  page.getByRole("status").filter({ hasText: new RegExp(`^Following ${name}$`) });
const followers = (page) =>
  page.getByRole("group", { name: "Carol is following you", exact: true });

function prepareDocuments(h) {
  writeDocument(h, SECTION_TEXT);
  writeDocument(
    h,
    `# alpha\n\n${h.sentinel("alpha")}\n\n## Specification sections\n\n` +
      `| Number | Section |\n| --- | --- |\n| 01 | Scope |\n\n${PADDING}\n`,
    VISION,
  );
  mkdirSync(dirname(join(h.repo, "doc", BETA)), { recursive: true });
  writeDocument(h, `# beta\n\n${h.sentinel("beta")}\n`, BETA);
}

async function assertRoster(page) {
  const people = page.getByRole("list", PEOPLE);
  // The stack shows the others; your own avatar is the account menu.
  for (const label of [ALICE_IN_SECTION, CAROL_IN_VISION]) {
    await presenceAvatar(page, label).waitFor();
  }
  assert.equal(await people.getByRole("listitem").count(), 2, "Expected the two others in alpha");
}

async function choosePresenceAction(page, person, location, action) {
  await page.getByRole("list", PEOPLE).getByRole("button", { name: location }).click();
  await page
    .getByRole("menu", { name: `Actions for ${person}`, exact: true })
    .getByRole("menuitem", { name: action, exact: true })
    .click();
}

/** The word's box and its paragraph's left edge: the paragraph wraps by the window's width. */
function wordBounds(page) {
  return word(page).evaluate((element) => {
    const { left, top } = element.getBoundingClientRect();
    return { left, top, from: left - element.closest("p").getBoundingClientRect().left };
  });
}

/** Scrolls the word into view. A live update can replace the word's node while
 * Playwright waits for it to be stable; that attempt is retried on the new node. */
async function scrollToWord(page) {
  await until("the word scrolls into view", async () => {
    try {
      await word(page).scrollIntoViewIfNeeded({ timeout: 2000 });
      return true;
    } catch (error) {
      if (/not attached to the DOM|Timeout \d+ms exceeded/.test(String(error))) return false;
      throw error;
    }
  });
}

async function checkPointer({ alice, bo, shot }) {
  await alice.bringToFront();
  await scrollToWord(alice);
  await scrollToWord(bo);
  const narrow = await wordBounds(alice);
  const wide = await wordBounds(bo);
  assert.notEqual(narrow.from, wide.from, "The paragraph must wrap differently in each window");
  // Over the word in Alice's narrow window: the marker must point at the same letter in Bo's.
  const input = { x: narrow.left + 13, y: narrow.top + 6 };
  const expected = { x: wide.left + 13, y: wide.top + 6 };

  const marker = bo.locator(".live-pointer-marker:not([data-direction])").filter({
    has: bo.locator(".live-pointer-name").filter({ hasText: /^Alice$/ }),
  });
  await alice.mouse.move(input.x, input.y);
  await marker.waitFor();
  await until("Alice's pointer reaches the same word in Bo's window", async () => {
    const box = await marker.boundingBox();
    return box && Math.abs(box.x - expected.x) <= 2 && Math.abs(box.y - expected.y) <= 2;
  });
  await shot(alice, "narrow-pointer-source");
  await shot(bo, "wide-pointer-on-same-word");
}

/**
 * Select, or with `measure` only measure, the text from the fifth character of the section's
 * opening sentence into the word: across a sentence end and into the bold word. Returns the
 * text's boxes, joined along each line, in client pixels.
 */
function spanText(page, measure) {
  return renderedDocument(page).evaluate(
    (root, [target, measureOnly]) => {
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
      const texts = [];
      for (let node = walker.nextNode(); node; node = walker.nextNode()) texts.push(node);
      const start = texts.find((node) => node.data.includes("expedition"));
      const end = texts.find((node) => node.data === target);
      const range = document.createRange();
      range.setStart(start, 4);
      range.setEnd(end, 5);
      if (!measureOnly) document.getSelection().addRange(range);
      const lines = [];
      for (const node of texts.filter((text) => range.intersectsNode(text))) {
        const part = document.createRange();
        part.setStart(node, node === start ? 4 : 0);
        part.setEnd(node, node === end ? 5 : node.length);
        for (const rect of part.getClientRects()) {
          const line = lines.find((box) => Math.abs(box.top - rect.top) < 1);
          if (line) line.right = Math.max(line.right, rect.right);
          else lines.push({ left: rect.left, top: rect.top, right: rect.right });
        }
      }
      return lines.sort((a, b) => a.top - b.top);
    },
    [WORD, measure],
  );
}

/** The selection tint boxes on `page`, joined along each line, top to bottom. */
function tintLines(page) {
  return page.evaluate(() => {
    const lines = [];
    for (const piece of document.querySelectorAll(".live-pointer-selection")) {
      const rect = piece.getBoundingClientRect();
      const line = lines.find((box) => Math.abs(box.top - rect.top) < 1);
      if (line) line.right = Math.max(line.right, rect.right);
      else lines.push({ left: rect.left, top: rect.top, right: rect.right });
    }
    return lines.sort((a, b) => a.top - b.top);
  });
}

const sameLines = (a, b) =>
  a.length === b.length &&
  a.every(
    (line, index) =>
      Math.abs(line.left - b[index].left) <= 1 &&
      Math.abs(line.top - b[index].top) <= 1 &&
      Math.abs(line.right - b[index].right) <= 1,
  );

async function checkSelection({ alice, bo, shot }) {
  await alice.bringToFront();
  for (const page of [alice, bo]) {
    await word(page).evaluate((element) =>
      element.closest("p").scrollIntoView({ block: "center" }),
    );
  }
  const selected = await spanText(alice, false);
  assert.ok(selected.length > 1, "The selection must wrap in Alice's narrow window");
  const expected = await spanText(bo, true);
  await until("Alice's selection tints the same text in Bo's wider window", async () =>
    sameLines(await tintLines(bo), expected),
  );
  await shot(bo, "wide-selection-on-same-text");

  // The mouse leaves the document: Bo stops seeing it, and still sees the selection.
  const marker = bo.locator(".live-pointer-marker").filter({ hasText: /^Alice$/ });
  await alice.mouse.move(2, 2);
  await marker.waitFor({ state: "hidden" });
  assert.ok(sameLines(await tintLines(bo), expected), "The tint must stay once the mouse leaves");
  await shot(bo, "selection-stays-after-mouse-leaves");

  await alice.evaluate(() => document.getSelection().removeAllRanges());
  await until("A cleared selection leaves no tint", async () => (await tintLines(bo)).length === 0);
}

function checkpoint(page) {
  return renderedDocument(page)
    .getByRole("heading", { name: CHECKPOINT, exact: true })
    .locator("[data-src]");
}

async function checkFollowScroll(h, { alice, carol, shot }) {
  await choosePresenceAction(carol, "Alice", ALICE_IN_SECTION, "Follow");
  await alice.bringToFront();
  await followers(alice).waitFor();
  await following(carol).waitFor();
  await carol.waitForURL(new URL(documentPath(), h.origin).href, { timeout: STEP_TIMEOUT_MS });
  await word(carol).waitFor();
  await shot(carol, "following-alice");

  const position = await checkpoint(alice).evaluate((text) => {
    const main = text.closest("main");
    main.scrollTop += text.getBoundingClientRect().top - main.getBoundingClientRect().top;
    return main.scrollTop;
  });
  assert.ok(position > 0, "Alice must scroll to the reading checkpoint");
  await checkpoint(carol).waitFor();
  await until("Carol's reading position follows Alice to the checkpoint", () =>
    checkpoint(carol).evaluate((text) => {
      const main = text.closest("main");
      const offset = text.getBoundingClientRect().top - main.getBoundingClientRect().top;
      return main.scrollTop > 0 && Math.abs(offset) <= 8;
    }),
  );
  await following(carol).waitFor();
  await shot(alice, "alice-at-checkpoint");
  await shot(carol, "carol-at-same-checkpoint");
}

async function checkFollowNavigation(h, { alice, bo, carol, shot }) {
  await visitDocument(h, bo, VISION);
  await alice.bringToFront();
  await choosePresenceAction(alice, "Bo", BO_IN_VISION, "Go to");
  const destination = new URL(documentPath(VISION), h.origin).href;
  await Promise.all(
    [alice, carol].map((page) => page.waitForURL(destination, { timeout: STEP_TIMEOUT_MS })),
  );
  const vision = renderedDocument(carol).getByText(h.sentinel("alpha"), { exact: true });
  await vision.waitFor();
  await following(carol).waitFor();
  await shot(carol, "followed-to-vision");

  const main = carol.getByRole("main");
  await vision.hover();
  const before = await main.evaluate((element) => element.scrollTop);
  await carol.mouse.wheel(0, 360);
  await until(
    "Carol scrolls the vision herself",
    async () => (await main.evaluate((element) => element.scrollTop)) > before,
  );
  await following(carol).waitFor({ state: "hidden" });
  await followers(alice).waitFor({ state: "hidden" });
  await shot(carol, "scroll-stopped-following");
}

async function checkFollowAcrossFeatures(h, { bo, carol, shot }) {
  await carol.bringToFront();
  await choosePresenceAction(carol, "Bo", BO_IN_VISION, "Follow");
  await following(carol, "Bo").waitFor();

  // Bo's tab moves to another feature without reloading, so the server sees one tab change feature.
  const destination = new URL(documentPath(BETA, "beta"), h.origin);
  await bo.evaluate((path) => {
    history.pushState({}, "", path);
    dispatchEvent(new PopStateEvent("popstate"));
  }, destination.pathname);
  await carol.waitForURL(destination.href, { timeout: STEP_TIMEOUT_MS });
  await following(carol, "Bo").waitFor();
  await shot(carol, "followed-bo-to-beta");
}

export default async function (h) {
  await grantRole(h, "alice", "editor");
  await grantRole(h, "bo", "editor");
  await grantRole(h, "bo", "editor", "beta");
  await grantRole(h, "carol", "viewer", "beta");
  prepareDocuments(h);

  await withLiveJourney(h, "live-presence", async ({ person, shot }) => {
    const alice = await person("alice", { name: "Alice" });
    const bo = await person("bo", { name: "Bo" });
    const carol = await person("carol", { name: "Carol" });
    await alice.setViewportSize({ width: 560, height: 900 });
    await Promise.all([
      visitDocument(h, alice),
      visitDocument(h, bo),
      visitDocument(h, carol, VISION),
    ]);
    await assertRoster(bo);
    await shot(bo, "three-people-and-locations");

    const pages = { alice, bo, carol, shot };
    await checkPointer(pages);
    await checkSelection(pages);
    await checkFollowScroll(h, pages);
    await checkFollowNavigation(h, pages);
    await checkFollowAcrossFeatures(h, pages);
  });
}

import assert from "node:assert/strict";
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

const ALICE_IN_SECTION = /^Alice, Editor, section_01\.md(?:, away.*)?$/;
const BO_IN_SECTION = /^Bo, Editor, section_01\.md(?:, away.*)?$/;
const BO_IN_VISION = /^Bo, Editor, index\.md(?:, away.*)?$/;
const CAROL_IN_VISION = /^Carol, Viewer, index\.md(?:, away.*)?$/;
const PEOPLE = { name: "People here", exact: true };
const word = (page) => renderedDocument(page).getByText(WORD, { exact: true });
const following = (page) => page.getByRole("status").filter({ hasText: /^Following Alice$/ });
const followers = (page) => page.getByRole("group", { name: "1 following, Carol", exact: true });

function prepareDocuments(h) {
  writeDocument(h, SECTION_TEXT);
  writeDocument(
    h,
    `# alpha\n\n${h.sentinel("alpha")}\n\n## Specification sections\n\n` +
      `| Number | Section |\n| --- | --- |\n| 01 | Scope |\n\n${PADDING}\n`,
    VISION,
  );
}

async function assertRoster(page) {
  const people = page.getByRole("list", PEOPLE);
  for (const label of [ALICE_IN_SECTION, BO_IN_SECTION, CAROL_IN_VISION]) {
    await presenceAvatar(page, label).waitFor();
  }
  assert.equal(await people.getByRole("listitem").count(), 3, "Expected three people in alpha");
}

async function choosePresenceAction(page, person, location, action) {
  await page.getByRole("list", PEOPLE).getByRole("button", { name: location }).click();
  await page
    .getByRole("dialog", { name: `Actions for ${person}`, exact: true })
    .getByRole("button", { name: action, exact: true })
    .click();
}

function wordBounds(page) {
  return word(page).evaluate((element) => {
    const range = document.createRange();
    range.selectNodeContents(element);
    const { left, right, top, bottom } = range.getBoundingClientRect();
    return { left, right, top, bottom };
  });
}

function isOnWord(bounds, { x, y }, margin = 0) {
  return (
    x >= bounds.left - margin &&
    x <= bounds.right + margin &&
    y >= bounds.top - margin &&
    y <= bounds.bottom + margin
  );
}

async function checkPointer({ alice, bo, shot }) {
  await alice.bringToFront();
  await word(alice).scrollIntoViewIfNeeded();
  await word(bo).scrollIntoViewIfNeeded();
  const narrow = await wordBounds(alice);
  const wide = await wordBounds(bo);
  const input = { x: (narrow.left + narrow.right) / 2, y: (narrow.top + narrow.bottom) / 2 };
  assert.ok(!isOnWord(wide, input, 2), "The word must occupy different coordinates in each window");

  const marker = bo.locator(".live-pointer-marker:not([data-direction])").filter({
    has: bo.locator(".live-pointer-name").filter({ hasText: /^Alice$/ }),
  });
  await alice.mouse.move(input.x, input.y);
  await marker.waitFor();
  await until("Alice's pointer reaches the same word in Bo's window", async () => {
    const box = await marker.boundingBox();
    return box && isOnWord(wide, box, 2);
  });
  await shot(alice, "narrow-pointer-source");
  await shot(bo, "wide-pointer-on-same-word");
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

export default async function (h) {
  await grantRole(h, "alice", "editor");
  await grantRole(h, "bo", "editor");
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
    await checkFollowScroll(h, pages);
    await checkFollowNavigation(h, pages);
  });
}

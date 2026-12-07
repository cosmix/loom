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
const followers = (page) => page.getByRole("group", { name: "1 following, Carol", exact: true });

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

/** The box of the paragraph holding the word: the block a pointer over it is measured in. */
function paragraphBounds(page) {
  return word(page).evaluate((element) => {
    const { left, top, width, height } = element.closest("p").getBoundingClientRect();
    return { left, top, width, height };
  });
}

async function checkPointer({ alice, bo, shot }) {
  await alice.bringToFront();
  await word(alice).scrollIntoViewIfNeeded();
  await word(bo).scrollIntoViewIfNeeded();
  const narrow = await paragraphBounds(alice);
  const wide = await paragraphBounds(bo);
  assert.notEqual(narrow.width, wide.width, "The paragraph must wrap differently in each window");
  // A third of the way across and two thirds down the paragraph, in Alice's narrow window.
  const input = { x: narrow.left + narrow.width / 3, y: narrow.top + (narrow.height * 2) / 3 };
  const expected = { x: wide.left + wide.width / 3, y: wide.top + (wide.height * 2) / 3 };

  const marker = bo.locator(".live-pointer-marker:not([data-direction])").filter({
    has: bo.locator(".live-pointer-name").filter({ hasText: /^Alice$/ }),
  });
  await alice.mouse.move(input.x, input.y);
  await marker.waitFor();
  await until(
    "Alice's pointer reaches the same place in the paragraph in Bo's window",
    async () => {
      const box = await marker.boundingBox();
      return box && Math.abs(box.x - expected.x) <= 2 && Math.abs(box.y - expected.y) <= 2;
    },
  );
  await shot(alice, "narrow-pointer-source");
  await shot(bo, "wide-pointer-at-same-place");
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
    await checkFollowScroll(h, pages);
    await checkFollowNavigation(h, pages);
    await checkFollowAcrossFeatures(h, pages);
  });
}

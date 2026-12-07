import assert from "node:assert/strict";
import { shooter, visit } from "../plan-journeys-kit.mjs";

export const options = { identity: "headers", claude: "fake" };

const ALPHA = "/f/alpha/source/product/alpha/index.md";
const menuControls = "select, button, [role=button], [role=combobox], [role=menuitem]";
const button = (root, name) => root.getByRole("button", { name, exact: true });
const startCard = (page) => page.getByText("Start a conversation", { exact: true });
const address = (root, id) => root.getByText(`${id}@example.com`, { exact: true });

async function openPeople(page) {
  await button(page, /Account menu/).click();
  const account = page.getByRole("dialog", { name: "Account", exact: true });
  await button(account, "People")
    .or(account.getByRole("menuitem", { name: "People" }))
    .click();
  const dialog = page.getByRole("dialog", { name: /People/i });
  await address(dialog, "ada").waitFor();
  return dialog;
}

// The row is the part of the list around this address that does not contain the other address.
function personRow(dialog, id, other) {
  return address(dialog, id)
    .first()
    .locator(
      `xpath=ancestor::*[ancestor::*[@role="dialog"] and not(.//*[normalize-space(.)="${other}@example.com"])][last()]`,
    );
}

function levelLabel(row, level) {
  return row.getByText(level, { exact: true }).and(row.locator(":not(option)"));
}

async function changeLevel(page, row, level) {
  const select = row.locator("select");
  if (await select.count()) {
    await select.selectOption({ label: level });
    return;
  }
  await row.locator(menuControls).click();
  await page
    .getByRole("menuitem", { name: level, exact: true })
    .or(page.getByRole("menuitemradio", { name: level, exact: true }))
    .or(page.getByRole("option", { name: level, exact: true }))
    .click();
}

async function boHome(bo, h) {
  await visit(bo, h.origin, "/");
  await bo
    .getByRole("link", { name: "alpha", exact: true })
    .getByText("Viewer", { exact: true })
    .waitFor();
}

async function signIn(h, shot) {
  // The prerequisite check is the first admitted request on the new planner.
  const response = await h.fetchAs("ada", "/api/server");
  assert.equal(response.status, 200, "Ada's first GET /api/server");
  const { read_only: readOnly } = await response.json();
  assert.equal(readOnly.length, 0, `Missing prerequisite: ${JSON.stringify(readOnly)}`);

  const ada = await (await h.as("ada")).newPage();
  const bo = await (await h.as("bo")).newPage();
  await visit(ada, h.origin, "/");
  await startCard(ada).waitFor();
  await shot(ada, "ada-can-create");
  const first = await openPeople(ada);
  await levelLabel(first, "Superowner").first().waitFor();
  await shot(ada, "first-superowner");
  await ada.keyboard.press("Escape");
  await first.waitFor({ state: "hidden" });

  await boHome(bo, h);
  assert.equal(await startCard(bo).count(), 0, "Bo has no Start a conversation card");
  await shot(bo, "bo-home-as-viewer");
  await visit(bo, h.origin, ALPHA);
  await bo.getByRole("main").getByText(h.sentinel("alpha"), { exact: true }).waitFor();
  const edit = bo.getByRole("link", { name: "Edit", exact: true }).or(button(bo, "Edit"));
  assert.equal(await edit.count(), 0, "Bo has no Edit control on alpha");
  await shot(bo, "bo-reads-alpha");
  await boHome(bo, h);
  return { ada, bo };
}

async function checkLevelChanges(ada, bo, shot) {
  const dialog = await openPeople(ada);
  await address(dialog, "bo").waitFor();
  const boRow = personRow(dialog, "bo", "ada");
  const adaRow = personRow(dialog, "ada", "bo");
  await boRow.waitFor();
  assert.equal(
    await levelLabel(boRow, /^(Owner|Superowner)$/).count(),
    0,
    "Bo starts with no level",
  );
  const url = bo.url();
  const timeOrigin = await bo.evaluate(() => performance.timeOrigin);
  await Promise.all([startCard(bo).waitFor({ timeout: 5_000 }), changeLevel(ada, boRow, "Owner")]);
  assert.equal(bo.url(), url, "Bo stays on Home after becoming Owner");
  assert.equal(await bo.evaluate(() => performance.timeOrigin), timeOrigin, "Bo's Home reloaded");
  await shot(bo, "owner-card-arrives");

  await changeLevel(ada, adaRow, "Owner");
  await adaRow.getByText("Make someone else a superowner first.", { exact: true }).waitFor();
  await shot(ada, "last-superowner-cannot-step-down");

  await changeLevel(ada, boRow, "Superowner");
  await levelLabel(boRow, "Superowner").first().waitFor();
  const boDialog = await openPeople(bo);
  const protectedRow = personRow(boDialog, "ada", "bo");
  await levelLabel(protectedRow, "Superowner").waitFor();
  await personRow(boDialog, "bo", "ada").locator(menuControls).first().waitFor();
  assert.equal(await protectedRow.locator(menuControls).count(), 0, "Ada has no level menu for Bo");
  await shot(bo, "bo-cannot-lower-ada");
}

async function checkPersistedLevels(h, bo, shot) {
  await h.restart();
  await visit(bo, h.origin, "/");
  const dialog = await openPeople(bo);
  for (const [id, other] of [
    ["ada", "bo"],
    ["bo", "ada"],
  ]) {
    await levelLabel(personRow(dialog, id, other), "Superowner")
      .first()
      .waitFor();
  }
  await shot(bo, "levels-after-restart");

  const response = await h.fetchAs("bo", "/api/levels");
  assert.equal(response.status, 200, "GET /api/levels after restart");
  const { log } = await response.json();
  assert.deepEqual(
    log.map(({ actor, subject, level }) => [actor?.id ?? null, subject, level]),
    [
      ["ada", "bo", "superowner"],
      ["ada", "bo", "owner"],
      [null, "ada", "superowner"],
    ],
    "level log after restart",
  );
  for (const { at } of log)
    assert.ok(Number.isFinite(Date.parse(at)), "level change has a timestamp");
}

export default async function (h) {
  const shot = shooter(process.env.HOSTED_OUT, "levels");
  const { ada, bo } = await signIn(h, shot);
  await checkLevelChanges(ada, bo, shot);
  await checkPersistedLevels(h, bo, shot);
}

import assert from "node:assert/strict";
import { until } from "../plan-journeys-kit.mjs";
import {
  SECTION,
  editor,
  grantRole,
  liveOptions,
  openEditor,
  ownAvatar,
  presenceAvatar,
  readSavedFile,
  selectLineEnd,
  typeText,
  visitDocument,
  waitForEditorText,
  withLiveJourney,
  writeDocument,
  writeStatus,
} from "./live-kit.mjs";

export const options = { ...liveOptions, config: { ...liveOptions.config, version_pause_secs: 2 } };

const ALICE_LINE = "The first checkpoint tracks weather.";
const BO_LINE = "The second checkpoint tracks inventory.";
const REPO_LINE = "The last checkpoint tracks maintenance.";
const ALICE_CHANGE = "Rain delayed departure.";
const BO_CHANGE = "Supplies were replenished.";
const REPO_CHANGE = "Repairs are complete.";
const BASE = ["# Scope", ALICE_LINE, BO_LINE, REPO_LINE].join("\n\n") + "\n";
const ALICE_TEXT = BASE.replace(ALICE_LINE, `${ALICE_LINE} ${ALICE_CHANGE}`);
const BO_TEXT = ALICE_TEXT.replace(BO_LINE, `${BO_LINE} ${BO_CHANGE}`);
const REPO_TEXT = BO_TEXT.replace(REPO_LINE, `${REPO_LINE} ${REPO_CHANGE}`);
const HISTORY = "/api/history";
const PATH_QUERY = new URLSearchParams({ path: SECTION }).toString();

async function historyJson(h, route) {
  const response = await h.fetchAs("ada", route, { signal: AbortSignal.timeout(5_000) });
  assert.equal(response.status, 200, `GET ${route}`);
  return response.json();
}

function waitForVersion(h, expected, label) {
  return until(`history publishes ${label}`, async () => {
    const { before, from } = await historyJson(h, `${HISTORY}/compare?${PATH_QUERY}`);
    return before === expected ? from : null;
  });
}

async function saveEdit(h, author, peer, line, change, expected) {
  await selectLineEnd(author, line);
  const saving = writeStatus(author, "Saving…").waitFor();
  await Promise.all([saving, typeText(author, ` ${change}`)]);
  await waitForEditorText(peer, change);
  assert.equal(await readSavedFile(h, author), expected, `Saved text after "${change}"`);
}

async function createVersions(h, { alice, bo, shot }) {
  writeDocument(h, BASE);
  await Promise.all([waitForEditorText(alice, REPO_LINE), waitForEditorText(bo, REPO_LINE)]);
  const base = await waitForVersion(h, BASE, "the baseline");
  await shot(alice, "baseline");

  await saveEdit(h, alice, bo, ALICE_LINE, ALICE_CHANGE, ALICE_TEXT);
  const first = await waitForVersion(h, ALICE_TEXT, "Alice's edit");
  await shot(alice, "alice-edit-saved");

  await saveEdit(h, bo, alice, BO_LINE, BO_CHANGE, BO_TEXT);
  const second = await waitForVersion(h, BO_TEXT, "Bo's edit");
  await shot(bo, "bo-edit-saved");

  writeDocument(h, REPO_TEXT);
  await Promise.all([waitForEditorText(alice, REPO_CHANGE), waitForEditorText(bo, REPO_CHANGE)]);
  const repository = await waitForVersion(h, REPO_TEXT, "the repository change");
  assert.equal(
    new Set([base, first, second, repository]).size,
    4,
    "Expected four distinct versions",
  );
  await shot(bo, "repository-change-reached-editor");
  return { base, first, second, repository };
}

async function openHistory(h, page) {
  await visitDocument(h, page);
  await page.getByRole("button", { name: "History", exact: true }).click();
  const panel = page.getByRole("complementary", { name: "Document history", exact: true });
  await panel.getByRole("list", { name: "Document versions", exact: true }).waitFor();
  for (const expand of await panel.locator(".history-expand").all()) {
    await expand.click();
  }
  return panel;
}

const versionChoice = (scope, id, kind) =>
  scope.getByRole("checkbox", { name: new RegExp(`^Select ${kind} · .+ · ${id.slice(0, 7)}$`) });
const actions = (panel) => panel.getByRole("group", { name: "Version actions", exact: true });

async function checkTimeline(h, { alice, shot }, { first, second, repository }) {
  const panel = await openHistory(h, alice);
  for (const [id, name] of [
    [first, "Alice"],
    [second, "Bo"],
  ]) {
    const row = panel.locator(".history-pick").filter({ has: versionChoice(alice, id, "Edit") });
    await row.locator(".history-credits").getByText(name, { exact: true }).waitFor();
  }
  await versionChoice(panel, repository, "Repository change").waitFor();

  // The timeline leaves uncommitted repository contributors unnamed.
  const { versions } = await historyJson(h, `${HISTORY}?${PATH_QUERY}&kind=repository_change`);
  const entry = versions.find(({ id }) => id === repository);
  assert.ok(
    entry?.people.some(
      ({ role, author }) => role === "contributor" && author.kind === "repository",
    ),
    "The repository version must credit the repository contributor",
  );
  await shot(alice, "timeline-kinds-and-contributors");
  return panel;
}

function ringColour(avatar) {
  return avatar.evaluate((element) => element.style.getPropertyValue("--presence-avatar-colour"));
}

async function checkPassage(page, text, writer, expectedColour) {
  const block = page
    .locator('.diff-rendered > [data-diff-block]:not([data-diff-block="same"])')
    .filter({ hasText: text });
  const mark = block.getByRole("button", { name: "Change attribution", exact: true });
  await mark.hover();
  await block.getByRole("tooltip").getByText(writer, { exact: true }).waitFor();
  const { token, border, width } = await mark.evaluate((element) => {
    const style = getComputedStyle(element);
    return {
      token: element.style.getPropertyValue("--history-author-colour"),
      border: style.borderBlockEndColor,
      width: style.borderBlockEndWidth,
    };
  });
  assert.equal(token, expectedColour, `Attribution colour for "${text}"`);
  assert.ok(parseFloat(width) > 0, `Missing visible colour mark for "${text}"`);
  return border;
}

async function compareVersions({ alice, shot }, panel, { base, repository }) {
  await versionChoice(panel, base, "Repository change").check();
  await versionChoice(panel, repository, "Repository change").check();
  await actions(panel).getByRole("button", { name: "Compare", exact: true }).click();
  await alice.locator(".diff-rendered").waitFor();

  const passages = [
    { text: ALICE_CHANGE, writer: "Alice", colour: await ringColour(ownAvatar(alice, "Alice")) },
    {
      text: BO_CHANGE,
      writer: "Bo",
      colour: await ringColour(presenceAvatar(alice, new RegExp("^Bo,"))),
    },
    { text: REPO_CHANGE, writer: "Repository", colour: "var(--muted-foreground)" },
  ];
  const colours = new Set();
  for (const { text, writer, colour } of passages) {
    colours.add(await checkPassage(alice, text, writer, colour));
    await shot(alice, `comparison-${writer.toLowerCase()}`);
  }
  assert.equal(colours.size, passages.length, "Each writer must have a distinct visible colour");
}

async function checkCommenter(h, { carol, shot }, version) {
  const panel = await openHistory(h, carol);
  await versionChoice(panel, version, "Edit").check();
  await actions(panel).getByRole("button", { name: "Clear selection (1)", exact: true }).waitFor();
  assert.equal(
    await actions(panel).getByRole("button", { name: "Restore", exact: true }).count(),
    0,
    "A commenter must have no Restore action for a selected version",
  );
  await shot(carol, "commenter-has-no-restore");
}

async function restoreVersion(h, { alice, bo, shot }, version) {
  const panel = await openHistory(h, alice);
  await versionChoice(panel, version, "Edit").check();
  await actions(panel).getByRole("button", { name: "Restore", exact: true }).click();
  const dialog = alice.getByRole("dialog", { name: "Restore version", exact: true });
  await dialog.waitFor();
  await shot(alice, "restore-confirmation");
  await dialog.getByRole("button", { name: "Restore version", exact: true }).click();
  await dialog.waitFor({ state: "hidden" });

  await editor(bo).getByText(BO_LINE, { exact: true }).waitFor();
  await editor(bo).getByText(REPO_LINE, { exact: true }).waitFor();
  await waitForEditorText(bo, ALICE_CHANGE);
  assert.equal(await readSavedFile(h, bo), ALICE_TEXT, "Restored file must match Alice's version");
  await shot(bo, "restore-reached-open-editor");
}

export default async function (h) {
  await grantRole(h, "alice", "editor");
  await grantRole(h, "bo", "editor");
  await grantRole(h, "carol", "commenter");

  await withLiveJourney(h, "live-history", async ({ person, shot }) => {
    const alice = await person("alice", { name: "Alice" });
    const bo = await person("bo", { name: "Bo" });
    const carol = await person("carol", { name: "Carol" });
    for (const page of [alice, bo]) {
      await visitDocument(h, page);
      await openEditor(page);
    }

    const pages = { alice, bo, carol, shot };
    const versions = await createVersions(h, pages);
    const panel = await checkTimeline(h, pages, versions);
    await compareVersions(pages, panel, versions);
    await checkCommenter(h, pages, versions.first);
    await restoreVersion(h, pages, versions.first);
  });
}

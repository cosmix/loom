import assert from "node:assert/strict";
import {
  editControl,
  editor,
  grantRole,
  liveNotice,
  liveOptions,
  openEditor,
  readSavedFile,
  renderedDocument,
  selectLineEnd,
  typeText,
  visitDocument,
  waitForEditorText,
  withLiveJourney,
  writeDocument,
} from "./live-kit.mjs";

export const options = liveOptions;

const OPENING = "The first paragraph describes a quiet morning.";
const LEDGER = "The second paragraph starts with an empty ledger.";
const CHECKPOINT = "Reading checkpoint";
const padding = (label) =>
  Array.from({ length: 28 }, (_, index) => `${label} paragraph ${index + 1}.`).join("\n\n");
const BASE =
  [
    "# Scope",
    OPENING,
    LEDGER,
    padding("Before the checkpoint"),
    `## ${CHECKPOINT}`,
    padding("After the checkpoint"),
  ].join("\n\n") + "\n";

const ALICE_TEXT = "Alice added notes on the morning.";
const BO_TEXT = "Bo recorded the first entry.";
const REPO_TEXT = "REPOSITORY REWRITE";
const MID_EDIT = "Alice kept typing";
const ABSENCE_MS = 1500;
const ATTRIBUTION_NOTICE = "Claude changed this passage while you were editing";

function checkpoint(viewer) {
  return renderedDocument(viewer).getByRole("heading", { name: CHECKPOINT, exact: true });
}

function checkpointPosition(viewer) {
  return checkpoint(viewer).evaluate((heading) => {
    const main = heading.closest("main");
    return {
      scroll: main.scrollTop,
      offset: heading.getBoundingClientRect().top - main.getBoundingClientRect().top,
    };
  });
}

async function typeAndSee(author, peer, input, marker) {
  const started = performance.now();
  const stopped = await typeText(author, input);
  const remaining = 1_000 - (performance.now() - started);
  const failure = `The other editor did not see "${marker}" within 1 s`;
  assert.ok(remaining > 0, failure);
  await waitForEditorText(peer, marker, remaining).catch((cause) => {
    throw new Error(failure, { cause });
  });
  assert.ok(performance.now() - started <= 1_000, failure);
  return stopped;
}

async function exchangeEdits(h, { alice, bo, viewer, shot }) {
  await checkpoint(viewer).evaluate((heading) => heading.scrollIntoView({ block: "start" }));
  const before = await checkpointPosition(viewer);
  assert.ok(before.scroll > 0, "The viewer scrolled down to the checkpoint");
  await shot(viewer, "viewer-at-checkpoint");

  await Promise.all([selectLineEnd(alice, OPENING), selectLineEnd(bo, LEDGER)]);
  const [aliceStopped, boStopped] = await Promise.all([
    typeAndSee(alice, bo, `\n\n${ALICE_TEXT}\n\nAlice added a second note.`, ALICE_TEXT),
    typeAndSee(bo, alice, ` ${BO_TEXT}`, BO_TEXT),
  ]);
  const rendered = renderedDocument(viewer);
  await Promise.all([
    rendered.getByText(ALICE_TEXT, { exact: true }).waitFor(),
    rendered.getByText(`${LEDGER} ${BO_TEXT}`, { exact: true }).waitFor(),
  ]);
  const after = await checkpointPosition(viewer);
  assert.ok(after.scroll > before.scroll, "The added paragraphs should move the checkpoint down");
  assert.ok(Math.abs(after.offset - before.offset) <= 2, "The viewer's checkpoint shifted");

  const saved = await readSavedFile(h, alice, {
    deadline: Math.max(aliceStopped, boStopped) + 3_000,
  });
  assert.ok(
    saved.includes(ALICE_TEXT) && saved.includes(BO_TEXT),
    "Saved file is missing an editor's text",
  );
  await shot(alice, "both-editors-saved");
  await shot(viewer, "viewer-kept-checkpoint");
  return saved;
}

// A count taken at once cannot fail: the notice follows the merge by a moment. Wait for it
// to appear, bounded, and fail if it does.
async function assertNoNotice(page, text, message) {
  const notice = liveNotice(page, text);
  const appeared = await notice.waitFor({ state: "attached", timeout: ABSENCE_MS }).then(
    () => true,
    () => false,
  );
  assert.equal(appeared, false, message);
  assert.equal(await notice.count(), 0, message);
}

async function mergeRepositoryEdit(h, { alice, bo, shot }, saved) {
  await selectLineEnd(alice, OPENING);
  await editor(alice).press("ArrowLeft");
  await typeAndSee(alice, bo, ` ${MID_EDIT}`, MID_EDIT);
  writeDocument(h, saved.replace(OPENING, `${REPO_TEXT}.`));
  const stopped = await typeText(alice, " through the rewrite");
  const markers = [REPO_TEXT, MID_EDIT, "through the rewrite"];
  await Promise.all([waitForEditorText(alice, markers), waitForEditorText(bo, markers)]);
  const merged = await readSavedFile(h, alice, { deadline: stopped + 3_000 });
  // Alice typed inside the sentence the repository rewrote: the rewrite stays whole and her
  // typing follows it.
  assert.ok(
    merged.includes(`${REPO_TEXT}. ${MID_EDIT} through the rewrite`),
    `The repository rewrite must stay whole, followed by Alice's typing: ${JSON.stringify(merged)}`,
  );
  assert.ok(
    merged.includes(ALICE_TEXT) && merged.includes(BO_TEXT),
    "The rewrite lost earlier edits",
  );
  for (const page of [alice, bo]) {
    await assertNoNotice(
      page,
      ATTRIBUTION_NOTICE,
      "Unexpected attribution notice after the repository rewrite",
    );
  }
  await shot(alice, "repository-rewrite-saved");
}

export default async function (h) {
  await grantRole(h, "alice", "editor");
  await grantRole(h, "bo", "editor");
  writeDocument(h, BASE);

  await withLiveJourney(h, "live-coediting", async ({ person, shot }) => {
    const viewer = await person("carol", { name: "Carol" });
    await visitDocument(h, viewer);
    await checkpoint(viewer).waitFor();
    assert.equal(await editControl(viewer).count(), 0, "The viewer should have no Edit control");

    const alice = await person("alice", { name: "Alice" });
    const bo = await person("bo", { name: "Bo" });
    for (const page of [alice, bo]) {
      await visitDocument(h, page);
      await openEditor(page);
    }
    await shot(alice, "section-open-for-editing");
    const pages = { alice, bo, viewer, shot };
    const saved = await exchangeEdits(h, pages);
    await mergeRepositoryEdit(h, pages, saved);
  });
}

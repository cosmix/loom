import assert from "node:assert/strict";
import { STEP_TIMEOUT_MS } from "../plan-journeys-kit.mjs";
import {
  grantRole,
  liveNotice,
  liveOptions,
  openEditor,
  readSavedFile,
  selectLineEnd,
  typeText,
  visitDocument,
  waitForEditorText,
  withLiveJourney,
  writeDocument,
  writeStatus,
} from "./live-kit.mjs";

export const options = liveOptions;

const ORIGINAL = "quartz";
const PASSAGE = `🧭 The sample is ${ORIGINAL}`;
const SECOND = "The field log is empty.";
const BASE = `# Scope\n\n${PASSAGE}\n\n${SECOND}\n`;
const MINE = "POPPY";
const THEIRS = "MINT";
const FIELD_NOTE = "Bo added a field note.";
const BOTH = THEIRS + MINE;
const BO_SAVED = BASE.replace(ORIGINAL, THEIRS).replace(SECOND, `${SECOND} ${FIELD_NOTE}`);
const MERGED = BO_SAVED.replace(THEIRS, BOTH);
const OFFLINE = "Offline — edits kept in this browser";
const OVERLAP_NOTICE = "Others changed this passage while you were offline";

async function waitForDraft(page) {
  const saved = await page.waitForFunction(
    async ({ base, mine }) => {
      if (!(await indexedDB.databases()).some(({ name }) => name === "loom-live")) return false;
      const db = await new Promise((resolve, reject) => {
        const request = indexedDB.open("loom-live", 1);
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
      });
      try {
        return await new Promise((resolve, reject) => {
          const tx = db.transaction("edits", "readonly");
          const drafts = tx.objectStore("edits").getAll();
          tx.oncomplete = () =>
            resolve(drafts.result.some((draft) => draft.base_text === base && draft.text === mine));
          tx.onabort = () => reject(tx.error);
        });
      } finally {
        db.close();
      }
    },
    { base: BASE, mine: BASE.replace(ORIGINAL, MINE) },
    { timeout: STEP_TIMEOUT_MS },
  );
  await saved.dispose();
}

async function prepareDisconnect(page) {
  let connection;
  await page.routeWebSocket("**/ws", (client) => {
    connection = { client, server: client.connectToServer() };
  });
  return async () => {
    assert.ok(connection, "Alice's planning socket was never connected");
    // Chromium's offline mode can leave an existing WebSocket open.
    await page.context().setOffline(true);
    await connection.client.close({ code: 1000 });
    await connection.server.close({ code: 1000 });
    await writeStatus(page, OFFLINE).waitFor();
  };
}

async function editWhileOffline(h, { alice, bo, disconnect, shot }) {
  await disconnect();
  await shot(alice, "offline");
  await selectLineEnd(alice, PASSAGE, ORIGINAL.length);
  await typeText(alice, MINE);
  await waitForEditorText(alice, MINE);
  await waitForDraft(alice);
  await writeStatus(alice, OFFLINE).waitFor();
  await shot(alice, "offline-draft-kept");

  await selectLineEnd(bo, PASSAGE, ORIGINAL.length);
  await typeText(bo, THEIRS);
  await selectLineEnd(bo, SECOND);
  await typeText(bo, ` ${FIELD_NOTE}`);
  assert.equal(
    await readSavedFile(h, bo),
    BO_SAVED,
    "Only Bo's edits should reach disk while Alice is offline",
  );
  await shot(bo, "online-edits-saved");
}

async function recoverAfterReload(h, { alice, bo, shot }, restoreNetwork) {
  const url = alice.url();
  // The planner serves its shell with no-store. The same tab retries its reload once online.
  await assert.rejects(alice.reload(), /net::ERR_INTERNET_DISCONNECTED/);
  await restoreNetwork();
  const [returned, , reloaded] = await Promise.all([
    alice.waitForResponse(
      (response) =>
        new URL(response.url()).pathname === "/api/live/return" &&
        response.request().method() === "POST",
    ),
    writeStatus(bo, "Saving…").waitFor(),
    alice.reload(),
  ]);
  assert.equal(reloaded?.status(), 200, "The editor should reload after connectivity returns");
  assert.equal(alice.url(), url, "Alice should return to the same editor address");
  assert.equal(returned.status(), 200, "The offline return request failed");
  const { overlaps } = await returned.json();
  assert.deepEqual(
    overlaps.map(({ start, end }) => MERGED.slice(start, end)),
    [BOTH],
    "The returned UTF-16 range should cover both edits to the same passage",
  );
  await Promise.all([
    waitForEditorText(alice, BOTH),
    waitForEditorText(alice, FIELD_NOTE),
    waitForEditorText(bo, BOTH),
    liveNotice(alice, OVERLAP_NOTICE).waitFor(),
  ]);
  assert.equal(
    await liveNotice(bo, OVERLAP_NOTICE).count(),
    0,
    "Bo stayed online during the overlap",
  );
  assert.equal(await readSavedFile(h, bo), MERGED, "The saved file should contain each edit once");
  await writeStatus(alice, "Saved").waitFor();
  await shot(alice, "overlap-recovered-and-saved");
}

export default async function (h) {
  await grantRole(h, "alice", "editor");
  await grantRole(h, "bo", "editor");
  writeDocument(h, BASE);

  await withLiveJourney(h, "live-offline", async ({ person, shot }) => {
    let offline = false;
    const disconnectedResource = `console: Failed to load resource: net::ERR_INTERNET_DISCONNECTED (${h.origin}/`;
    const alice = await person(
      "alice",
      { name: "Alice" },
      (error) => offline && error.startsWith(disconnectedResource),
    );
    const bo = await person("bo", { name: "Bo" });
    const disconnect = await prepareDisconnect(alice);
    for (const page of [alice, bo]) {
      await visitDocument(h, page);
      await openEditor(page);
    }
    await shot(alice, "section-open-online");
    const pages = { alice, bo, disconnect, shot };
    offline = true;
    await editWhileOffline(h, pages);
    // `offline` stays set: a request made while offline can report its
    // ERR_INTERNET_DISCONNECTED after the network returns, and only offline mode emits it.
    await recoverAfterReload(h, pages, () => alice.context().setOffline(false));
  });
}

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { shooter, visit } from "../plan-journeys-kit.mjs";
import { writeStatus } from "./live-kit.mjs";

export const options = { identity: "headers", claude: "none", config: { superowners: "ada" } };

const DOCUMENT_PATH = "product/alpha/index.md";
const WARNING = "Claude is not available on this planner. Contact your administrator.";
const SAVED_SENTENCE = "Bo saved this sentence while Claude was unavailable.";

async function editAndSave(page, file, original, shot) {
  const before = readFileSync(file, "utf8");
  assert.ok(before.includes(original), "the fixture contains the sentence to edit");
  await page.getByRole("link", { name: "Edit", exact: true }).click();
  const editor = page.locator(".cm-content[contenteditable=true]");
  await editor.press("Control+a");
  await page.keyboard.insertText(before.replace(original, SAVED_SENTENCE));
  await shot(page, "vision-edited");

  // Hosted editing has no Save button: the status line reports when the file holds the edit.
  await writeStatus(page, "Saved").waitFor();
  assert.ok(
    readFileSync(file, "utf8").includes(SAVED_SENTENCE),
    "Bo's edit reached the fixture file once the status read Saved",
  );
  await page.getByRole("button", { name: "Done", exact: true }).click();
  await editor.waitFor({ state: "detached" });
  await page.getByRole("main").getByText(SAVED_SENTENCE, { exact: true }).waitFor();
  await shot(page, "vision-saved");
  await page.reload();
  await page.getByRole("main").getByText(SAVED_SENTENCE, { exact: true }).waitFor();
  const onDisk = readFileSync(file, "utf8");
  assert.ok(
    onDisk.includes(SAVED_SENTENCE) && !onDisk.includes(original),
    "the edit reached the fixture file",
  );
  await shot(page, "saved-text-after-reload");
}

export default async function (h) {
  const response = await h.fetchAs("ada", "/api/server");
  assert.equal(response.status, 200, "GET /api/server as Ada");
  assert.deepEqual((await response.json()).read_only, [
    { what: "claude", message: WARNING, fix: "" },
  ]);
  await h.grant("alpha", "bo", "editor");

  const context = await h.as("bo");
  try {
    const page = await context.newPage();
    const shot = shooter(process.env.HOSTED_OUT, "claude-absent");
    await visit(page, h.origin, `/f/alpha/source/${DOCUMENT_PATH}`);
    await page.getByText(WARNING, { exact: true }).first().waitFor();
    await page.getByRole("main").getByText(h.sentinel("alpha"), { exact: true }).waitFor();
    await page.getByRole("link", { name: "Edit", exact: true }).waitFor();
    assert.equal(
      await page
        .getByRole("button", { name: /^(New chat|Start a chat|Start a new chat)$/ })
        .count(),
      0,
    );
    await shot(page, "editor-without-claude");
    await editAndSave(page, join(h.repo, "doc", DOCUMENT_PATH), h.sentinel("alpha"), shot);
  } finally {
    await context.close();
  }
}

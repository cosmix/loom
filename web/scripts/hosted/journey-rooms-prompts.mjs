import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
import { grantRole, visitDocument, withLiveJourney } from "./live-kit.mjs";

const READY = "The prompt room is ready.";
const ALLOWED = "The permission turn is complete.";
const GRACE_MS = 30_000;

export const options = {
  identity: "headers",
  claude: "fake",
  config: { superowners: "ada" },
  script: [
    { reply: READY },
    { reply: ALLOWED, permission: { tool: "Bash", input: { command: "pwd" } } },
  ],
};

const chat = (page) => page.getByRole("complementary", { name: "Chat", exact: true });
const button = (page, name) => chat(page).getByRole("button", { name, exact: true });
const line = (page, text) => chat(page).getByText(text, { exact: true });

async function post(page, text) {
  await chat(page).getByRole("textbox", { name: "Message", exact: true }).fill(text);
  await button(page, "Send").click();
}

async function openAsker(h, page) {
  let room;
  page.on("websocket", (socket) => {
    socket.on("framereceived", ({ payload }) => {
      if (typeof payload !== "string") return;
      const frame = JSON.parse(payload);
      if (frame.type === "chat" && frame.frame === "room" && frame.room === "snapshot") {
        room = frame.chat;
      }
    });
  });
  await visitDocument(h, page);
  await post(page, "@claude Open the permission room.");
  await line(page, READY).waitFor({ timeout: 30_000 });
  assert.ok(room?.name, "the opening tab received its room snapshot");
  return room;
}

async function checkHandoff(h, { person, shot }) {
  const ada = await person("ada", { name: "Ada" });
  const room = await openAsker(h, ada);
  const bo = await person("bo", { name: "Bo" });
  await visitDocument(h, bo);
  const list = button(bo, /^(?:(?:Open|Show) )?(?:Chats|Chat list)$/i);
  if (await list.isVisible()) await list.click();
  await line(bo, room.name).click();
  await line(bo, READY).waitFor();

  await post(ada, "@claude Request permission to check the working directory.");
  await button(ada, "Allow").waitFor({ timeout: 30_000 });
  await line(bo, "Waiting for Ada to decide").waitFor({ timeout: 30_000 });
  assert.equal(await button(bo, "Allow").count(), 0, "only Ada can allow while present");

  const closedAt = performance.now();
  await ada.close();
  await line(bo, "Ada has left. You can answer.").waitFor({ timeout: 45_000 });
  assert.ok(performance.now() - closedAt >= GRACE_MS, "handoff waits for the full presence grace");
  await shot(bo, "prompt-handoff");
  await button(bo, "Allow").click();
  await line(bo, "Allowed: Bash").waitFor();
  await line(bo, ALLOWED).waitFor({ timeout: 30_000 });
}

export default async function main(h) {
  if (!h)
    throw new Error("Run scripts/hosted-journeys.sh --only rooms-prompts <loom-binary> <out-dir>");
  await grantRole(h, "bo", "editor");
  await withLiveJourney(h, "rooms-prompts", (pages) => checkHandoff(h, pages));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();

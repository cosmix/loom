import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
import { verdict } from "../live-load/stats.mjs";
import { STEP_TIMEOUT_MS, until } from "../plan-journeys-kit.mjs";
import {
  FEATURE,
  grantRole,
  openEditor,
  selectLineEnd,
  sendButton,
  showChatList,
  startFirstChat,
  visitDocument,
  withLiveJourney,
} from "./live-kit.mjs";

const SAMPLES = 20;
const ITEM_MS = 2_000;
const PILL_MS = 200;
const GRACE_MS = 30_000;
const HANDOFF_MS = GRACE_MS + STEP_TIMEOUT_MS;
const READY = "The inbox room is ready.";
const REVIEW_NOTE = "Please review the inbox fixture specification.";
const SAM_NOTE = "Keep this message for the role-change check.";
const INDEX = "product/alpha/index.md";
const EDIT = "Dana added a note for the changed-since check.";
const promptReply = (index) => "Dana answered permission check " + index + ".";
const mentionExcerpt = (index) => "@Priya Inbox mention " + index + ".";

export const options = {
  identity: "headers",
  claude: "fake",
  config: { superowners: "dana", version_pause_secs: 2 },
  script: [
    { reply: READY },
    ...Array.from({ length: SAMPLES }, (_, index) => ({
      reply: promptReply(index + 1),
      permission: { tool: "Bash", input: { command: "pwd" } },
    })),
  ],
};

const button = (root, name) => root.getByRole("button", { name, exact: true });
const text = (root, value) => root.getByText(value, { exact: true });
const dialog = (page, name) => page.getByRole("dialog", { name, exact: true });
const chat = (page) => page.getByRole("complementary", { name: "Chat", exact: true });
const box = (page) => chat(page).getByRole("textbox", { name: "Message", exact: true });
const send = (page) => sendButton(chat(page)).click();
const inbox = (page) => button(page, /^Inbox(?:, \d+ unread)?$/);
const count = (page, unread) => button(page, unread ? "Inbox, " + unread + " unread" : "Inbox");
const inboxPanel = (page) => dialog(page, "Inbox");
const item = (page, excerpt) =>
  inboxPanel(page)
    .getByRole("link")
    .filter({ has: text(page, excerpt) });
const waiting = (page) =>
  inboxPanel(page).getByRole("heading", { name: "Waiting on you", exact: true });
const activity = (page) => page.locator("button.activity-pill");
const pill = (page) => activity(page).filter({ hasText: /\byour turn\b/i });
const readers = ({ priya, mirror }) => [priya, mirror];
const clock = () => performance.timeOrigin + performance.now();

async function api(page, path, body) {
  const url = new URL(path, page.url());
  const timeout = STEP_TIMEOUT_MS;
  const response =
    body === undefined
      ? await page.request.get(url.href, { timeout })
      : await page.request.post(url.href, { data: body, headers: { origin: url.origin }, timeout });
  assert.equal(response.status(), 200, path + ": " + (await response.text()));
  return response.json();
}

async function readAll(page) {
  assert.deepEqual(await api(page, "/api/inbox/read-all", {}), { ok: true });
  await count(page, 0).waitFor();
}

function watchRoom(page) {
  const state = { room: null, changes: [] };
  page.on("websocket", (socket) => {
    socket.on("framereceived", ({ payload }) => {
      if (typeof payload !== "string") return;
      const at = clock();
      const frame = JSON.parse(payload);
      if (frame.type !== "chat" || frame.frame !== "room") return;
      if (frame.room === "snapshot") state.room = frame.chat;
      if (frame.room === "people") state.changes.push({ ...frame, at });
    });
  });
  return state;
}

async function setup(h, person) {
  const dana = await person("dana", { name: "Dana" });
  const sam = await person("sam", { name: "Sam" });
  const priya = await person("priya", { name: "Priya" });
  const mirror = await person("priya", { name: "Priya" });
  const ravi = await person("ravi", { name: "Ravi", groups: ["design"] });
  const watched = watchRoom(dana);
  await Promise.all([dana, sam, priya, mirror, ravi].map((page) => visitDocument(h, page)));
  await Promise.all([dana, sam, priya, ravi].map(readAll));
  await count(mirror, 0).waitFor();
  await startFirstChat(dana);
  await box(dana).fill("@claude Open the inbox room.");
  await send(dana);
  await text(chat(dana), READY).waitFor({ timeout: 30_000 });
  assert.ok(watched.room?.id, "Dana received the room snapshot");
  await joinRoom(sam, watched.room);
  // A watched, idle panel opens a chat that mentions its reader by itself, and opening a chat
  // reads its mentions. Both Priya tabs stay on a new chat so each mention arrives unread.
  await Promise.all([priya, mirror].map((page) => leaveIdle(page, watched.room)));
  return { dana, sam, priya, mirror, ravi, watched };
}

async function joinRoom(page, room) {
  await showChatList(page);
  const list = chat(page).getByRole("list", { name: "Feature chats" });
  await list.getByRole("button").filter({ hasText: room.name }).click();
  await text(chat(page), READY).waitFor();
}

async function leaveIdle(page, room) {
  const list = chat(page).getByRole("list", { name: "Feature chats" });
  await list.getByRole("button").filter({ hasText: room.name }).waitFor();
  await button(chat(page), "New chat").click();
  await box(page).waitFor();
}

async function prepareMention(page, name, excerpt) {
  await box(page).fill("@" + name);
  // The list floats in a portal, outside the chat panel.
  await page
    .getByRole("listbox", { name: "Mentions" })
    .getByRole("option", { name: new RegExp("^" + name + " · ") })
    .click();
  await box(page).press("End");
  await page.keyboard.insertText(excerpt);
}

async function recordMention(pages, index, samples) {
  const excerpt = mentionExcerpt(index);
  await prepareMention(pages.sam, "Priya", "Inbox mention " + index + ".");
  const started = performance.now();
  const arrivals = readers(pages).map(async (page, reader) => {
    const row = item(page, excerpt);
    await Promise.all([count(page, 1).waitFor(), row.waitFor()]).catch((cause) => {
      throw new Error("Missing mention " + index + " in Priya tab " + (reader + 1), { cause });
    });
    samples[reader].push(performance.now() - started);
    if (index === 1) await page.waitForFunction(() => document.title.startsWith("(1) "));
    if (index === 4) await row.getByText(/4 mentions/i).waitFor();
  });
  await Promise.all([send(pages.sam), ...arrivals]);
}

async function checkMentions(pages, samples) {
  await Promise.all(readers(pages).map((page) => inbox(page).click()));
  for (let index = 1; index <= 4; index += 1) await recordMention(pages, index, samples);
  for (const page of readers(pages)) {
    assert.equal(await item(page, mentionExcerpt(1)).count(), 0);
    await page.keyboard.press("Escape");
  }
}

async function checkReview({ dana, priya }) {
  await button(dana, "Request review").click();
  const picker = dialog(dana, "Request review");
  await picker.getByRole("checkbox", { name: "Priya · editor", exact: true }).check();
  await picker.getByRole("textbox", { name: "Note (optional)" }).fill(REVIEW_NOTE);
  await button(picker, "Send review request").click();
  await picker.waitFor({ state: "hidden" });

  await inbox(priya).click();
  await waiting(priya)
    .locator("..")
    .getByRole("link")
    .filter({ has: text(priya, REVIEW_NOTE) })
    .click();
  await button(dialog(priya, "Reviews"), "Approve").click();
  await button(dialog(priya, "Approve"), "Approve version").click();
  await text(dialog(priya, "Reviews"), "Version approved.").waitFor();
  await button(dialog(priya, "Reviews"), "Close").click();
  await inbox(priya).click();
  await text(item(priya, REVIEW_NOTE), "Answered").waitFor();
  await waiting(priya).waitFor({ state: "hidden" });
  await priya.keyboard.press("Escape");
}

async function pillTime(page, reader) {
  const result = await page
    .waitForFunction(
      () => {
        const control = document.querySelector("button.activity-pill");
        if (control?.getClientRects().length && /\byour turn\b/i.test(control.textContent)) {
          return performance.timeOrigin + performance.now();
        }
        return false;
      },
      null,
      { polling: 10, timeout: HANDOFF_MS },
    )
    .catch((cause) => {
      throw new Error("Missing prompt pill in Priya tab " + (reader + 1), { cause });
    });
  return result.jsonValue();
}

async function handoff(pages, asker) {
  const { dana, watched } = pages;
  const tabs = readers(pages);
  for (const page of tabs) await pill(page).waitFor({ state: "hidden" });
  await text(chat(dana), "Waiting for Priya to decide").waitFor();

  // Closing the asking tab exercises the disconnect grace. room::tick removes Priya and sends
  // Dana the People frame on the same tick, just before presence::raise can publish the prompt.
  // Time from that frame, using the local performance clock in both Node and Chromium.
  const closedAt = clock();
  const departure = until(
    "Priya leaves the permission room",
    () =>
      watched.changes.find(
        ({ chat, at, people }) =>
          chat === watched.room.id && at >= closedAt && people.every(({ id }) => id !== "priya"),
      ),
    HANDOFF_MS,
  );
  const [left, shown] = await Promise.all([
    departure,
    Promise.all(tabs.map(pillTime)),
    asker.close(),
  ]);
  assert.ok(left.at - closedAt >= GRACE_MS, "the permission handoff kept the full presence grace");
  return shown.map((at, index) => {
    assert.ok(at - closedAt >= GRACE_MS, "Pill appeared before the grace in tab " + (index + 1));
    // The two sockets can deliver within the same clock interval in either order.
    return Math.max(0, at - left.at);
  });
}

async function checkPrompt(h, pages, index, samples) {
  const { dana, priya, watched } = pages;
  const asker = await priya.context().newPage();
  asker.setDefaultTimeout(STEP_TIMEOUT_MS);
  try {
    await asker.setViewportSize(priya.viewportSize());
    await visitDocument(h, asker);
    await joinRoom(asker, watched.room);
    await box(asker).fill(
      "@claude Ask for permission to check the working directory (" + index + ").",
    );
    await send(asker);
    await button(chat(asker), "Allow").waitFor({ timeout: 30_000 });
    const elapsed = await handoff(pages, asker);
    for (const [reader, ms] of elapsed.entries()) samples[reader].push(ms);
    if (index === 1) {
      await inbox(priya).click();
      await waiting(priya)
        .locator("..")
        .getByRole("link", { name: /prompt|Bash/i })
        .waitFor();
    }
    await button(chat(dana), "Allow").click();
    await text(chat(dana), promptReply(index)).waitFor({ timeout: 30_000 });
    if (index === 1) {
      await text(priya, "Answered by Dana").waitFor();
      await waiting(priya).waitFor({ state: "hidden" });
      await priya.keyboard.press("Escape");
    }
  } finally {
    if (!asker.isClosed()) await asker.close();
  }
}

async function checkSharedRead({ priya, mirror }) {
  const excerpt = mentionExcerpt(4);
  const before = await api(mirror, "/api/inbox");
  const mention = before.items.find(
    (entry) => entry.kind === "mention" && entry.excerpt === excerpt,
  );
  assert.ok(mention?.unread, "the grouped mention starts unread in the second tab");
  await inbox(priya).click();
  await item(priya, excerpt).click();
  await text(chat(priya), excerpt).waitFor();
  await count(mirror, before.summary.unread - 1).waitFor();
  const after = await api(mirror, "/api/inbox");
  assert.equal(after.items.find(({ key }) => key === mention.key)?.unread, false);
  await inbox(mirror).click();
  await button(item(mirror, excerpt).locator(".."), "Mark unread").waitFor();
  await mirror.keyboard.press("Escape");
  // Leave the chat the mention link opened: Priya is present in no chat but the asking tab's, and
  // the next mentions must arrive unread rather than open it.
  await button(chat(priya), "New chat").click();
}

async function sampleMoreMentions(pages, samples) {
  await Promise.all(readers(pages).map((page) => inbox(page).click()));
  for (let index = 5; index <= SAMPLES; index += 1) {
    await readAll(pages.priya);
    await count(pages.mirror, 0).waitFor();
    await recordMention(pages, index, samples);
  }
  for (const page of readers(pages)) await page.keyboard.press("Escape");
}

async function checkRoleChanges({ dana, sam, ravi, watched }) {
  // Sam reads the chat open, which would read the mention as it arrives. A commenter has no new
  // chat to wait on, so the closed panel keeps the mention unread (it raises a notice instead of
  // opening the chat); the inbox link below opens the panel again.
  await button(chat(sam), "Collapse chat").click();
  await prepareMention(dana, "Sam", SAM_NOTE);
  await send(dana);
  await count(sam, 1).waitFor();
  const before = await api(sam, "/api/inbox");
  const retained = before.items.filter(({ feature }) => feature === FEATURE);
  assert.ok(retained.some(({ kind, excerpt }) => kind === "mention" && excerpt.includes(SAM_NOTE)));
  await api(dana, "/api/roles/set", { feature: FEATURE, who: "sam", role: "viewer" });
  await count(sam, before.summary.unread + 1).waitFor();
  const after = await api(sam, "/api/inbox");
  for (const { key } of retained)
    assert.ok(
      after.items.some((entry) => entry.key === key),
      key,
    );
  const roles = after.items.filter(
    ({ feature, kind }) => feature === FEATURE && kind === "role_change",
  );
  assert.deepEqual(
    roles.map(({ actor, excerpt, unread }) => [actor, excerpt, unread]),
    [["dana", "viewer", true]],
  );
  await inbox(sam).click();
  await item(sam, "viewer").waitFor();
  await item(sam, "@Sam " + SAM_NOTE).click();
  await text(chat(sam), "@Sam " + SAM_NOTE).waitFor();

  await api(dana, "/api/roles/set", { feature: FEATURE, group: "design", role: "commenter" });
  await joinRoom(ravi, watched.room);
  await box(ravi).waitFor();
  assert.deepEqual((await api(ravi, "/api/inbox")).items, []);
  await count(ravi, 0).waitFor();
}

async function checkLevelChange({ dana, priya }) {
  const before = await api(priya, "/api/inbox");
  await button(dana, /Account menu/).click();
  await button(dialog(dana, "Account"), "People").click();
  await button(dialog(dana, "People"), "Change level for Priya (priya@example.com)").click();
  await dana.getByRole("menuitem", { name: "Owner", exact: true }).click();
  await count(priya, before.summary.unread + 1).waitFor();
  const { items } = await api(priya, "/api/inbox");
  const added = items.filter(({ key }) => !before.items.some((entry) => entry.key === key));
  assert.deepEqual(
    added.map(({ kind, actor, feature }) => [kind, actor, feature]),
    [["level_change", "dana", null]],
  );
  await inbox(priya).click();
  await item(priya, added[0].excerpt).click();
  await dialog(priya, "People").getByRole("list", { name: "People and planner levels" }).waitFor();
  await priya.keyboard.press("Escape");
}

async function checkChangedSince(h, pages) {
  const { dana, priya, mirror } = pages;
  const seen = "/api/seen?feature=" + FEATURE;
  assert.deepEqual((await api(priya, seen)).changed, []);
  await visitDocument(h, dana, INDEX);
  await openEditor(dana);
  await selectLineEnd(dana, h.sentinel(FEATURE));
  await dana.keyboard.insertText(" " + EDIT);

  const diff = (page) => button(page, /^Show diff for (?:doc\/)?product\/alpha\/index\.md$/);
  for (const page of readers(pages)) {
    await activity(page).click();
    await button(page, /^What changed since you last looked\b/i).click();
    await button(page, "Mark all seen").waitFor();
    await diff(page).waitFor();
  }
  await diff(priya).click();
  await priya.locator(".diff-rendered").filter({ hasText: EDIT }).waitFor();
  await diff(mirror).waitFor({ state: "hidden" });
  assert.deepEqual((await api(mirror, seen)).changed, []);
}

function checkLatency(label, threshold_ms, samples) {
  for (const [index, values] of samples.entries()) {
    const recipient = "Priya tab " + (index + 1);
    assert.equal(values.length, SAMPLES, label + ": missing samples for " + recipient);
    const { p95, pass } = verdict({ samples: values, threshold_ms });
    console.log(
      "%s for %s: first %s ms, p95 %s ms (%d samples)",
      label,
      recipient,
      values[0].toFixed(1),
      p95.toFixed(1),
      SAMPLES,
    );
    assert.ok(values[0] <= threshold_ms, "First " + label + " exceeded target for " + recipient);
    assert.ok(pass, label + " for " + recipient + " exceeded " + threshold_ms + " ms at p95");
  }
}

export default async function journey(h) {
  await grantRole(h, "priya", "editor");
  await grantRole(h, "sam", "commenter");
  await withLiveJourney(h, "inbox", async ({ person }) => {
    const pages = await setup(h, person);
    const mentions = [[], []];
    const prompts = [[], []];
    await checkMentions(pages, mentions);
    await checkReview(pages);
    // Before the prompts: the asking tab opens the chat, and opening it reads Priya's mentions.
    await checkSharedRead(pages);
    for (let index = 1; index <= SAMPLES; index += 1) await checkPrompt(h, pages, index, prompts);
    await sampleMoreMentions(pages, mentions);
    await checkRoleChanges(pages);
    await checkLevelChange(pages);
    await checkChangedSince(h, pages);
    checkLatency("Inbox mention", ITEM_MS, mentions);
    checkLatency("Prompt pill", PILL_MS, prompts);
  });
}

async function main() {
  const { startHosted, stopHostedRuns } = await import("./harness.mjs");
  try {
    await journey(await startHosted(options));
  } finally {
    await stopHostedRuns();
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();

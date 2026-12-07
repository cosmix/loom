import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { shooter, STEP_TIMEOUT_MS, visit, watchPage } from "../plan-journeys-kit.mjs";

export const FEATURE = "alpha";
export const SECTION = "product/alpha/section_01.md";
export const liveOptions = { identity: "headers", claude: "none", config: { superowners: "ada" } };

export async function withLiveJourney(h, name, run) {
  const contexts = [];
  const errors = [];
  const shot = shooter(process.env.HOSTED_OUT, name);

  async function person(id, profile, expectedError = () => false) {
    const context = await h.as(id, profile);
    contexts.push(context);
    const page = await context.newPage();
    page.setDefaultTimeout(STEP_TIMEOUT_MS);
    await page.setViewportSize({ width: 1440, height: 900 });
    watchPage(
      page,
      {
        push(error) {
          if (!expectedError(error)) errors.push(`${id}: ${error}`);
        },
      },
      [],
    );
    return page;
  }

  try {
    await run({ person, shot });
  } finally {
    await Promise.all(contexts.map((context) => context.close()));
  }
  assert.equal(errors.length, 0, errors.join(" | "));
}

export async function grantRole(h, id, role, feature = FEATURE) {
  const signedIn = await h.fetchAs(id, "/api/server");
  assert.equal(signedIn.status, 200, `GET /api/server as ${id}`);
  await h.grant(feature, id, role);
}

/**
 * Shows the chat panel's list of chats. A panel on a chat, a session or the new chat has the bar's
 * back button ("Back to chats", or "Chats" from a session; it may add the mentions waiting in
 * other chats to its name); the list itself has no such button and heads the panel as "Chats".
 */
export async function showChatList(page) {
  const chat = page.getByRole("complementary", { name: "Chat", exact: true });
  const back = chat.getByRole("button", { name: /^(?:Back to chats|Chats)(?:,|$)/ });
  if (await back.isVisible()) await back.click();
  await chat.getByRole("heading", { name: /^Chats(?: \d+)?$/ }).waitFor();
}

/**
 * The chat composer's send button. It reads "Ask Claude" while the message is for Claude
 * (it says @claude, is a slash command, or continues the sender's conversation with Claude) and
 * "Send" for a message to the people in the chat.
 */
export const sendButton = (chat) => chat.getByRole("button", { name: /^(?:Send|Ask Claude)$/ });

/**
 * Opens the new chat's box on a feature with no chat yet: its list is the empty state, which ends
 * in Start a chat for a person who may start one.
 */
export async function startFirstChat(page) {
  const chat = page.getByRole("complementary", { name: "Chat", exact: true });
  await chat.getByRole("button", { name: "Start a chat", exact: true }).click();
}

export function documentPath(path = SECTION, feature = FEATURE) {
  const source = path.split("/").map(encodeURIComponent).join("/");
  return `/f/${encodeURIComponent(feature)}/source/${source}`;
}

export function visitDocument(h, page, path = SECTION, feature = FEATURE) {
  return visit(page, h.origin, documentPath(path, feature));
}

export function presenceAvatar(page, name) {
  return page
    .getByRole("list", { name: "People here", exact: true })
    .getByRole("button", { name })
    .locator(".live-presence-avatar");
}

/** Your own avatar: the account menu's trigger, the one place the header shows you. */
export function ownAvatar(page, name) {
  return page
    .getByRole("button", { name: `${name}, Account menu`, exact: true })
    .locator(".live-presence-avatar");
}

export const editControl = (page) =>
  page
    .getByRole("link", { name: "Edit", exact: true })
    .or(page.getByRole("button", { name: "Edit", exact: true }));
export const renderedDocument = (page) => page.locator("[data-doc-container]");
export const editor = (page) =>
  page.locator('[aria-label="Document source"][contenteditable="true"]');
export const writeStatus = (page, name) =>
  page.locator("[data-edit-mode]").getByRole("group", { name, exact: true });
export const liveNotice = (page, text) =>
  page
    .getByRole("list", { name: "Live editing notices", exact: true })
    .getByText(text, { exact: true });

export async function openEditor(page) {
  await editControl(page).click();
  await editor(page).waitFor();
  await page
    .getByRole("group", { name: "Editor mode", exact: true })
    .getByRole("button", { name: "Source", exact: true })
    .click();
  await writeStatus(page, "Saved").waitFor();
}

export async function selectLineEnd(page, line, select = 0) {
  const content = editor(page);
  await content.getByText(line, { exact: true }).click();
  await content.press("End");
  for (let i = 0; i < select; i += 1) await content.press("Shift+ArrowLeft");
}

export async function typeText(page, text) {
  await page.keyboard.insertText(text);
  return performance.now();
}

export function waitForEditorText(page, text, timeout = STEP_TIMEOUT_MS) {
  const markers = typeof text === "string" ? [text] : text;
  let lines = editor(page).locator(".cm-line");
  for (const marker of markers) lines = lines.filter({ hasText: marker });
  return lines.first().waitFor({ timeout });
}

export function writeDocument(h, text, path = SECTION) {
  writeFileSync(join(h.repo, "doc", path), text);
}

export async function readSavedFile(h, page, { path = SECTION, deadline } = {}) {
  const timeout = deadline === undefined ? STEP_TIMEOUT_MS : deadline - performance.now();
  assert.ok(timeout > 0, `Save deadline elapsed for ${path}`);
  await writeStatus(page, "Saved").waitFor({ timeout });
  const text = readFileSync(join(h.repo, "doc", path), "utf8");
  assert.ok(deadline === undefined || performance.now() <= deadline, `Saved too late: ${path}`);
  return text;
}

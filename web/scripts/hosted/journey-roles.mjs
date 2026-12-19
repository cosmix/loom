import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  killSockets,
  newSockets,
  planSockets,
  shooter,
  socketAnswers,
  until,
  visit,
} from "../plan-journeys-kit.mjs";
import { sendButton, showChatList, startFirstChat, writeStatus } from "./live-kit.mjs";

export const options = { identity: "headers", claude: "fake", config: { superowners: "ada" } };

const DOCUMENT_PATH = "product/alpha/index.md";
const ALPHA = `/f/alpha/source/${DOCUMENT_PATH}`;
const MATRIX = [
  ["dee", "viewer"],
  ["eli", "commenter"],
  ["fin", "editor"],
  ["gia", "owner"],
];
const button = (root, name) => root.getByRole("button", { name, exact: true });
const chat = (page) => page.getByRole("complementary", { name: "Chat", exact: true });
const newChat = (page) => button(chat(page), /^(New chat|Start a new chat)$/);
const edit = (page) =>
  page.getByRole("link", { name: "Edit", exact: true }).or(button(page, "Edit"));
const mainText = (page, text) => page.getByRole("main").getByText(text, { exact: true });

async function openRoles(page) {
  await button(page, "Roles").click();
  const dialog = page.getByRole("dialog", { name: /Roles/i });
  await dialog
    .getByText("Everyone else who signs in can view this feature.", { exact: true })
    .waitFor();
  return dialog;
}

async function openPerson(h, id, feature = "alpha") {
  const page = await (await h.as(id)).newPage();
  await page.setViewportSize({ width: 1440, height: 1000 });
  const [features, trace] = await Promise.all([
    page.waitForResponse("**/api/features"),
    page.waitForResponse(`**/api/trace/${feature}`),
    visit(page, h.origin, `/f/${feature}/source/product/${feature}/index.md`),
  ]);
  assert.equal(features.status(), 200, `GET /api/features as ${id}`);
  assert.equal(trace.status(), 200, `GET /api/trace/${feature} as ${id}`);
  await mainText(page, h.sentinel(feature)).waitFor();
  return page;
}

async function concludeFixtureChat(page) {
  // A feature with no chat lists none. Conclude a real fixture session so the list has a row.
  assert.ok(process.env.TMUX_TMPDIR, "the roles journey requires the isolated tmux directory");
  const before = planSockets();
  await startFirstChat(page);
  const composer = chat(page).locator("textarea");
  // A message for Claude starts a turn, and so a fake Claude chat socket.
  await composer.fill("@claude Read the fixture vision.");
  await sendButton(chat(page)).click();
  const sockets = await until(
    "the fake Claude chat socket",
    () => {
      const started = newSockets(before);
      return started.length && started.every(socketAnswers) ? started : null;
    },
    20_000,
  );
  killSockets(sockets);
  // The bar's New chat stands whatever the chat's state; the open chat's head says it ended, so
  // the people who open the feature next find it under Ended.
  await chat(page)
    .getByRole("status")
    .filter({ hasText: /^Ended\b/ })
    .waitFor();
}

async function assertControl(control, shown, description) {
  if (shown) await control.waitFor();
  else assert.equal(await control.count(), 0, description);
}

async function checkRoleControls(page, role, shot) {
  const owner = role === "owner";
  const canEdit = role === "editor" || owner;

  // A person who has not opened the chat sees its state only in the chat list, which files a
  // concluded chat (ended, stopped or finished) under its "Ended" group.
  await showChatList(page);
  await chat(page)
    .getByRole("heading", { name: /^Ended \d+$/ })
    .waitFor();
  await assertControl(edit(page), canEdit, `${role} Edit`);
  await assertControl(button(page, "Mark settled"), owner, `${role} Mark settled`);
  await assertControl(newChat(page), canEdit, `${role} New chat`);
  assert.equal(await button(page, "Stop").count(), 0, `${role} Stop without a running turn`);
  await shot(page, `${role}-document-controls`);

  const roles = await openRoles(page);
  await assertControl(button(roles, "Grant"), owner, `${role} grant control`);
  if (owner) await roles.locator("input[role=combobox]").waitFor();
  else assert.equal(await roles.locator("input[role=combobox]").count(), 0, `${role} grant field`);
  await shot(page, `${role}-roles-dialog`);
  await page.keyboard.press("Escape");
  await roles.waitFor({ state: "hidden" });
}

async function checkRefusedSave(page, role, shot) {
  const refusal = await page.evaluate(async (path) => {
    const response = await fetch(`/api/save?path=${path}`, {
      method: "POST",
      headers: { "content-type": "text/plain; charset=utf-8" },
      body: "# Refused journey save\n",
    });
    return { status: response.status, text: await response.text() };
  }, DOCUMENT_PATH);
  assert.equal(refusal.status, 403, `${role} save answered ${refusal.status}: ${refusal.text}`);
  await shot(page, `${role}-save-refused`);
}

async function checkRoleMatrix(h, shot) {
  for (const [id, role] of MATRIX) {
    if (role === "viewer") continue;
    const signedIn = await h.fetchAs(id, "/api/server");
    assert.equal(signedIn.status, 200, `GET /api/server as ${id}`);
    await h.grant("alpha", id, role);
  }
  const editor = await openPerson(h, "fin");
  await concludeFixtureChat(editor);

  for (const [id, role] of MATRIX) {
    const page = role === "editor" ? editor : await openPerson(h, id);
    try {
      await checkRoleControls(page, role, shot);
      if (role === "viewer" || role === "commenter") await checkRefusedSave(page, role, shot);
    } finally {
      await page.context().close();
    }
  }
}

async function inviteBo(h, shot) {
  const ada = await openPerson(h, "ada");
  try {
    const roles = await openRoles(ada);
    const invitee = roles.locator("input[role=combobox]");
    await invitee.fill("bo@example.com");
    await roles
      .locator("select")
      .filter({ has: ada.locator('option[value="owner"]') })
      .selectOption("editor");
    const [granted] = await Promise.all([
      ada.waitForResponse(
        (response) =>
          new URL(response.url()).pathname === "/api/roles/set" &&
          response.request().method() === "POST",
      ),
      button(roles, "Grant").click(),
    ]);
    assert.equal(
      granted.status(),
      200,
      `Pending grant answered ${granted.status()}: ${await granted.text()}`,
    );
    await roles.getByText("Not signed in yet", { exact: true }).waitFor();
    await roles.getByText("bo@example.com", { exact: true }).first().waitFor();
    await shot(ada, "bo-invited-by-email");
  } finally {
    await ada.context().close();
  }
}

async function editAsBo(h, page, shot) {
  const sentence = "Bo edited alpha after claiming the email grant.";
  const file = join(h.repo, "doc", DOCUMENT_PATH);
  await edit(page).click();
  const editor = page.locator(".cm-content[contenteditable=true]");
  await editor.press("Control+End");
  await page.keyboard.insertText(`\n${sentence}\n`);
  // Hosted editing has no Save button: the status line reports when the file holds the edit.
  await writeStatus(page, "Saved").waitFor();
  assert.ok(
    readFileSync(file, "utf8").includes(sentence),
    "Bo's edit reached the fixture file once the status read Saved",
  );
  await button(page, "Done").click();
  await editor.waitFor({ state: "detached" });
  await mainText(page, sentence).waitFor();
  await shot(page, "bo-edited-alpha");
  await visit(page, h.origin, ALPHA);
  await mainText(page, sentence).waitFor();
}

async function lowerBo(h, bo, shot) {
  await edit(bo).waitFor();
  const url = bo.url();
  const timeOrigin = await bo.evaluate(() => performance.timeOrigin);
  await Promise.all([
    edit(bo).waitFor({ state: "detached", timeout: 5_000 }),
    h.grant("alpha", "bo", "viewer"),
  ]);
  assert.equal(bo.url(), url, "Bo stayed on alpha's open document");
  assert.equal(
    await bo.evaluate(() => performance.timeOrigin),
    timeOrigin,
    "Bo's document reloaded",
  );
  assert.equal(await mainText(bo, h.sentinel("alpha")).isVisible(), true, "Bo still reads alpha");
  await shot(bo, "edit-disappears-on-open-document");
}

async function checkOwnerProtection(h, shot) {
  const signedIn = await h.fetchAs("cy", "/api/server");
  assert.equal(signedIn.status, 200, "GET /api/server as Cy");
  await h.grant("beta", "bo", "owner");
  await h.grant("beta", "cy", "owner");

  const bo = await openPerson(h, "bo", "beta");
  const dialog = await openRoles(bo);
  const cy = dialog.getByText("cy@example.com", { exact: true }).first();
  await cy.waitFor();
  const row = cy.locator(
    'xpath=ancestor::*[ancestor::*[@role="dialog"] and not(.//*[normalize-space(.)="bo@example.com"])][last()]',
  );
  await row.getByText("Owner", { exact: true }).waitFor();
  assert.equal(
    await row.locator("select, button, [role=button], [role=combobox], [role=menuitem]").count(),
    0,
    "Bo has no role menu on Cy's owner row",
  );
  await shot(bo, "other-owner-has-no-role-menu");

  const refusal = await bo.evaluate(async () => {
    const response = await fetch("/api/roles/set", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ feature: "beta", who: "cy", role: "viewer" }),
    });
    return { status: response.status, body: await response.json() };
  });
  assert.equal(refusal.status, 403, `Lowering another owner: ${JSON.stringify(refusal)}`);
  assert.equal(refusal.body.error, "owner_protected");
  await shot(bo, "other-owner-protected-by-server");
}

async function checkLogs(h) {
  const expected = {
    alpha: [
      ["eli", "granted", "commenter"],
      ["fin", "granted", "editor"],
      ["gia", "granted", "owner"],
      ["bo", "granted", "editor"],
      ["bo", "role_changed", "viewer"],
    ],
    beta: [
      ["bo", "granted", "owner"],
      ["cy", "granted", "owner"],
    ],
  };
  for (const [feature, changes] of Object.entries(expected)) {
    const response = await h.fetchAs("ada", `/api/roles?feature=${feature}`);
    assert.equal(response.status, 200, `GET /api/roles for ${feature}`);
    const { log } = await response.json();
    assert.deepEqual(
      log.map(({ subject, kind, role }) => [subject, kind, role]).sort(),
      changes.sort(),
      `${feature} role log`,
    );
    for (const { actor, subject_kind: subjectKind, at } of log) {
      assert.equal(actor?.id, "ada", "role change actor");
      assert.equal(subjectKind, "person", "role change subject kind");
      assert.ok(Number.isFinite(Date.parse(at)), "role change has a timestamp");
    }
  }
}

export default async function (h) {
  const response = await h.fetchAs("ada", "/api/server");
  assert.equal(response.status, 200, "GET /api/server as Ada");
  const { read_only: readOnly } = await response.json();
  assert.equal(readOnly.length, 0, `Missing prerequisite: ${JSON.stringify(readOnly)}`);

  const shot = shooter(process.env.HOSTED_OUT, "roles");
  await checkRoleMatrix(h, shot);
  await inviteBo(h, shot);
  const bo = await openPerson(h, "bo");
  try {
    await editAsBo(h, bo, shot);
    await lowerBo(h, bo, shot);
  } finally {
    await bo.context().close();
  }
  await checkOwnerProtection(h, shot);
  await checkLogs(h);
}

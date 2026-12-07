import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { STEP_TIMEOUT_MS } from "../plan-journeys-kit.mjs";
import { measureArrival } from "./journey-comments.mjs";
import {
  FEATURE,
  SECTION,
  grantRole,
  liveOptions,
  openEditor,
  renderedDocument,
  selectLineEnd,
  visitDocument,
  withLiveJourney,
  writeDocument,
} from "./live-kit.mjs";

export const options = { ...liveOptions, config: { ...liveOptions.config, version_pause_secs: 2 } };

const SECOND_SECTION = `product/${FEATURE}/section_02.md`;
const SECOND_LINE = "The controller reports its operational status.";
const EDIT = "Keep the specification aligned with the controller.";
const SECOND_EDIT = "It also reports maintenance windows.";
const COMMITTER = "Hosted Journeys";
const COMMIT_ROUTE = `/api/feature/commit?feature=${FEATURE}`;

const button = (scope, name) => scope.getByRole("button", { name, exact: true });
const dialog = (page, name) => page.getByRole("dialog", { name, exact: true });
const reviews = (page) => dialog(page, "Reviews");
const text = (scope, value) => scope.getByText(value, { exact: true });
const reviewer = (page, name) =>
  reviews(page)
    .getByRole("list", { name: "Reviewers" })
    .getByRole("listitem")
    .filter({ has: text(page, name) });

function git(h, ...args) {
  const env = Object.fromEntries(
    Object.entries(process.env).filter(([key]) => !key.startsWith("GIT_")),
  );
  return execFileSync("git", args, {
    cwd: h.repo,
    encoding: "utf8",
    timeout: STEP_TIMEOUT_MS,
    env: { ...env, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1" },
  }).trim();
}

function seedSecondSection(h) {
  // The fixture scopes its initial commit identity to that command. Set it for later commits.
  appendFileSync(
    join(h.repo, ".git", "config"),
    `\n[user]\n\tname = ${COMMITTER}\n\temail = journeys@example.test\n[commit]\n\tgpgsign = false\n`,
  );
  writeDocument(h, `# Controller status\n\n${SECOND_LINE}\n`, SECOND_SECTION);
  const path = `doc/${SECOND_SECTION}`;
  git(h, "add", "--", path);
  git(h, "commit", "--quiet", "-m", "Seed the second specification section", "--", path);
}

// The heading's "Request review" opens the picker directly, also once reviewers exist.
async function prepareRequest(owner, candidates) {
  await button(owner, "Request review").click();
  const picker = dialog(owner, "Request review");
  for (const candidate of candidates) {
    await picker.getByRole("checkbox", { name: candidate, exact: true }).check();
  }
  return button(picker, "Send review request");
}

async function approve(page, owner, before, after, label) {
  await button(page, before).click();
  await button(reviews(page), "Approve").click();
  const answer = dialog(page, "Approve");
  await measureArrival(
    label,
    () => button(answer, "Approve version").click(),
    (timeout) => button(owner, after).waitFor({ timeout }),
  );
  await text(reviews(page), "Version approved.").waitFor();
  await button(reviews(page), "Close").click();
}

async function collectApprovals({ owner, writer, commenter }) {
  // Check the entry for a settleable document with no reviewers in each role.
  await button(writer, "Reviews").waitFor();
  await button(commenter, "Reviews").waitFor();
  await button(owner, "Reviews").waitFor();
  const send = await prepareRequest(owner, ["Bo · editor", "Carol · commenter"]);
  await measureArrival(
    "Review requests",
    () => send.click(),
    (timeout) =>
      Promise.all([
        button(writer, "0 of 2 approved").waitFor({ timeout }),
        button(commenter, "0 of 2 approved").waitFor({ timeout }),
      ]),
  );
  await dialog(owner, "Request review").waitFor({ state: "hidden" });
  await button(owner, "0 of 2 approved").waitFor();
  await approve(writer, owner, "0 of 2 approved", "1 of 2 approved", "Bo's approval");
  await approve(commenter, owner, "1 of 2 approved", "2 of 2 approved", "Carol's approval");
}

async function renewApproval(h, { owner, writer, commenter, shot }) {
  assert.equal(
    await button(writer, "Mark settled").count(),
    0,
    "Editors cannot mark a document settled",
  );
  await openEditor(writer);
  await selectLineEnd(writer, "The alpha specification.");
  await measureArrival(
    "Approvals becoming stale after Bo's edit",
    () => writer.keyboard.insertText(` ${EDIT}`),
    (timeout) =>
      Promise.all([
        button(owner, "0 of 2 approved · 2 stale").waitFor({ timeout }),
        button(commenter, "0 of 2 approved · 2 stale").waitFor({ timeout }),
      ]),
  );
  await shot(owner, "both-approvals-stale");

  await button(commenter, "0 of 2 approved · 2 stale").click();
  await reviewer(commenter, "Carol")
    .getByRole("link", { name: "See what changed", exact: true })
    .click();
  const compared = dialog(commenter, "What changed");
  await compared.locator(".diff-rendered").filter({ hasText: EDIT }).waitFor();
  await measureArrival(
    "Carol's approval from the comparison",
    () => button(compared, "Approve this version").click(),
    (timeout) => button(owner, "1 of 2 approved · 1 stale").waitFor({ timeout }),
  );
  await text(compared, "Version approved.").waitFor();
  await button(compared, "Close").click();
  await button(reviews(commenter), "Close").click();
  await visitDocument(h, writer);
  await text(renderedDocument(writer), `The alpha specification. ${EDIT}`).waitFor();
  assert.equal(
    await button(writer, "Mark settled").count(),
    0,
    "Editors cannot settle the edited version",
  );
}

async function settleDocument(h, { owner, shot }) {
  await button(owner, "Mark settled").click();
  const confirm = dialog(owner, "Settle with open items?");
  const reviewer = (name, state) =>
    confirm.getByRole("listitem").filter({ hasText: name }).filter({ hasText: state });
  await reviewer("Bo", "Stale approval").waitFor();
  await reviewer("Carol", "Approved").waitFor();
  await measureArrival(
    "Settle commit",
    () => button(confirm, "Settle anyway").click(),
    (timeout) => owner.locator('.trace-settle-button[data-phase="committed"]').waitFor({ timeout }),
  );

  assert.equal(git(h, "log", "-1", "--format=%an|%cn"), `Ada|${COMMITTER}`);
  assert.equal(
    git(h, "diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"),
    `doc/${SECTION}`,
  );

  await button(owner, "History").click();
  const history = owner.getByRole("complementary", { name: "Document history", exact: true });
  const settleRow = history
    .getByRole("list", { name: "Document versions" })
    .locator(".history-entry")
    .filter({ has: text(owner, "Reviews at settlement") });
  await text(settleRow, "Bo · Stale approval").waitFor();
  await text(settleRow, "Carol · Approved").waitFor();
  await text(settleRow, "0 open threads").waitFor();
  await shot(owner, "reviews-at-settlement");
}

async function commitSecondSection(h, { owner, writer, shot }) {
  await visitDocument(h, owner, SECOND_SECTION);
  await visitDocument(h, writer, SECOND_SECTION);
  await openEditor(writer);
  await selectLineEnd(writer, SECOND_LINE);
  await measureArrival(
    "Second section edit",
    () => writer.keyboard.insertText(` ${SECOND_EDIT}`),
    (timeout) =>
      text(renderedDocument(owner), `${SECOND_LINE} ${SECOND_EDIT}`).waitFor({ timeout }),
  );

  const path = `doc/${SECOND_SECTION}`;
  const message = "Document maintenance windows";
  const baseline = git(h, "rev-parse", "HEAD");
  assert.equal(
    await button(writer, "Commit changes").count(),
    0,
    "Editors have no Commit changes control",
  );
  const forbidden = await writer.request.post(COMMIT_ROUTE, {
    headers: { origin: h.origin },
    timeout: STEP_TIMEOUT_MS,
    data: { paths: [path], message },
  });
  assert.equal(forbidden.status(), 403, "The server must refuse Commit changes by an editor");
  assert.equal((await forbidden.json()).error, "forbidden_role");
  assert.equal(git(h, "rev-parse", "HEAD"), baseline, "A refused commit must leave HEAD unchanged");

  await button(owner, "Commit changes").click();
  const commit = dialog(owner, "Commit changes");
  const documents = commit.getByRole("list", { name: "Changed documents" });
  await text(documents, path).waitFor();
  assert.deepEqual(await documents.getByRole("listitem").allTextContents(), [path]);
  await commit.getByRole("textbox", { name: "Commit message", exact: true }).fill(message);
  await button(commit, "Commit changes").click();
  await text(commit, /^Committed as /).waitFor();
  assert.equal(git(h, "log", "-1", "--format=%an|%cn|%s"), `Ada|${COMMITTER}|${message}`);
  assert.equal(git(h, "diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"), path);
  await shot(owner, "owner-committed-second-section");
  await button(commit, "Close").click();
}

async function checkWithdrawal(h, { owner, writer, shot }) {
  await visitDocument(h, writer, SECOND_SECTION);
  const send = await prepareRequest(owner, ["Carol · commenter"]);
  await measureArrival(
    "Review request on the second section",
    () => send.click(),
    (timeout) => button(writer, "0 of 1 approved").waitFor({ timeout }),
  );
  await button(writer, "0 of 1 approved").click();
  const carol = reviewer(writer, "Carol");
  await text(carol, /^Requested/).waitFor();
  await measureArrival(
    "Review withdrawal after lowering Carol's role",
    () => h.grant(FEATURE, "carol", "viewer"),
    (timeout) => text(carol, /^withdrawn: can no longer comment/).waitFor({ timeout }),
    5_000,
  );
  await shot(writer, "review-withdrawn");
}

export default async function journey(h) {
  seedSecondSection(h);
  await grantRole(h, "ada", "owner");
  await grantRole(h, "bo", "editor");
  await grantRole(h, "carol", "commenter");
  await withLiveJourney(h, "reviews", async ({ person, shot }) => {
    const owner = await person("ada", { name: "Ada" });
    const writer = await person("bo", { name: "Bo" });
    const commenter = await person("carol", { name: "Carol" });
    for (const page of [owner, writer, commenter]) await visitDocument(h, page);
    const people = { owner, writer, commenter, shot };
    await collectApprovals(people);
    await renewApproval(h, people);
    await settleDocument(h, people);
    await commitSecondSection(h, people);
    await checkWithdrawal(h, people);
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

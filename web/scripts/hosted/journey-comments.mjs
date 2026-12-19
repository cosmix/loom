import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { pathToFileURL } from "node:url";
import { verdict } from "../live-load/stats.mjs";
import { STEP_TIMEOUT_MS, until, visit } from "../plan-journeys-kit.mjs";
import {
  FEATURE,
  SECTION,
  editor,
  grantRole,
  liveOptions,
  openEditor,
  renderedDocument,
  selectLineEnd,
  visitDocument,
  withLiveJourney,
  writeDocument,
} from "./live-kit.mjs";

export const options = liveOptions;

const PASSAGE = "The amber relay remains online.";
const FIRST_COMMENT = "Check how long the relay stays online.";
const INSERTION = "The controller monitors this relay.";
const SUGGESTION = "The relay stays online during maintenance.";
const SUMMARY = `${FEATURE}/product/section_01`;
const SENTENCE = "The controller uses a separate route for alerts.";
const CITED_SECTION = "## Routing\n\nAlerts travel over a separate route.\n";
const DOC_PATH = `doc/${SECTION}`;

const button = (scope, name) => scope.getByRole("button", { name, exact: true });
const text = (scope, value) => scope.getByText(value, { exact: true });
const panel = (page) => page.getByRole("complementary", { name: "Comments", exact: true });
const toolbar = (page) => page.getByRole("group", { name: "Document comments", exact: true });
const thread = (page, body = FIRST_COMMENT) =>
  panel(page)
    .getByRole("article", { name: "Comment thread", exact: true })
    .filter({ has: text(page, body) });
const marker = (scope, quote) => button(scope, `Open comment thread · ${quote}`);
const passageMarkers = (page) => page.getByRole("group", { name: "Passage comments" });
const openCount = (page, n) => button(toolbar(page), `${n} open comment${n === 1 ? "" : "s"}`);

export async function measureArrival(label, send, receive, timeout = STEP_TIMEOUT_MS) {
  const started = performance.now();
  const rendered = Promise.resolve()
    .then(() => receive(timeout))
    .then(
      () => performance.now() - started,
      (cause) => {
        throw new Error(`${label}: receiver did not render within ${timeout} ms`, { cause });
      },
    );
  const [elapsed] = await Promise.all([rendered, Promise.resolve().then(send)]);
  assert.ok(
    elapsed <= timeout,
    `${label}: rendered in ${elapsed.toFixed(1)} ms, limit ${timeout} ms`,
  );
  console.log(`${label} reached the receiver in ${elapsed.toFixed(1)} ms`);
  return elapsed;
}

function sha256(text) {
  return `sha256:${createHash("sha256").update(text).digest("hex")}`;
}

function seedSummary(h) {
  const source = `# Scope\n\n${PASSAGE}\n\n${CITED_SECTION}`;
  writeDocument(h, source);
  const summaryPath = `doc/loom/summaries/${SUMMARY}.md`;
  const link = relative(dirname(summaryPath), DOC_PATH);
  const summary = [
    "---",
    "kind: document",
    `of: ${DOC_PATH}`,
    `file: ${sha256(source)}`,
    "cites:",
    `  ${DOC_PATH}#routing: ${sha256(CITED_SECTION)}`,
    "---",
    "# Scope summary",
    "",
    `${SENTENCE} [§](${link}#routing)`,
    "",
  ].join("\n");
  const file = join(h.repo, summaryPath);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, summary);
}

/** Selects the passage and opens its comment box. A re-render of the document can drop the
 * selection before the toolbar reads it, so the selection is made again until the button shows. */
async function commentOnPassage(commenter) {
  const comment = button(toolbar(commenter), "Comment");
  await until("the selection toolbar offers Comment", async () => {
    await text(renderedDocument(commenter), PASSAGE).evaluate((element) => {
      const range = document.createRange();
      range.selectNodeContents(element);
      const selection = document.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
    });
    return comment.waitFor({ timeout: 2_000 }).then(
      () => true,
      () => false,
    );
  });
  await comment.click();
}

async function startPassageComment(commenter, writer) {
  await openCount(writer, 0).click();
  // No threads at all: the empty state's figure and title, then how a thread starts.
  await panel(writer).getByRole("status").filter({ hasText: "No comments yet." }).waitFor();
  await commentOnPassage(commenter);
  await panel(commenter).getByRole("textbox", { name: "Comment on passage" }).fill(FIRST_COMMENT);
  const elapsed = await measureArrival(
    "New passage comment",
    () => button(panel(commenter), "Post comment").click(),
    (timeout) =>
      Promise.all([
        text(thread(writer), FIRST_COMMENT).waitFor({ timeout }),
        marker(passageMarkers(writer), PASSAGE).waitFor({ timeout }),
        waitForUnderline(writer, PASSAGE, timeout),
      ]),
    1_000,
  );
  await marker(passageMarkers(writer), PASSAGE).click();
  await text(thread(writer), FIRST_COMMENT).waitFor();
  await button(panel(writer), "Close comments").click();
  return elapsed;
}

async function waitForUnderline(page, quote, timeout, paragraph = "") {
  await page.waitForFunction(
    ({ quote, paragraph }) => {
      const highlight = CSS.highlights?.get("comment-passages");
      const doc = document.querySelector("[data-doc-container]");
      return (
        doc?.textContent.includes(paragraph) &&
        highlight &&
        [...highlight].some((range) => range.toString() === quote)
      );
    },
    { quote, paragraph },
    { timeout, polling: 50 },
  );
}

async function selectWord(writer, line, prefix, word) {
  await editor(writer).getByText(line, { exact: true }).click();
  await editor(writer).press("Home");
  for (const _ of prefix) await writer.keyboard.press("ArrowRight");
  for (const _ of word) await writer.keyboard.press("Shift+ArrowRight");
}

async function movePassage(writer, reader) {
  await openEditor(writer);
  await selectLineEnd(writer, "# Scope");
  await measureArrival(
    "Paragraph above the comment",
    () => writer.keyboard.insertText(`\n\n${INSERTION}`),
    (timeout) => waitForUnderline(reader, PASSAGE, timeout, INSERTION),
  );
  const changed = PASSAGE.replace("amber", "green");
  await selectWord(writer, PASSAGE, "The ", "amber");
  await measureArrival(
    "Edit inside the comment",
    () => writer.keyboard.insertText("green"),
    (timeout) => waitForUnderline(reader, changed, timeout),
  );
  await marker(writer, PASSAGE).click();
  await text(thread(writer), FIRST_COMMENT).waitFor();
  return changed;
}

async function prepareReply(page, body, replacement) {
  const current = thread(page);
  await button(current, "Reply").click();
  await current.getByRole("textbox", { name: "Reply", exact: true }).fill(body);
  if (replacement !== undefined) {
    await current.getByRole("checkbox", { name: "Suggest an edit", exact: true }).check();
    await current.getByRole("textbox", { name: "Replacement text", exact: true }).fill(replacement);
  }
  return button(current, "Post reply");
}

async function checkSuggestionCredit(reader, timeout) {
  const path = new URLSearchParams({ path: SECTION });
  await until(
    "history credits Carol and Bo for the suggestion",
    async () => {
      const response = await reader.request.get(`/api/history?${path}`, { timeout });
      assert.equal(response.status(), 200, "Read history after applying the suggestion");
      const { versions } = await response.json();
      return versions.some(
        ({ people }) =>
          people.some(({ role, author }) => role === "contributor" && author.id === "carol") &&
          people.some(({ role, author }) => role === "accepter" && author.id === "bo"),
      );
    },
    timeout,
  );
}

async function acceptSuggestion({ writer, reader, commenter }, changed) {
  const suggestedEdit = (page) => thread(page).getByRole("group", { name: "Suggested edit" });
  const reply = await prepareReply(
    commenter,
    "Keep the relay available during maintenance.",
    SUGGESTION,
  );
  await measureArrival(
    "Suggested edit",
    () => reply.click(),
    (timeout) => suggestedEdit(writer).waitFor({ timeout }),
  );
  await suggestedEdit(commenter).waitFor();
  assert.equal(
    await button(thread(commenter), "Accept").count(),
    0,
    "Commenters cannot accept suggestions",
  );

  await selectWord(writer, changed, "The ", "green");
  const current = changed.replace("green", "white");
  await measureArrival(
    "Edit after the suggestion",
    () => writer.keyboard.insertText("white"),
    (timeout) => waitForUnderline(reader, current, timeout),
  );
  await button(thread(writer), "Accept").click();
  const dialog = writer.getByRole("dialog", { name: "This passage changed", exact: true });
  await text(dialog, current).waitFor();
  await text(dialog, SUGGESTION).waitFor();

  await measureArrival(
    "Accepted suggestion",
    () => button(dialog, "Confirm").click(),
    (timeout) =>
      Promise.all([
        text(renderedDocument(reader), SUGGESTION).waitFor({ timeout }),
        text(thread(commenter), /^Accepted by Bo/).waitFor({ timeout }),
        checkSuggestionCredit(reader, timeout),
      ]),
  );
  await editor(writer).getByText(SUGGESTION, { exact: true }).waitFor();
}

async function removeAndResolve({ writer, reader, commenter }) {
  // Accepting resolves the thread. Reopen it before testing passage removal.
  await button(thread(writer), "Reopen").waitFor();
  await measureArrival(
    "Reopened thread",
    () => button(thread(writer), "Reopen").click(),
    (timeout) => button(thread(commenter), "Resolve").waitFor({ timeout }),
  );
  await openCount(reader, 1).click();
  await button(panel(reader).getByRole("group", { name: "Status", exact: true }), "All").click();
  // The editor wraps the sentence beside the open panel, and End stops at the wrapped line's
  // visual end, so selecting back from it leaves part of the passage. A triple click takes the
  // whole line.
  await editor(writer).getByText(SUGGESTION, { exact: true }).click({ clickCount: 3 });
  await measureArrival(
    "Passage removal",
    () => writer.keyboard.press("Backspace"),
    (timeout) => text(thread(reader), "Passage removed").waitFor({ timeout }),
  );
  await measureArrival(
    "Thread resolution",
    () => button(thread(writer), "Resolve").click(),
    (timeout) => text(thread(commenter), /^Resolved by Bo/).waitFor({ timeout }),
  );

  const body = "Thanks, that addresses my concern.";
  const reply = await prepareReply(commenter, body);
  await measureArrival(
    "Reply on a resolved thread",
    () => reply.click(),
    (timeout) => text(thread(reader), body).waitFor({ timeout }),
  );
  await text(thread(reader), /^Resolved by Bo/).waitFor();
  await openCount(reader, 0).waitFor();
}

async function checkSummaryThread(h, { commenter, reader }) {
  await visit(commenter, h.origin, `/f/${FEATURE}/product/section_01`);
  const sentence = commenter.locator("[data-sentence-id]").filter({ hasText: SENTENCE });
  const id = await sentence.getAttribute("data-sentence-id");
  assert.ok(id, "The summary must render a sentence ID");
  const query = new URLSearchParams({ feature: FEATURE, summary: SUMMARY });
  const route = `/api/comments/summary?${query}`;
  const placement = await commenter.request.get(route);
  assert.equal(placement.status(), 200, "Read comment placement for the summary");
  const anchors = (await placement.json()).passages[id];
  assert.equal(anchors?.length, 1, "The summary sentence must cite one source passage");
  assert.equal(anchors[0].doc_path, DOC_PATH);
  assert.equal(anchors[0].quote, CITED_SECTION);

  // The concept view exposes the sentence but has no summary comment composer.
  const body = "Can alert traffic use that route during maintenance?";
  let postedId;
  await measureArrival(
    "Summary comment on its source",
    async () => {
      const response = await commenter.request.post("/api/comments/thread", {
        headers: { origin: h.origin },
        timeout: STEP_TIMEOUT_MS,
        data: {
          feature: FEATURE,
          doc_path: DOC_PATH,
          kind: "passage",
          anchors,
          summary_id: SUMMARY,
          summary_quote: SENTENCE,
          body,
        },
      });
      assert.equal(response.status(), 200, `Post summary comment: ${await response.text()}`);
      postedId = (await response.json()).thread.id;
    },
    (timeout) =>
      Promise.all([
        text(thread(reader, body), body).waitFor({ timeout }),
        passageMarkers(reader)
          .getByRole("button", { name: /^Open comment thread · .*Routing/ })
          .waitFor({ timeout }),
      ]),
  );
  await thread(reader, body).locator("blockquote").filter({ hasText: SENTENCE }).waitFor();
  const after = await commenter.request.get(route);
  assert.equal(after.status(), 200);
  assert.ok(
    (await after.json()).by_sentence[id]?.includes(postedId),
    "Thread is linked to the summary sentence",
  );
}

async function sampleComments(h, { commenter, reader }, first) {
  await visitDocument(h, commenter);
  const samples = [first];
  for (let i = 1; i < 20; i += 1) {
    const body = `Document review comment ${i}.`;
    await button(toolbar(commenter), "Comment on document").click();
    await panel(commenter).getByRole("textbox", { name: "Comment on document" }).fill(body);
    samples.push(
      await measureArrival(
        `Document comment ${i}`,
        () => button(panel(commenter), "Post comment").click(),
        (timeout) => text(thread(reader, body), body).waitFor({ timeout }),
      ),
    );
    await text(thread(commenter, body), body).waitFor();
  }
  const { p95, pass } = verdict({ samples, threshold_ms: 1_000 });
  assert.ok(
    pass,
    `Comment propagation p95 ${p95.toFixed(1)} ms across ${samples.length} samples exceeds 1 s`,
  );
  console.log(`Comment propagation p95 ${p95.toFixed(1)} ms across ${samples.length} new comments`);
}

export default async function journey(h) {
  seedSummary(h);
  await grantRole(h, "ada", "owner");
  await grantRole(h, "bo", "editor");
  await grantRole(h, "carol", "commenter");
  await withLiveJourney(h, "comments", async ({ person, shot }) => {
    const reader = await person("ada", { name: "Ada" });
    const writer = await person("bo", { name: "Bo" });
    const commenter = await person("carol", { name: "Carol" });
    for (const page of [reader, writer, commenter]) {
      await visitDocument(h, page);
      await text(renderedDocument(page), PASSAGE).waitFor();
    }
    const people = { reader, writer, commenter };
    const first = await startPassageComment(commenter, writer);
    const changed = await movePassage(writer, reader);
    await acceptSuggestion(people, changed);
    await removeAndResolve(people);
    await shot(reader, "removed-and-resolved-passage");
    await checkSummaryThread(h, people);
    await sampleComments(h, people, first);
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

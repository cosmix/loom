import assert from "node:assert/strict";
import { shooter, visit } from "../plan-journeys-kit.mjs";

export const options = { identity: "headers", claude: "fake", config: { superowners: "ada" } };

const ALPHA = "/f/alpha/source/product/alpha/index.md";
const controls = (page, name) =>
  page.getByRole("button", { name, exact: true }).or(page.getByRole("link", { name, exact: true }));

async function checkHome(page, h, shot) {
  await visit(page, h.origin, "/");
  const features = page.getByRole("list", { name: "Features", exact: true });
  for (const feature of ["alpha", "beta"]) {
    await features
      .getByRole("link", { name: feature, exact: true })
      .getByText("Viewer", { exact: true })
      .waitFor();
  }
  assert.equal(await page.getByText("Start a conversation", { exact: true }).count(), 0);
  await shot(page, "home-as-viewer");
}

async function checkVision(page, h, shot) {
  await visit(page, h.origin, ALPHA);
  await page.getByRole("main").getByText(h.sentinel("alpha"), { exact: true }).waitFor();
  for (const name of [
    "Edit",
    /^(New chat|Start a chat|Start a new chat)$/,
    /^(Mark settled|Settle|Unsettle)/i,
  ]) {
    assert.equal(await controls(page, name).count(), 0, `Viewer's vision control ${name}`);
  }
  await shot(page, "read-alpha");

  await page.getByRole("button", { name: "Roles", exact: true }).click();
  const roles = page.getByRole("dialog", { name: /Roles/i });
  await roles
    .getByText("Everyone else who signs in can view this feature.", { exact: true })
    .waitFor();
  assert.equal(await roles.getByRole("combobox").count(), 0, "Carol sees no role or grant field");
  assert.equal(await roles.getByRole("button", { name: "Grant", exact: true }).count(), 0);
  await shot(page, "roles-read-only");
}

async function checkSearch(page, h, shot) {
  await visit(page, h.origin, "/files");
  const input = page.getByRole("searchbox", { name: "Search documents", exact: true });
  await input.fill(h.sentinel("beta"));
  await input.press("Enter");
  const results = page.getByRole("list", { name: "Search results", exact: true });
  const hit = results.getByRole("button").filter({ hasText: h.sentinel("beta") });
  await hit.waitFor();
  await shot(page, "search-finds-beta");
  await hit.click();
  await page.getByRole("main").getByText(h.sentinel("beta"), { exact: true }).waitFor();
  await shot(page, "read-beta-from-search");
}

async function checkOtherPages(page, h, shot) {
  await page.goto(`${h.origin}/f/does-not-exist`);
  await page.getByRole("main").getByText("No feature here.", { exact: true }).waitFor();
  await shot(page, "no-feature-here");

  await visit(page, h.origin, "/");
  const shelf = page.getByRole("region", { name: "Standalone plans", exact: true });
  // The shelf starts folded; its title is the disclosure button (the count beside it is drawn only).
  await shelf.getByRole("button", { name: "Standalone plans", exact: true }).click();
  await shelf.getByRole("link", { name: "Shelf", exact: true }).click();
  await page.getByRole("main").getByText("A standalone plan.", { exact: true }).waitFor();
  assert.equal(await controls(page, "Edit").count(), 0, "Carol has no Edit on PLAN-shelf");
  await shot(page, "read-standalone-plan");
}

export default async function (h) {
  const response = await h.fetchAs("ada", "/api/server");
  assert.equal(response.status, 200, "GET /api/server as Ada");
  const { read_only: readOnly } = await response.json();
  assert.equal(readOnly.length, 0, `Missing prerequisite: ${JSON.stringify(readOnly)}`);

  const context = await h.as("carol");
  try {
    const page = await context.newPage();
    const shot = shooter(process.env.HOSTED_OUT, "viewer");
    await checkHome(page, h, shot);
    await checkVision(page, h, shot);
    await checkSearch(page, h, shot);
    await checkOtherPages(page, h, shot);
  } finally {
    await context.close();
  }
}

import assert from "node:assert/strict";

export const options = { identity: "open" };

const NICKNAME = "River Reader";
const BANNER = "Open planner: anyone with this address can join under any name.";

async function checkHome(page, url) {
  const response = await page.goto(url);
  assert.equal(response?.status(), 200, "open planner home status");
}

export default async function (h) {
  const context = await h.as(null);
  try {
    const page = await context.newPage();
    page.setDefaultTimeout(15_000);
    await checkHome(page, h.url);
    const prompt = page.getByRole("dialog", { name: /nickname/i });
    await prompt.getByRole("textbox").fill(NICKNAME);
    await prompt.getByRole("button").click();
    await prompt.waitFor({ state: "hidden" });

    const banner = page.getByText(BANNER, { exact: true });
    await banner.waitFor();
    const header = page.locator("header.plan-header");
    // The header folds the account button to its avatar, so the name is only in its accessible name.
    const name = header.getByRole("button", { name: `${NICKNAME}, Account menu`, exact: true });
    await name.waitFor();
    await name.click();
    const account = page.getByRole("dialog", { name: "Account" });
    await account.getByRole("button", { name: "Change nickname", exact: true }).waitFor();
    assert.equal(await account.getByText("Sign out", { exact: true }).count(), 0);

    const document = await page.goto(`${h.url}/f/alpha/source/product/alpha/index.md`);
    assert.equal(document?.status(), 200, "open planner document status");
    await page
      .locator("[data-doc-container]")
      .getByText(h.sentinel("alpha"), { exact: true })
      .waitFor();
    await banner.waitFor();

    const origin = h.origin;
    await h.kill();
    await h.restart();
    assert.equal(h.origin, origin, "open planner should restart on the same origin");
    await checkHome(page, h.url);
    await name.waitFor();
    assert.equal(await prompt.isVisible(), false, "restart should preserve the saved nickname");
  } finally {
    await context.close();
  }
}

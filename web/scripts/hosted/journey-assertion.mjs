import assert from "node:assert/strict";

export const options = { identity: "assertion" };

const isDocumentResponse = (response) => {
  const url = new URL(response.url());
  return url.pathname === "/api/doc" && url.searchParams.get("path") === "product/alpha/index.md";
};

async function visitWithAssertion(page, h) {
  const socketUrl = new URL("/ws", h.origin);
  socketUrl.protocol = "ws:";
  const hello = page
    .waitForEvent("websocket", {
      predicate: (socket) => socket.url() === socketUrl.href,
      timeout: 15_000,
    })
    .then((socket) =>
      socket.waitForEvent("framereceived", {
        predicate: ({ payload }) =>
          typeof payload === "string" && JSON.parse(payload).type === "hello",
        timeout: 15_000,
      }),
    );
  // The vision page reads the document itself, after its lazy chunks load. Wait for that read
  // so it cannot arrive later and be taken for the click's refusal.
  const trustedRead = page.waitForResponse(isDocumentResponse);
  const [response, { payload }] = await Promise.all([page.goto(`${h.url}/f/alpha/vision`), hello]);
  assert.equal(response?.status(), 200, "vision status with trusted assertion");
  assert.equal(JSON.parse(payload).you?.person?.id, "ada", "hello person with trusted assertion");
  assert.equal((await trustedRead).status(), 200, "page document read with trusted assertion");
}

export default async function (h) {
  const context = await h.as("ada", { name: "Ada Lovelace" });
  try {
    const page = await context.newPage();
    page.setDefaultTimeout(15_000);
    await visitWithAssertion(page, h);
    const source = page.getByRole("link", { name: "Read the full vision", exact: true });
    await source.waitFor();

    h.useUntrustedAssertionKey();
    const [refusal] = await Promise.all([page.waitForResponse(isDocumentResponse), source.click()]);
    assert.equal(refusal.status(), 401, "document API status with untrusted assertion");
    assert.equal((await refusal.json()).error, "not_signed_in", "document API refusal");
    await page.getByText("You are not signed in.", { exact: true }).waitFor();
  } finally {
    await context.close();
  }
}

import assert from "node:assert/strict";

export const options = { identity: "headers", claude: "none" };

async function receiveHello(h, cookie) {
  const url = new URL("/ws", h.url);
  url.protocol = "ws:";
  const socket = new WebSocket(url, { headers: { Cookie: cookie, Origin: h.origin } });
  let timer;
  try {
    return await new Promise((resolve, reject) => {
      timer = setTimeout(
        () => reject(new Error("Timed out waiting for a text hello on /ws")),
        15_000,
      );
      socket.addEventListener("error", ({ message }) => {
        reject(new Error(`WebSocket through the identity proxy failed: ${message}`));
      });
      socket.addEventListener("close", ({ code }) => {
        reject(new Error(`WebSocket closed before hello (code ${code})`));
      });
      socket.addEventListener("message", ({ data }) => {
        if (typeof data !== "string") return;
        try {
          const frame = JSON.parse(data);
          if (frame.type === "hello") resolve(frame);
        } catch (error) {
          reject(error);
        }
      });
    });
  } finally {
    clearTimeout(timer);
    if (socket.readyState < WebSocket.CLOSING) socket.close();
  }
}

export default async function (h) {
  const refused = await h.fetchAs(null, "/api/me");
  assert.equal(refused.status, 401, "anonymous /api/me status");
  assert.equal((await refused.json()).error, "not_signed_in", "anonymous /api/me error");

  const signedIn = await h.fetchAs("ada", "/api/me");
  assert.equal(signedIn.status, 200, "signed-in /api/me status");
  assert.equal((await signedIn.json()).person?.id, "ada", "/api/me person");

  const browserCookie = signedIn.headers
    .getSetCookie()
    .map((value) => value.split(";", 1)[0])
    .find((pair) => pair.startsWith("loom_plan_browser_"));
  assert.ok(browserCookie, "/api/me should issue a planner browser cookie");
  const hello = await receiveHello(h, `${h.cookieFor("ada")}; ${browserCookie}`);
  assert.ok(hello.server?.hosted, "hello should describe a hosted planner");
  assert.equal(hello.you?.person?.id, "ada", "hello person");
}

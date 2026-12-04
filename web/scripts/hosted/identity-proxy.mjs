const PERSON_COOKIE = "harness_person";
const IDENTITY_HEADERS = [
  "x-forwarded-user",
  "x-forwarded-email",
  "x-forwarded-preferred-username",
  "x-forwarded-groups",
  "x-pomerium-jwt-assertion",
];

export function personCookie(
  personId,
  { name = personId, email = `${personId}@example.com`, groups = [] } = {},
) {
  const value = encodeURIComponent(JSON.stringify({ id: personId, name, email, groups }));
  return { name: PERSON_COOKIE, value };
}

function readPerson(headers) {
  const prefix = PERSON_COOKIE + "=";
  const pair = headers
    .get("cookie")
    ?.split(";")
    .map((part) => part.trim())
    .find((part) => part.startsWith(prefix));
  if (!pair) return null;
  try {
    const person = JSON.parse(decodeURIComponent(pair.slice(prefix.length)));
    return typeof person?.id === "string" && person.id ? person : null;
  } catch {
    return null;
  }
}

async function loadSigner(file) {
  const jwk = await Bun.file(new URL(`./fixtures/${file}.jwk.json`, import.meta.url)).json();
  const key = await crypto.subtle.importKey(
    "jwk",
    jwk,
    {
      name: "ECDSA",
      namedCurve: "P-256",
    },
    false,
    ["sign"],
  );
  return { key, kid: jwk.kid };
}

async function assertion(person, hostname, { key, kid }) {
  const encode = (value) => Buffer.from(JSON.stringify(value)).toString("base64url");
  const now = Math.floor(Date.now() / 1000);
  const claims = {
    iss: hostname,
    aud: hostname,
    sub: person.id,
    name: person.name,
    email: person.email,
    groups: person.groups,
    iat: now,
    exp: now + 300,
  };
  const unsigned = `${encode({ alg: "ES256", kid, typ: "JWT" })}.${encode(claims)}`;
  const signature = await crypto.subtle.sign(
    { name: "ECDSA", hash: "SHA-256" },
    key,
    Buffer.from(unsigned),
  );
  return `${unsigned}.${Buffer.from(signature).toString("base64url")}`;
}

async function forwardedHeaders(request, origin, signer) {
  const headers = new Headers(request.headers);
  for (const header of IDENTITY_HEADERS) headers.delete(header);
  headers.delete("connection");
  headers.delete("upgrade");
  headers.delete("transfer-encoding");
  headers.set("host", origin.host);
  headers.set("x-forwarded-proto", "http");
  headers.set("x-forwarded-host", origin.host);

  const person = readPerson(headers);
  if (!person) return headers;
  if (signer) {
    headers.set("x-pomerium-jwt-assertion", await assertion(person, origin.hostname, signer));
  } else {
    headers.set("x-forwarded-user", person.id);
    if (person.name) headers.set("x-forwarded-preferred-username", person.name);
    if (person.email) headers.set("x-forwarded-email", person.email);
    if (person.groups?.length) headers.set("x-forwarded-groups", person.groups.join(","));
  }
  return headers;
}

function closeSocket(socket, code, reason) {
  if (!socket || socket.readyState >= WebSocket.CLOSING) return;
  if (code === 1005 || code === 1006 || code === 1015) socket.close();
  else socket.close(code, reason);
}

function waitForUpgrade(upstream) {
  return new Promise((resolve) => {
    const finish = (ok) => {
      clearTimeout(timer);
      resolve(ok);
    };
    const timer = setTimeout(() => finish(false), 30_000);
    upstream.addEventListener("open", () => finish(true), { once: true });
    upstream.addEventListener("error", () => finish(false), { once: true });
    upstream.addEventListener("close", () => finish(false), { once: true });
  });
}

async function upgrade(request, server, url, headers, sockets) {
  url.protocol = "ws:";
  // Bun generates a fresh handshake for the upstream hop.
  // A copy of the names, since the loop deletes from the headers it walks.
  for (const header of Array.from(headers.keys())) {
    if (header.startsWith("sec-websocket-")) headers.delete(header);
  }
  const upstream = new WebSocket(url, { headers });
  upstream.binaryType = "arraybuffer";
  sockets.add(upstream);

  const relay = { upstream, pending: [], client: null };
  upstream.addEventListener("message", ({ data }) => {
    const frame = typeof data === "string" ? data : new Uint8Array(data);
    if (relay.client) relay.client.send(frame);
    else relay.pending.push(frame);
  });
  upstream.addEventListener("close", ({ code, reason }) => {
    sockets.delete(upstream);
    closeSocket(relay.client, code, reason);
  });

  // Wait for admission upstream before answering the client's handshake.
  if ((await waitForUpgrade(upstream)) && server.upgrade(request, { data: relay })) return;
  closeSocket(upstream, 1001);
  return new Response("Planner WebSocket upgrade failed", { status: 502 });
}

export async function startIdentityProxy(identity) {
  const signers =
    identity === "assertion"
      ? await Promise.all([loadSigner("hosted-journey"), loadSigner("hosted-journey-untrusted")])
      : [];
  let signer = signers[0];
  let upstream;
  const sockets = new Set();
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(request, server) {
      if (!upstream) return new Response("Planner is unavailable", { status: 503 });
      const incoming = new URL(request.url);
      const target = new URL(upstream);
      target.pathname = incoming.pathname;
      target.search = incoming.search;
      try {
        const headers = await forwardedHeaders(request, server.url, signer);
        if (request.headers.get("upgrade")?.toLowerCase() === "websocket") {
          return await upgrade(request, server, target, headers, sockets);
        }
        return await fetch(target, {
          method: request.method,
          headers,
          body: request.body ? await request.arrayBuffer() : undefined,
          redirect: "manual",
          signal: request.signal,
          decompress: false,
        });
      } catch {
        return new Response("Planner is unavailable", { status: 502 });
      }
    },
    websocket: {
      open(client) {
        const { upstream, pending } = client.data;
        client.data.client = client;
        for (const frame of pending) client.send(frame);
        pending.length = 0;
        if (upstream.readyState !== WebSocket.OPEN) client.close();
      },
      message(client, frame) {
        if (client.data.upstream.readyState === WebSocket.OPEN) {
          client.data.upstream.send(frame);
        }
      },
      close(client, code, reason) {
        closeSocket(client.data.upstream, code, reason);
      },
    },
  });
  return {
    origin: server.url.origin,
    setUpstream(url) {
      upstream = url;
    },
    useUntrustedAssertionKey() {
      if (!signers.length) throw new Error("Untrusted assertion key requires assertion mode");
      signer = signers[1];
    },
    async stop() {
      for (const socket of sockets) closeSocket(socket, 1001);
      // Bun leaves this promise pending after the server has closed a WebSocket itself, which
      // happens when the planner dies under an open socket. The listener closes at once, so a
      // bounded wait loses nothing; await it outright once Bun settles it.
      await Promise.race([server.stop(true), Bun.sleep(1000)]);
    },
  };
}

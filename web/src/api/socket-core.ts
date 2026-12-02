export interface TransportDeps {
  WebSocket?: typeof WebSocket;
  location?: { protocol: string; host: string };
  setTimeout?: typeof setTimeout;
  clearTimeout?: typeof clearTimeout;
  setInterval?: typeof setInterval;
  clearInterval?: typeof clearInterval;
  now?: () => number;
}

export interface Transport {
  Socket: typeof WebSocket;
  schedule: typeof setTimeout;
  cancel: typeof clearTimeout;
  every: typeof setInterval;
  stopEvery: typeof clearInterval;
  now: () => number;
  url(path: string): string;
}

export function resolveTransport(deps: TransportDeps): Transport {
  const location = deps.location ?? globalThis.location;
  const scheme = location.protocol === "https:" ? "wss" : "ws";
  const host = location.host;
  return {
    Socket: deps.WebSocket ?? globalThis.WebSocket,
    // Calling native timers as client methods gives them the wrong receiver,
    // which browsers reject with "Illegal invocation".
    schedule: deps.setTimeout ?? globalThis.setTimeout.bind(globalThis),
    cancel: deps.clearTimeout ?? globalThis.clearTimeout.bind(globalThis),
    every: deps.setInterval ?? globalThis.setInterval.bind(globalThis),
    stopEvery: deps.clearInterval ?? globalThis.clearInterval.bind(globalThis),
    now: deps.now ?? Date.now,
    url: (path) => `${scheme}://${host}${path}`,
  };
}

export function backoffDelay(table: readonly number[], attempts: number): number {
  return table[Math.min(attempts, table.length - 1)];
}

export function parseJson(
  data: unknown,
): { ok: true; value: unknown } | { ok: false; error: unknown } {
  try {
    return { ok: true, value: JSON.parse(String(data)) };
  } catch (error) {
    return { ok: false, error };
  }
}

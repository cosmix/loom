const MAX_ACK_AGE_MS = 100;
const ACK_WAIT_MS = 5000;

// Each receipt batch carries one vector per connection, in arbitrary order.
function freshAckAges(typists, earliest, now) {
  const ages = {};
  for (const { id, ackAt } of typists) {
    if (ackAt === undefined || ackAt < earliest || now - ackAt > MAX_ACK_AGE_MS) return;
    ages[id] = now - ackAt;
  }
  return ages;
}

export async function typeUntilKill({ typists, typingMs, intervalMs, type, kill, signal }) {
  signal.throwIfAborted();
  const earliest = performance.now() + typingMs;
  const stopped = Promise.withResolvers();
  function onAck() {
    const ages = freshAckAges(typists, earliest, performance.now());
    if (!ages) return;
    for (const typist of typists) typist.tracking = false;
    // Send synchronously. Socket closures are expected while waiting for exit.
    stopped.resolve({ exited: kill(), ack_age_ms: ages });
  }
  const abort = () => stopped.reject(signal.reason);
  const tick = () => {
    try {
      for (const typist of typists) type(typist);
    } catch (error) {
      stopped.reject(error);
    }
  };
  const timeout = setTimeout(() => {
    stopped.reject(
      new Error(`Timed out waiting for all typists' acks within ${MAX_ACK_AGE_MS} ms`),
    );
  }, typingMs + ACK_WAIT_MS);
  for (const typist of typists) typist.onAck = onAck;
  signal.addEventListener("abort", abort);
  const interval = setInterval(tick, intervalMs);
  try {
    tick();
    return await stopped.promise;
  } finally {
    clearInterval(interval);
    clearTimeout(timeout);
    signal.removeEventListener("abort", abort);
    for (const typist of typists) delete typist.onAck;
  }
}

export function recordRecovery(typistResult, measurement, elapsed) {
  typistResult.recovery_ms = elapsed;
  measurement.samples[0] = Math.max(measurement.samples[0] ?? 0, elapsed);
}

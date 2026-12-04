import { afterEach, expect, it, vi } from "vitest";
import { recordRecovery, typeUntilKill } from "./restart-timing.mjs";

afterEach(() => vi.useRealTimers());

function restart() {
  vi.useFakeTimers({
    toFake: ["performance", "setTimeout", "clearTimeout", "setInterval", "clearInterval"],
  });
  const typists = ["alice", "bob"].map((id) => ({ id, tracking: true }));
  const type = vi.fn();
  const kill = vi.fn(() => Promise.resolve(137));
  const stopped = typeUntilKill({
    typists,
    typingMs: 1000,
    intervalMs: 100,
    type,
    kill,
    signal: new AbortController().signal,
  });
  function ack(index, elapsed) {
    vi.advanceTimersByTime(elapsed);
    typists[index].ackAt = performance.now();
    typists[index].onAck();
  }
  return { typists, type, kill, stopped, ack };
}

it("test_kill_on_second_fresh_receipt_while_typing_continues", async () => {
  const { typists, type, kill, stopped, ack } = restart();
  ack(0, 980);
  ack(1, 25); // Alice's receipt predates the typing deadline.
  expect(kill).not.toHaveBeenCalled();
  const strokes = type.mock.calls.length;
  ack(0, 101); // Bob's receipt is now too old.
  expect(kill).not.toHaveBeenCalled();
  expect(type.mock.calls.length).toBeGreaterThan(strokes);
  ack(1, 65);
  expect(kill).toHaveBeenCalledTimes(1);
  expect(typists.map((t) => t.tracking)).toEqual([false, false]);
  const { ack_age_ms, exited } = await stopped;
  expect(ack_age_ms).toEqual({ alice: 65, bob: 0 });
  expect(await exited).toBe(137);
  const atKill = type.mock.calls.length;
  vi.advanceTimersByTime(200);
  expect(type).toHaveBeenCalledTimes(atKill);
});

it("test_ack_wait_times_out_when_one_typist_has_no_receipt", async () => {
  const { ack, stopped, kill } = restart();
  ack(0, 1100);
  vi.advanceTimersByTime(5000);
  await expect(stopped).rejects.toThrow(/Timed out waiting for all typists' acks/);
  expect(kill).not.toHaveBeenCalled();
});

it("test_recovery_sample_keeps_slowest_ack_in_either_order", () => {
  for (const timings of [
    [70, 190],
    [190, 70],
  ]) {
    const measurement = { samples: [] };
    const results = [{}, {}];
    timings.forEach((time, index) => recordRecovery(results[index], measurement, time));
    expect(results.map((typist) => typist.recovery_ms)).toEqual(timings);
    expect(measurement.samples).toEqual([190]);
  }
});

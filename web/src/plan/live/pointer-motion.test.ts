import { afterEach, expect, it, vi } from "vitest";

import { SAMPLE_INTERVAL_MS } from "./pointer-frames";
import { createGlide, PLAYBACK_DELAY_MS, positionAt, type Timed } from "./pointer-motion";

afterEach(() => vi.useRealTimers());

const stream = (xs: number[]): Timed[] =>
  xs.map((x, index) => ({ x, y: 0, at: index * SAMPLE_INTERVAL_MS }));

it("test_position_follows_evenly_spaced_samples_at_constant_speed", () => {
  const samples = stream([0, 25, 50, 75, 100]);
  // From rest the first segment eases in; every later one is straight and steady.
  for (let time = SAMPLE_INTERVAL_MS; time <= 4 * SAMPLE_INTERVAL_MS; time += 5) {
    expect(positionAt(samples, time).x).toBeCloseTo((time / SAMPLE_INTERVAL_MS) * 25, 6);
  }
});

it("test_position_passes_through_every_sample_and_rests_on_the_last", () => {
  const samples = stream([0, 40, 10, 70]);
  samples.forEach(({ x, at }) => expect(positionAt(samples, at).x).toBeCloseTo(x, 6));
  expect(positionAt(samples, -50).x).toBe(0);
  expect(positionAt(samples, 10_000).x).toBe(70);
});

it("test_a_new_sample_never_moves_the_path_already_queued", () => {
  const samples = stream([0, 30, 20]);
  const later = [...samples, { x: 90, y: 0, at: 3 * SAMPLE_INTERVAL_MS }];
  for (let time = 0; time <= 2 * SAMPLE_INTERVAL_MS; time += 5) {
    expect(positionAt(later, time)).toEqual(positionAt(samples, time));
  }
});

it("test_position_is_continuous_through_a_sample", () => {
  const samples = stream([0, 30, 20, 60, 10]);
  const knot = 2 * SAMPLE_INTERVAL_MS;
  const before = positionAt(samples, knot - 0.01).x;
  const after = positionAt(samples, knot + 0.01).x;
  expect(Math.abs(after - before)).toBeLessThan(0.05);
  // The direction carries through as well: the slopes on either side agree.
  const slope = (time: number) => positionAt(samples, time + 0.5).x - positionAt(samples, time).x;
  expect(slope(knot - 0.5)).toBeCloseTo(slope(knot), 1);
});

it("test_samples_stamped_in_the_same_instant_leave_the_path_finite", () => {
  const samples: Timed[] = [
    { x: 0, y: 0, at: 0 },
    { x: 10, y: 4, at: 100 },
    { x: 30, y: 8, at: 100 },
    { x: 50, y: 12, at: 200 },
  ];
  for (let time = 0; time <= 200; time += 10) {
    const { x, y } = positionAt(samples, time);
    expect(Number.isFinite(x) && Number.isFinite(y)).toBe(true);
  }
  expect(positionAt(samples, 150).x).toBeGreaterThan(30);
  expect(positionAt(samples, 150).x).toBeLessThan(50);
});

function glideFixture() {
  vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame", "performance"] });
  const placed: number[] = [];
  const glide = createGlide((x) => placed.push(x));
  return { glide, placed, last: () => placed.at(-1)! };
}

it("test_glide_sets_off_from_where_it_shows_after_a_rest", () => {
  const { glide, placed, last } = glideFixture();
  glide.aim(10, 0);
  expect(last()).toBe(10);
  vi.advanceTimersByTime(1000);
  glide.aim(60, 0);
  vi.advanceTimersByTime(16);
  expect(last()).toBeGreaterThan(10);
  expect(last()).toBeLessThan(20);
  vi.advanceTimersByTime(PLAYBACK_DELAY_MS);
  expect(last()).toBe(60);
  const count = placed.length;
  vi.advanceTimersByTime(1000);
  // At rest the animation loop stops drawing.
  expect(placed.length).toBe(count);
});

it("test_glide_shift_carries_the_marker_with_the_document", () => {
  const { glide, last } = glideFixture();
  glide.aim(10, 0);
  glide.aim(60, 0);
  vi.advanceTimersByTime(48);
  const shown = last();
  glide.shift(100, 0);
  expect(last()).toBe(shown + 100);
  vi.advanceTimersByTime(1000);
  expect(last()).toBe(160);
});

it("test_glide_jump_cancels_the_queued_path", () => {
  const { glide, last } = glideFixture();
  glide.aim(10, 0);
  glide.aim(60, 0);
  glide.jump(300, 0);
  vi.advanceTimersByTime(1000);
  expect(last()).toBe(300);
});

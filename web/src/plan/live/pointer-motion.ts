import { SAMPLE_INTERVAL_MS } from "./pointer-frames";

type Point = { x: number; y: number };
/** A received position and the time it is due on screen, in `performance.now()` milliseconds. */
export type Timed = Point & { at: number };

/**
 * How far behind the samples the marker plays: one sample interval plus room for network
 * jitter, so the next sample has normally arrived before the marker reaches the last one.
 */
export const PLAYBACK_DELAY_MS = Math.round(SAMPLE_INTERVAL_MS * 1.25);

/** Cubic Hermite between `p1` and `p2` with end tangents `m1`, `m2`, at `t` in 0..1. */
function hermite(p1: number, m1: number, p2: number, m2: number, t: number): number {
  const t2 = t * t;
  const t3 = t2 * t;
  return (
    (2 * t3 - 3 * t2 + 1) * p1 + (t3 - 2 * t2 + t) * m1 + (-2 * t3 + 3 * t2) * p2 + (t3 - t2) * m2
  );
}

/**
 * Where the marker shows at `time`, on a smooth path through the samples. Each sample's tangent
 * is the step that reached it, so a segment needs no sample after its end: the path never
 * changes under the marker when a new sample arrives. It is continuous in position and
 * velocity, straight for a straight stream, sets off from rest at the first sample, and rests
 * on the last.
 */
export function positionAt(samples: readonly Timed[], time: number): Point {
  const last = samples.length - 1;
  if (time >= samples[last].at) return { x: samples[last].x, y: samples[last].y };
  if (time <= samples[0].at) return { x: samples[0].x, y: samples[0].y };
  let index = 0;
  while (samples[index + 1].at <= time) index++;
  const [p0, p1, p2] = [samples[index - 1], samples[index], samples[index + 1]];
  const span = p2.at - p1.at;
  // The incoming step, rescaled to this segment's duration so the speed carries across. Two
  // samples stamped in the same millisecond have no speed to carry: the tangent is zero.
  const gap = p0 ? p1.at - p0.at : 0;
  const scale = gap > 0 ? span / gap : 0;
  const t = (time - p1.at) / span;
  return {
    x: hermite(p1.x, p0 ? (p1.x - p0.x) * scale : 0, p2.x, p2.x - p1.x, t),
    y: hermite(p1.y, p0 ? (p1.y - p0.y) * scale : 0, p2.y, p2.y - p1.y, t),
  };
}

/**
 * Plays received positions back `PLAYBACK_DELAY_MS` late, drawing `place` once per animation
 * frame while there is a path left to play.
 */
export function createGlide(place: (x: number, y: number) => void) {
  let samples: Timed[] = [];
  let shown: Point | null = null;
  let frame: number | undefined;
  const draw = (point: Point) => {
    shown = point;
    place(point.x, point.y);
  };
  const tick = (now: number) => {
    const time = Math.min(now, performance.now()) - PLAYBACK_DELAY_MS;
    draw(positionAt(samples, time));
    // Keep one sample before the playing segment: its tangent needs it.
    while (samples.length > 2 && samples[2].at <= time) samples.shift();
    frame = time >= samples.at(-1)!.at ? undefined : requestAnimationFrame(tick);
  };
  const stop = () => {
    if (frame !== undefined) cancelAnimationFrame(frame);
    frame = undefined;
  };
  /** Show the marker at `x`, `y` at once, as on its first sample or at a screen edge. */
  const jump = (x: number, y: number) => {
    stop();
    samples = [{ x, y, at: -Infinity }];
    draw({ x, y });
  };
  return {
    jump,
    /** Queue a new sample's position; the marker reaches it one playback delay from now. */
    aim(x: number, y: number) {
      if (!shown) return jump(x, y);
      const now = performance.now();
      const playing = now - PLAYBACK_DELAY_MS;
      // Played out (the sharer had stopped): set off from where the marker shows, not from a
      // stale sample, so the first move after a rest never jumps.
      if (playing >= samples.at(-1)!.at) samples = [{ ...shown, at: playing }];
      samples.push({ x, y, at: now });
      frame ??= requestAnimationFrame(tick);
    },
    /** The document moved under the marker (scroll, resize): carry the marker and its path. */
    shift(dx: number, dy: number) {
      if (!shown) return;
      samples = samples.map((sample) => ({ ...sample, x: sample.x + dx, y: sample.y + dy }));
      draw({ x: shown.x + dx, y: shown.y + dy });
    },
    stop,
  };
}

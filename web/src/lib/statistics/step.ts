/// Chart step lengths in seconds, shortest first: 5 minutes, 15 minutes, 1 hour, 3 hours,
/// 6 hours, 1 day.
const STEP_CHOICES = [300, 900, 3600, 10800, 21600, 86400];

/// Steps a chart should show at most, give or take a step; a longer window takes a longer step.
const WANTED_STEPS = 180;

/// The shortest round step that keeps a window of `days` days within about 180 steps, a day
/// for any window longer than 180 days (the concurrency chart widens it again past its own cap).
export function stepSecsFor(days: number): number {
  const secs = Math.max(0, days) * 86400;
  return STEP_CHOICES.find((step) => secs / step <= WANTED_STEPS) ?? STEP_CHOICES.at(-1)!;
}

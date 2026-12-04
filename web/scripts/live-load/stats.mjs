export function percentile(samples, p) {
  if (samples.length === 0) return Number.NaN;
  if (!Number.isFinite(p) || p < 0 || p > 100) {
    throw new RangeError("Percentile must be between 0 and 100");
  }
  const sorted = [...samples].sort((a, b) => a - b);
  return sorted[Math.max(0, Math.ceil((p / 100) * sorted.length) - 1)];
}

export function verdict({ samples, threshold_ms }) {
  const p95 = percentile(samples, 95);
  return { p95, pass: Number.isFinite(p95) && p95 <= threshold_ms };
}

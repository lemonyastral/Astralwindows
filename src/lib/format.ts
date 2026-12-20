export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v >= 100 ? v.toFixed(0) : v.toFixed(1)} ${units[i]}`;
}

export function formatMhz(mhz: number | null): string {
  if (mhz == null) return "Not available";
  return mhz >= 1000 ? `${(mhz / 1000).toFixed(2)} GHz` : `${mhz} MHz`;
}

/** Temperature colour: calm below 70, warm to 85, hot above. */
export function tempColor(c: number): string {
  if (c < 70) return "var(--color-accent-soft)";
  if (c < 85) return "var(--color-amber)";
  return "#ff8a7a";
}

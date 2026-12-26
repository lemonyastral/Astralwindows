import type { Change, TweakInfo } from "./types";

/** What is on now, as a small file that another PC can read. */
export function toFile(tweaks: TweakInfo[], version: string): string {
  const on: Record<string, string | true> = {};
  for (const t of tweaks) if (t.implemented && t.applied) on[t.id] = t.kind === "choice" && t.selected ? t.selected : true;
  return JSON.stringify({ astral: 1, version, tweaks: on }, null, 2);
}

/** The changes a file asks for on this PC. Names it does not know are counted, never used. */
export function fromFile(text: string, tweaks: TweakInfo[]): { changes: Change[]; same: number; unknown: number } {
  let data: unknown;
  try {
    data = JSON.parse(text.replace(/^\ufeff/, ""));
  } catch {
    data = null;
  }
  const on = (data as { astral?: number; tweaks?: unknown } | null)?.tweaks;
  if ((data as { astral?: number } | null)?.astral !== 1 || typeof on !== "object" || on === null || Array.isArray(on)) throw new Error("This is not a file with choices from Astral.");
  const changes: Change[] = [];
  let same = 0;
  let unknown = 0;
  for (const [id, v] of Object.entries(on)) {
    const t = tweaks.find((x) => x.id === id);
    if (!t || !t.implemented) unknown++;
    else if (t.kind === "choice") {
      if (typeof v !== "string" || !t.options.some((o) => o.id === v)) unknown++;
      else if (t.selected === v) same++;
      else changes.push({ id, option: v });
    } else if (v !== true) unknown++;
    else if (t.applied) same++;
    else changes.push({ id, enabled: true });
  }
  return { changes, same, unknown };
}

import type { CorePart, LiveHardware, Stats } from "./types";

/** One moment of the PC. `null` is a reading that this PC does not give. */
export interface Sample {
  t: number;
  cpu: number | null;
  cpuTemp: number | null;
  /** The hottest core. */
  cpuCore: number | null;
  cpuGhz: number | null;
  cpuWatts: number | null;
  mem: number | null;
  memTemp: number | null;
  gpu: number | null;
  gpuTemp: number | null;
  gpuHot: number | null;
  vramTemp: number | null;
  gpuMhz: number | null;
  gpuMemMhz: number | null;
  vram: number | null;
  gpuWatts: number | null;
  fan: number | null;
}
export type Series = Exclude<keyof Sample, "t">;

/** The longest time the graphs can show. */
export const KEEP_MS = 15 * 60_000;

/** The warmest part of the processor right now. */
export function hottest(l: LiveHardware | null): CorePart | null {
  return l?.cpu_parts.reduce<CorePart | null>((b, p) => (!b || p.temp_c > b.temp_c ? p : b), null) ?? null;
}

/** A Ryzen tells its chips and not its cores. */
export const isChip = (p: CorePart) => p.name.startsWith("Core chip");

export function sample(t: number, s: Stats | null, l: LiveHardware | null): Sample {
  const g = l?.gpus[0];
  return {
    t,
    cpu: s?.cpu ?? null,
    cpuTemp: l?.cpu_temp_c ?? null,
    cpuCore: hottest(l)?.temp_c ?? null,
    cpuGhz: l?.cpu_mhz != null ? l.cpu_mhz / 1000 : null,
    cpuWatts: l?.cpu_watts ?? null,
    mem: s?.mem_used_gb ?? null,
    memTemp: l?.ram_temp_c ?? null,
    gpu: g?.usage_pct ?? null,
    gpuTemp: g?.temp_c ?? null,
    gpuHot: g?.hot_c ?? null,
    vramTemp: g?.vram_temp_c ?? null,
    gpuMhz: g?.core_mhz ?? null,
    gpuMemMhz: g?.mem_mhz ?? null,
    vram: g?.vram_used_mb != null ? g.vram_used_mb / 1024 : null,
    gpuWatts: g?.power_w ?? null,
    fan: g?.fan_pct ?? g?.fan_rpm ?? null,
  };
}

export function add(list: Sample[], s: Sample): Sample[] {
  const from = list.findIndex((x) => x.t > s.t - KEEP_MS);
  return [...(from > 0 ? list.slice(from) : from < 0 ? [] : list), s];
}

/** Lowest, average and highest. */
export function range(list: Sample[], key: Series): { min: number; avg: number; max: number } | null {
  let min = Infinity, max = -Infinity, sum = 0, n = 0;
  for (const s of list) {
    const v = s[key];
    if (v == null) continue;
    min = Math.min(min, v);
    max = Math.max(max, v);
    sum += v;
    n++;
  }
  return n ? { min, avg: sum / n, max } : null;
}

/** A scale with round numbers. `span` is the least it covers, so that small wobbles do not look like jumps. */
export function scale(min: number, max: number, span: number): [number, number] {
  const mid = (min + max) / 2, wide = Math.max(span, (max - min) * 1.2);
  const step = [1, 2, 5, 10].map((k) => k * 10 ** Math.floor(Math.log10(wide / 2))).find((k) => wide / k <= 4) ?? wide;
  const low = Math.max(0, Math.floor((mid - wide / 2) / step) * step);
  return [low, Math.max(low + step, Math.ceil((mid + wide / 2) / step) * step)];
}

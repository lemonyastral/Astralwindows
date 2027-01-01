import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useMemo, useRef, useState, type PointerEvent } from "react";
import { tempColor } from "../lib/format";
import { isChip, range, scale, type Sample, type Series } from "../lib/samples";
import type { CorePart } from "../lib/types";

export type Part = "Processor" | "Memory" | "Graphics";
export interface Fact { label: string; value: string | null }
interface Graph { key: Series; title: string; unit: string; decimals: number; fixed?: [number, number]; span: number }

const W = 560, H = 118;

function graphs(part: Part, memTotal: number, fanIsRpm: boolean, vramTotal: number | null, cores: CorePart[]): Graph[] {
  const chip = cores.length > 0 && isChip(cores[0]);
  if (part === "Processor") return [
    { key: "cpuTemp", title: cores.length > 0 && !chip ? "Package temperature" : "Temperature", unit: "°C", decimals: 0, span: 20 },
    { key: "cpuCore", title: chip ? "Core chip temperature" : "Hottest core", unit: "°C", decimals: 0, span: 20 },
    { key: "cpuGhz", title: "Speed", unit: "GHz", decimals: 2, span: 1 },
    { key: "cpu", title: "Usage", unit: "%", decimals: 0, fixed: [0, 100], span: 100 },
    { key: "cpuWatts", title: "Power", unit: "W", decimals: 0, span: 20 },
  ];
  if (part === "Memory") return [
    { key: "mem", title: "Usage", unit: "GB", decimals: 1, fixed: [0, Math.max(1, Math.round(memTotal))], span: 4 },
    { key: "memTemp", title: "Temperature", unit: "°C", decimals: 0, span: 20 },
  ];
  return [
    { key: "gpuTemp", title: "Temperature", unit: "°C", decimals: 0, span: 20 },
    { key: "gpuHot", title: "Hot spot", unit: "°C", decimals: 0, span: 20 },
    { key: "vramTemp", title: "Video memory temperature", unit: "°C", decimals: 0, span: 20 },
    { key: "gpuMhz", title: "Speed", unit: "MHz", decimals: 0, span: 400 },
    { key: "gpu", title: "Usage", unit: "%", decimals: 0, fixed: [0, 100], span: 100 },
    { key: "gpuMemMhz", title: "Video memory speed", unit: "MHz", decimals: 0, span: 400 },
    { key: "vram", title: "Video memory in use", unit: "GB", decimals: 1, fixed: vramTotal ? [0, Math.ceil(vramTotal)] : undefined, span: 2 },
    { key: "gpuWatts", title: "Power", unit: "W", decimals: 0, span: 40 },
    { key: "fan", title: "Fan", unit: fanIsRpm ? "rpm" : "%", decimals: 0, fixed: fanIsRpm ? undefined : [0, 100], span: 400 },
  ];
}

/** One reading over time. The line under the pointer is shared by all graphs, so a moment can be compared across them. */
function Chart({ g, list, from, to, at, onAt }: { g: Graph; list: Sample[]; from: number; to: number; at: number | null; onAt: (t: number | null) => void }) {
  const r = range(list, g.key);
  if (!r) return null;
  const [low, high] = g.fixed ?? scale(r.min, r.max, g.span);
  const x = (t: number) => ((t - from) / (to - from)) * W, y = (v: number) => H - 4 - ((Math.min(high, Math.max(low, v)) - low) / (high - low)) * (H - 8);
  let d = "", last = 0;
  for (const s of list) {
    const v = s[g.key];
    if (v == null) { last = 0; continue; }
    // A pause, such as a hidden window, is a gap and not a straight line.
    d += `${last && s.t - last < 12_000 ? "L" : "M"}${x(s.t).toFixed(1)} ${y(v).toFixed(1)}`;
    last = s.t;
  }
  const near = at == null ? null : list.reduce<Sample | null>((b, s) => (s[g.key] != null && (!b || Math.abs(s.t - at) < Math.abs(b.t - at)) ? s : b), null);
  const now = near ?? [...list].reverse().find((s) => s[g.key] != null)!;
  const n = (v: number) => v.toFixed(g.decimals);
  const move = (e: PointerEvent<SVGSVGElement>) => { const q = e.currentTarget.getBoundingClientRect(); onAt(from + ((e.clientX - q.left) / q.width) * (to - from)); };
  return (
    <figure className="min-w-0 rounded-xl border border-white/[.07] bg-black/20 px-4 pt-3 pb-3">
      <figcaption className="flex items-baseline justify-between gap-3">
        <span className="text-[.8125rem] text-mute">{g.title}</span>
        <span className="text-[1.25rem] font-semibold tabular-nums">{n(now[g.key]!)}<span className="ml-1 text-[.8125rem] font-normal text-mute">{g.unit}</span></span>
      </figcaption>
      <div className="relative mt-2">
        <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" className="block h-[7.375rem] w-full touch-none" role="img" aria-label={`${g.title}: lowest ${n(r.min)}, average ${n(r.avg)}, highest ${n(r.max)} ${g.unit}`} onPointerMove={move} onPointerLeave={() => onAt(null)}>
          {[low, (low + high) / 2, high].map((v) => <line key={v} x1="0" x2={W} y1={y(v)} y2={y(v)} stroke="rgba(255,255,255,.08)" vectorEffect="non-scaling-stroke" />)}
          <path d={d} fill="none" stroke="#b99cf8" strokeWidth="2" strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
          {near && <line x1={x(near.t)} x2={x(near.t)} y1="0" y2={H} stroke="rgba(255,255,255,.45)" vectorEffect="non-scaling-stroke" />}
        </svg>
        {near && <span className="pointer-events-none absolute h-2.5 w-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-[#120c1e] bg-[#dccbff]" style={{ left: `${(x(near.t) / W) * 100}%`, top: `${(y(near[g.key]!) / H) * 100}%` }} />}
        <span className="pointer-events-none absolute top-0.5 left-0 rounded bg-[#120c1e]/80 px-1 text-[.6875rem] text-dim tabular-nums">{Number(high.toFixed(2))}</span>
        <span className="pointer-events-none absolute bottom-0.5 left-0 rounded bg-[#120c1e]/80 px-1 text-[.6875rem] text-dim tabular-nums">{Number(low.toFixed(2))}</span>
      </div>
      <dl className="mt-2 flex justify-between text-[.75rem] tabular-nums">
        {([["Lowest", r.min], ["Average", r.avg], ["Highest", r.max]] as const).map(([k, v]) => <div key={k} className="flex gap-1.5"><dt className="text-dim">{k}</dt><dd>{n(v)}</dd></div>)}
      </dl>
    </figure>
  );
}

interface Props {
  part: Part | null;
  onPart: (p: Part | null) => void;
  samples: Sample[];
  names: Record<Part, string>;
  facts: Record<Part, Fact[]>;
  memTotal: number;
  vramTotal: number | null;
  fanIsRpm: boolean;
  cores: CorePart[];
}

/** Everything about one part of the PC, live. */
export default function HardwareDetail({ part, onPart, samples, names, facts, memTotal, vramTotal, fanIsRpm, cores }: Props) {
  const [minutes, setMinutes] = useState(1);
  const [at, setAt] = useState<number | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const open = part !== null;
  useEffect(() => {
    if (!open) return;
    const back = document.activeElement as HTMLElement | null;
    box.current?.focus();
    const key = (e: KeyboardEvent) => e.key === "Escape" && onPart(null);
    window.addEventListener("keydown", key);
    return () => { window.removeEventListener("keydown", key); back?.focus?.(); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);
  const to = samples.length ? samples[samples.length - 1].t : 0, from = to - minutes * 60_000;
  const list = useMemo(() => samples.filter((s) => s.t >= from), [samples, from]);
  const all = part ? graphs(part, memTotal, fanIsRpm, vramTotal, cores) : [];
  const shown = all.filter((g) => list.some((s) => s[g.key] != null));
  const without = all.filter((g) => !shown.includes(g)).map((g) => g.title.toLowerCase());
  const tab = "rounded-lg px-3 py-1.5 text-[.8125rem] transition-colors";
  return (
    <AnimatePresence>
      {part && (
        <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-5 pt-[calc(var(--bar)+.75rem)] backdrop-blur-sm" onClick={(e) => e.target === e.currentTarget && onPart(null)}>
          <motion.div ref={box} tabIndex={-1} role="dialog" aria-modal="true" aria-label={`${part}, live`} initial={{ y: 18, scale: 0.98 }} animate={{ y: 0, scale: 1 }} exit={{ y: 10, opacity: 0 }} className="flex max-h-full w-[min(68rem,96vw)] flex-col overflow-hidden rounded-2xl border border-white/10 bg-[#120c1e] shadow-[0_1.875rem_5.625rem_rgba(0,0,0,.7)] outline-none">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/[.07] px-6 py-4">
              <div className="flex gap-1" role="tablist" aria-label="Part">
                {(["Processor", "Memory", "Graphics"] as Part[]).map((p) => <button key={p} role="tab" aria-selected={p === part} className={`${tab} ${p === part ? "bg-white/[.1] font-semibold" : "text-mute hover:text-white"}`} onClick={() => onPart(p)}>{p}</button>)}
              </div>
              <div className="flex items-center gap-1" role="group" aria-label="Time">
                {[1, 5, 15].map((m) => <button key={m} aria-pressed={m === minutes} className={`${tab} ${m === minutes ? "bg-white/[.1] font-semibold" : "text-mute hover:text-white"}`} onClick={() => setMinutes(m)}>{m} min</button>)}
                <button className="btn ml-3 px-4 py-1.5 text-[.8125rem]" onClick={() => onPart(null)}>Close</button>
              </div>
            </div>
            <div className="min-h-0 overflow-y-auto px-6 py-5">
              <h2 className="font-display text-[1.25rem] font-bold">{names[part] || part}</h2>
              <dl className="mt-2 flex flex-wrap gap-x-7 gap-y-1.5 text-[.8125rem]">
                {facts[part].filter((f) => f.value).map((f) => <div key={f.label} className="flex gap-2"><dt className="text-mute">{f.label}</dt><dd className="font-medium">{f.value}</dd></div>)}
              </dl>
              {part === "Processor" && cores.length > 1 && (
                <section aria-label={isChip(cores[0]) ? "Every core chip" : "Every core"} className="mt-4 grid gap-1.5" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(8.5rem, 1fr))" }}>
                  {cores.map((c) => (
                    <div key={c.name} className="rounded-lg border border-white/[.07] bg-black/20 px-3 py-2">
                      <div className="flex items-baseline justify-between gap-2 text-[.8125rem]">
                        <span className="truncate text-mute">{c.name}</span>
                        <span className="font-semibold tabular-nums" style={{ color: tempColor(c.temp_c) }}>{c.temp_c.toFixed(0)} °C</span>
                      </div>
                      <div className="mt-1.5 h-1 overflow-hidden rounded-full bg-white/[.08]"><div className="h-full rounded-full transition-[width] duration-500" style={{ width: `${Math.min(100, c.temp_c)}%`, background: tempColor(c.temp_c) }} /></div>
                    </div>
                  ))}
                </section>
              )}
              <div className="mt-4 grid gap-3" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(min(100%, 24rem), 1fr))" }}>
                {shown.map((g) => <Chart key={g.key} g={g} list={list} from={from} to={to} at={at} onAt={setAt} />)}
              </div>
              {shown.length === 0 && <p className="mt-4 text-[.8438rem] text-mute">Waiting for the first readings.</p>}
              {shown.length > 0 && without.length > 0 && <p className="mt-3 text-[.75rem] text-dim">Not available on this PC: {without.join(", ")}.</p>}
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

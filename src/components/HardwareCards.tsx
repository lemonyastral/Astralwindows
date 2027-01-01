import { useState } from "react";
import { api } from "../lib/api";
import { tempColor } from "../lib/format";
import { hottest, isChip, type Sample } from "../lib/samples";
import type { HardwareInfo, LiveHardware, Stats } from "../lib/types";
import AnimatedNumber from "./AnimatedNumber";
import HardwareDetail, { type Fact, type Part } from "./HardwareDetail";
import Sparkline from "./Sparkline";

interface Props {
  stats: Stats | null;
  live: LiveHardware | null;
  hw: HardwareInfo | null;
  samples: Sample[];
  part: Part | null;
  onPart: (p: Part | null) => void;
  onError: (text: string) => void;
}

interface Metric extends Fact {
  color?: string;
}

const NONE = <span className="text-dim" aria-label="Not available">–</span>;
/** `more` is how much hotter than the rest this spot always is, so that normal does not look like a warning. */
const degrees = (c: number | null | undefined, label = "Temp", more = 0): Metric => ({ label, value: c != null ? `${c.toFixed(0)} °C` : null, color: c != null ? tempColor(c - more) : undefined });

function Card({ label, side, model, usage, usageNote, data, max, facts, onOpen }: { label: Part; side?: string; model: string; usage: number | null; usageNote: string; data: number[]; max?: number; facts: Metric[]; onOpen: () => void }) {
  return (
    <div className="group relative flex min-w-0 flex-col px-5 pt-4 transition-colors not-first:border-l not-first:border-white/[.07] hover:bg-white/[.03]">
      <button className="absolute inset-0 z-10 cursor-pointer" aria-label={`Show graphs for ${label.toLowerCase()}`} onClick={onOpen} />
      <div className="flex items-baseline justify-between gap-2 text-[.8125rem]">
        <span className="font-semibold">{label}</span>
        <span className="truncate text-mute">{side}</span>
      </div>
      <div className="mt-1 text-[2.375rem] leading-tight font-semibold tracking-tight tabular-nums">
        {usage == null ? <span className="text-dim">...</span> : <AnimatedNumber value={usage} decimals={label === "Memory" ? 1 : 0} />}
        <span className="ml-1 text-base text-mute">{label === "Memory" ? "GB" : "%"}</span>
      </div>
      <div className="truncate text-[.8125rem] text-dim" title={model}>{model || usageNote}</div>
      <dl className="mt-3 flex flex-wrap gap-x-4 gap-y-2">
        {facts.map((m) => (
          <div key={m.label} className="min-w-0">
            <dt className="text-[.75rem] text-mute">{m.label}</dt>
            <dd className="text-[.9375rem] font-semibold whitespace-nowrap tabular-nums" style={{ color: m.color }}>{m.value ?? NONE}</dd>
          </div>
        ))}
      </dl>
      <div className="-mx-5 mt-auto pt-2"><Sparkline values={data} max={max} /></div>
    </div>
  );
}

export default function HardwareCards({ stats, live, hw, samples, part, onPart, onError }: Props) {
  const gpu = live?.gpus[0] ?? null;
  const others = live?.gpus.slice(1) ?? [];
  const memPct = stats ? (stats.mem_used_gb / Math.max(0.1, stats.mem_total_gb)) * 100 : 0;
  const mhz = (v: number | null | undefined) => (v != null ? `${v} MHz` : null);
  const last = samples.slice(-60);
  const line = (k: "cpu" | "mem" | "gpu") => last.map((s) => s[k] ?? 0);

  const hot = hottest(live);
  const cpuFacts: Metric[] = [{ label: "Speed", value: live?.cpu_mhz != null ? `${(live.cpu_mhz / 1000).toFixed(2)} GHz` : null }, degrees(live?.cpu_temp_c, hot && !isChip(hot) ? "Package" : "Temp")];
  if (hot) cpuFacts.push(degrees(hot.temp_c, isChip(hot) ? "Core chip" : "Hottest core"));
  const ramFacts: Metric[] = [
    { label: "Speed", value: mhz(hw?.ram.speed_mts) },
    // Where the memory controller cannot be read, the first timing the sticks are sold with is all that is known.
    live?.ram_timings || !hw?.ram.rated_cl ? { label: "Timings", value: live?.ram_timings ?? null } : { label: "Sold as", value: `CL${hw.ram.rated_cl}` },
    degrees(live?.ram_temp_c),
  ];
  const gpuFacts: Metric[] = [{ label: "Speed", value: mhz(gpu?.core_mhz) }, degrees(gpu?.temp_c)];
  if (gpu?.hot_c != null) gpuFacts.push(degrees(gpu.hot_c, "Hot spot", 15));
  const names: Record<Part, string> = { Processor: hw?.cpu.name ?? "", Memory: hw ? `${hw.ram.kind || "RAM"}${hw.ram.modules ? `, ${hw.ram.modules} ${hw.ram.modules === 1 ? "module" : "modules"}` : ""}` : "", Graphics: gpu?.name ?? hw?.gpus[0] ?? "" };
  const facts: Record<Part, Fact[]> = {
    Processor: [
      { label: "Cores", value: hw?.cpu.threads ? `${hw.cpu.cores} cores, ${hw.cpu.threads} threads` : null },
      { label: "Base speed", value: hw?.cpu.max_mhz ? `${(hw.cpu.max_mhz / 1000).toFixed(2)} GHz` : null },
    ],
    Memory: [
      ramFacts[0],
      { label: "Timings", value: live?.ram_timings ?? null },
      { label: "Sold as", value: hw?.ram.rated_mts ? `${hw.ram.rated_mts} MHz${hw.ram.rated_cl ? ` CL${hw.ram.rated_cl}` : ""}` : null },
    ],
    Graphics: [
      { label: "Video memory", value: gpu?.vram_total_mb != null ? `${(gpu.vram_total_mb / 1024).toFixed(gpu.vram_total_mb < 1024 ? 1 : 0)} GB` : null },
      ...others.map((g) => ({ label: g.name, value: [g.usage_pct != null ? `${g.usage_pct.toFixed(0)}%` : "", g.temp_c != null ? `${g.temp_c.toFixed(0)} °C` : ""].filter(Boolean).join(", ") || null })),
    ],
  };

  const need = live && live.driver !== "ready" && (live.cpu_temp_c == null || live.ram_temp_c == null || live.driver === "old");
  const [asked, setAsked] = useState(false);
  async function turnOn() {
    setAsked(true);
    try {
      await api.sensorsInstall();
    } catch (e) {
      onError((e as Error).message);
    } finally {
      window.setTimeout(() => setAsked(false), 4000);
    }
  }
  return (
    <div className="flex flex-col gap-2">
      <section aria-label="Hardware" className="card grid grid-cols-3 items-stretch overflow-hidden">
        <Card label="Processor" model={names.Processor} usage={stats?.cpu ?? null} usageNote="Reading" data={line("cpu")} max={100} facts={cpuFacts} onOpen={() => onPart("Processor")} />
        <Card label="Memory" side={stats ? `${memPct.toFixed(0)}% of ${stats.mem_total_gb.toFixed(0)} GB` : undefined} model={names.Memory} usage={stats?.mem_used_gb ?? null} usageNote="Reading" data={line("mem")} max={stats?.mem_total_gb ?? 16} facts={ramFacts} onOpen={() => onPart("Memory")} />
        <Card label="Graphics" side={others.length ? `+${others.length} more` : undefined} model={names.Graphics} usage={gpu?.usage_pct ?? null} usageNote={live ? (gpu ? "Load not available" : "No graphics card found") : "Reading"} data={line("gpu")} max={100} facts={gpuFacts} onOpen={() => onPart("Graphics")} />
      </section>
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 px-1 text-[.8125rem] text-mute">
        <span>{[stats?.latency_ms != null ? `Ping ${stats.latency_ms} ms` : "", live?.source ? `Some sensors from ${live.source}` : ""].filter(Boolean).join(" · ")}</span>
        <span>Click a card for live graphs</span>
      </div>
      {need && (
        <section aria-label="Temperatures" className="card flex flex-wrap items-center justify-between gap-x-6 gap-y-3 px-5 py-4">
          <div className="min-w-0 max-w-[46rem] flex-1 basis-80">
            <h2 className="text-[.9375rem] font-semibold">{live.driver === "old" ? "The sensor driver is too old" : live.driver === "silent" ? "The sensor driver does not answer" : "Turn on processor and memory temperatures"}</h2>
            <p className="mt-1 text-[.8125rem] text-mute">
              {live.driver === "old" ? "FACEIT does not start with an old version. Astral can update it." : live.driver === "silent" ? "Restart the PC. If that does not help, install it again." : "Windows only lets drivers read them, so Astral installs PawnIO, a small signed one. You do this once. Keep it updated if you play on FACEIT, which refuses old versions. You can remove it under Apps, Programs."}
            </p>
          </div>
          <button className="btn-primary px-6 py-2.5 text-sm" disabled={asked} onClick={() => void turnOn()}>{live.driver === "old" ? "Update" : live.driver === "silent" ? "Install again" : "Turn on"}</button>
        </section>
      )}
      <HardwareDetail cores={live?.cpu_parts ?? []} part={part} onPart={onPart} samples={samples} names={names} facts={facts} memTotal={stats?.mem_total_gb ?? 16} vramTotal={gpu?.vram_total_mb != null ? gpu.vram_total_mb / 1024 : null} fanIsRpm={gpu?.fan_pct == null} />
    </div>
  );
}

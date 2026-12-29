import { motion } from "framer-motion";
import { useState } from "react";
import { tempColor } from "../lib/format";
import type { HardwareInfo, LiveHardware, Stats } from "../lib/types";
import AnimatedNumber from "./AnimatedNumber";
import Sparkline from "./Sparkline";

interface Props {
  stats: Stats | null;
  live: LiveHardware | null;
  hw: HardwareInfo | null;
  history: { cpu: number[]; mem: number[]; gpu: number[] };
  latency: number | null;
  onPrograms: () => void;
}

interface Metric {
  label: string;
  value: string | null;
  color?: string;
}

const NONE = <span className="text-dim" aria-label="Not available">–</span>;
const degrees = (label: string, c: number | null | undefined): Metric => ({ label, value: c != null ? `${c.toFixed(0)} °C` : null, color: c != null ? tempColor(c) : undefined });

function Card({ open, label, side, model, usage, usageNote, data, max, facts, more }: { open: boolean; label: string; side?: string; model: string; usage: number | null; usageNote: string; data: number[]; max?: number; facts: Metric[]; more: Metric[] }) {
  return (
    <div className="relative flex min-w-0 flex-col px-5 pt-4 not-first:border-l not-first:border-white/[.07]">
      <div className="flex items-baseline justify-between gap-2 text-[.8125rem]">
        <span className="font-semibold">{label}</span>
        <span className="truncate text-mute">{side}</span>
      </div>
      <div className="mt-1 text-[2.375rem] leading-tight font-semibold tracking-tight tabular-nums">
        {usage == null ? <span className="text-dim">...</span> : <AnimatedNumber value={usage} decimals={label === "Memory" ? 1 : 0} />}
        <span className="ml-1 text-base text-mute">{label === "Memory" ? "GB" : "%"}</span>
      </div>
      <div className="truncate text-[.8125rem] text-dim" title={model}>{model || usageNote}</div>
      <dl className="mt-3 flex flex-wrap gap-x-5 gap-y-2">
        {facts.map((m) => (
          <div key={m.label} className="min-w-0">
            <dt className="text-[.75rem] text-mute">{m.label}</dt>
            <dd className="text-[.9375rem] font-semibold whitespace-nowrap tabular-nums" style={{ color: m.color }}>{m.value ?? NONE}</dd>
          </div>
        ))}
      </dl>
      <div className="-mx-5 mt-auto pt-2"><Sparkline values={data} max={max} /></div>
      {open && (
        <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} className="overflow-hidden">
          <dl className="mb-4 grid gap-x-4 gap-y-2 border-t border-white/[.06] pt-3 text-[0.8125rem]" style={{ gridTemplateColumns: "1fr auto" }}>
            {more.map((m) => (
              <div key={m.label} className="contents">
                <dt className="text-mute">{m.label}</dt>
                <dd className="text-right font-medium">{m.value ?? NONE}</dd>
              </div>
            ))}
          </dl>
        </motion.div>
      )}
    </div>
  );
}

export default function HardwareCards({ stats, live, hw, history, latency, onPrograms }: Props) {
  const gpu = live?.gpus[0] ?? null;
  const others = live?.gpus.slice(1) ?? [];
  const memPct = stats ? (stats.mem_used_gb / Math.max(0.1, stats.mem_total_gb)) * 100 : 0;
  const mhz = (v: number | null | undefined) => (v != null ? `${v} MHz` : null);

  const cpuFacts: Metric[] = [
    { label: "Speed", value: live?.cpu_mhz != null ? `${(live.cpu_mhz / 1000).toFixed(2)} GHz` : null },
    degrees("Temperature", live?.cpu_temp_c),
  ];
  const cpuMore: Metric[] = [
    { label: "Cores", value: hw?.cpu.threads ? `${hw.cpu.cores} cores, ${hw.cpu.threads} threads` : null },
    { label: "Base speed", value: hw?.cpu.max_mhz ? `${(hw.cpu.max_mhz / 1000).toFixed(2)} GHz` : null },
  ];

  const ramFacts: Metric[] = [
    { label: "Speed", value: mhz(hw?.ram.speed_mts) },
    // Without a program that shares the real ones, the first timing the sticks are sold with is all that is known.
    live?.ram_timings || !hw?.ram.rated_cl ? { label: "Timings", value: live?.ram_timings ?? null } : { label: "Sold as", value: `CL${hw.ram.rated_cl}` },
    degrees("Temperature", live?.ram_temp_c),
  ];
  const ramMore: Metric[] = [
    { label: "In use", value: stats ? `${stats.mem_used_gb.toFixed(1)} of ${stats.mem_total_gb.toFixed(0)} GB` : null },
    { label: "Sold as", value: hw?.ram.rated_mts ? `${hw.ram.rated_mts} MHz${hw.ram.rated_cl ? ` CL${hw.ram.rated_cl}` : ""}` : null },
    { label: "Modules", value: hw?.ram.modules ? String(hw.ram.modules) : null },
  ];

  const gpuFacts: Metric[] = [{ label: "Speed", value: mhz(gpu?.core_mhz) }, degrees("Temperature", gpu?.temp_c)];
  const gpuMore: Metric[] = [
    { label: "Video memory speed", value: mhz(gpu?.mem_mhz) },
    { label: "Video memory", value: gpu?.vram_total_mb != null ? `${gpu.vram_used_mb != null ? `${(gpu.vram_used_mb / 1024).toFixed(1)} of ` : ""}${(gpu.vram_total_mb / 1024).toFixed(gpu.vram_total_mb < 1024 ? 1 : 0)} GB` : null },
    ...others.map((g) => ({ label: g.name, value: [g.usage_pct != null ? `${g.usage_pct.toFixed(0)}%` : "", g.temp_c != null ? `${g.temp_c.toFixed(0)} °C` : ""].filter(Boolean).join(", ") || null })),
  ];

  const missing = live ? [live.cpu_temp_c == null && "processor temperature", live.ram_timings == null && "memory timings", live.ram_temp_c == null && "memory temperature"].filter(Boolean) as string[] : [];
  const list = missing.length > 1 ? `${missing.slice(0, -1).join(", ")} and ${missing[missing.length - 1]}` : missing[0];

  const [open, setOpen] = useState(false);
  const [help, setHelp] = useState(false);
  return (
    <div className="flex flex-col gap-2">
      <section aria-label="Hardware" className="card grid grid-cols-3 items-stretch overflow-hidden">
        <Card open={open} label="Processor" model={hw?.cpu.name ?? ""} usage={stats?.cpu ?? null} usageNote={stats ? (stats.cpu < 60 ? "Normal load" : "Busy") : "Reading"} data={history.cpu} max={100} facts={cpuFacts} more={cpuMore} />
        <Card open={open} label="Memory" side={stats ? `${memPct.toFixed(0)}% of ${stats.mem_total_gb.toFixed(0)} GB` : undefined} model={hw ? `${hw.ram.kind || "RAM"}${hw.ram.modules ? `, ${hw.ram.modules} ${hw.ram.modules === 1 ? "module" : "modules"}` : ""}` : ""} usage={stats?.mem_used_gb ?? null} usageNote={stats ? "" : "Reading"} data={history.mem} max={stats?.mem_total_gb ?? 16} facts={ramFacts} more={ramMore} />
        <Card open={open} label="Graphics" side={others.length ? `+${others.length} more` : undefined} model={gpu?.name ?? hw?.gpus[0] ?? ""} usage={gpu?.usage_pct ?? null} usageNote={live ? (gpu ? "Load not available" : "No graphics card found") : "Reading"} data={history.gpu} max={100} facts={gpuFacts} more={gpuMore} />
      </section>
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 px-1 text-[.8125rem] text-mute">
        <span>{[latency != null ? `Ping ${latency} ms` : "", live?.source ? `Sensors from ${live.source}` : ""].filter(Boolean).join(" · ")}</span>
        <span className="flex gap-4">
          {missing.length > 0 && <button aria-expanded={help} className="text-[#d980f5] hover:text-white" onClick={() => setHelp((v) => !v)}>{help ? "Hide help" : "Show what is missing"}</button>}
          <button aria-expanded={open} className="hover:text-white" onClick={() => setOpen((v) => !v)}>{open ? "Hide hardware details" : "Show hardware details"}</button>
        </span>
      </div>
      {help && missing.length > 0 && (
        <motion.section initial={{ opacity: 0, y: -6 }} animate={{ opacity: 1, y: 0 }} aria-label="Missing sensors" className="card px-5 py-4 text-[.8125rem] leading-relaxed">
          <h2 className="text-[.9375rem] font-semibold">Get {list}</h2>
          <p className="mt-1 text-mute">Windows does not share this, and reading it takes a driver. Astral has none, because FACEIT and other anti-cheat can block such drivers. It can show what HWiNFO reads instead, while HWiNFO is open.</p>
          <ol className="mt-3 list-decimal space-y-1 pl-5">
            <li>Install HWiNFO from Apps. It is free for personal use.</li>
            <li>Start HWiNFO, open Settings and turn on Shared Memory Support.</li>
            <li>Start Sensors and leave the window open. The numbers appear here within a few seconds.</li>
          </ol>
          <p className="mt-3 text-mute">The free HWiNFO turns sharing off after 12 hours. Then turn it on again. Close HWiNFO before you play if your anti-cheat complains. MSI Afterburner also works, but only for the processor temperature.</p>
          <button className="btn mt-3 px-4 py-2" onClick={onPrograms}>Open Apps</button>
        </motion.section>
      )}
    </div>
  );
}

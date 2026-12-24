import { motion } from "framer-motion";
import { useState } from "react";
import { formatMhz, tempColor } from "../lib/format";
import type { HardwareInfo, LiveHardware, Stats } from "../lib/types";
import AnimatedNumber from "./AnimatedNumber";
import Sparkline from "./Sparkline";

interface Props {
  stats: Stats | null;
  live: LiveHardware | null;
  hw: HardwareInfo | null;
  history: { cpu: number[]; mem: number[]; gpu: number[] };
  latency: number | null;
}

interface Metric {
  label: string;
  value: string;
  color?: string;
  /** Shown when the value is missing, so nobody wonders why. */
  why?: string;
}

function Card({ open, side, label, model, usage, usageNote, data, max, metrics }: { open: boolean; side?: { text: string; color?: string }; label: string; model: string; usage: number | null; usageNote: string; data: number[]; max?: number; metrics: Metric[] }) {
  return (
    <div className="relative min-w-0 px-5 pt-4 not-first:border-l not-first:border-white/[.07]">
      <div className="flex items-baseline justify-between gap-2 text-[.8125rem]">
        <span className="font-semibold">{label}</span>
        <span className="truncate text-mute" style={{ color: side?.color }}>{side?.text}</span>
      </div>
      <div className="mt-1 text-[2.375rem] leading-tight font-semibold tracking-tight tabular-nums">
        {usage == null ? <span className="text-dim">...</span> : <AnimatedNumber value={usage} decimals={label === "Memory" ? 1 : 0} />}
        <span className="ml-1 text-base text-mute">{label === "Memory" ? "GB" : "%"}</span>
      </div>
      <div className="truncate text-[.8125rem] text-dim" title={model}>{model || usageNote}</div>
      <div className="-mx-5 mt-2"><Sparkline values={data} max={max} /></div>
      {open && (
        <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} className="overflow-hidden">
      <dl className="mb-4 grid gap-x-4 gap-y-2 border-t border-white/[.06] pt-3 text-[0.8125rem]" style={{ gridTemplateColumns: "1fr auto" }}>
        {metrics.map((m) => (
          <div key={m.label} className="contents">
            <dt className="text-mute">{m.label}</dt>
            <dd className="text-right font-medium" style={{ color: m.color }}>
              {m.value}
              {m.why && <span className="block max-w-[11.875rem] text-[0.75rem] leading-snug font-normal text-dim">{m.why}</span>}
            </dd>
          </div>
        ))}
      </dl>
        </motion.div>
      )}
    </div>
  );
}

export default function HardwareCards({ stats, live, hw, history, latency }: Props) {
  const gpu = live?.gpus[0] ?? null;
  const others = (live?.gpus.length ?? 0) > 1 ? ` (+${live!.gpus.length - 1} more)` : "";
  const memPct = stats ? (stats.mem_used_gb / Math.max(0.1, stats.mem_total_gb)) * 100 : 0;
  const cpuTemp = live?.cpu_temp_c ?? null;
  const gpuName = gpu?.name ?? hw?.gpus[0] ?? "";

  const cpuMetrics: Metric[] = [
    { label: "Speed", value: formatMhz(live?.cpu_mhz ?? null) },
    cpuTemp != null
      ? { label: "Temperature", value: `${cpuTemp.toFixed(0)} °C`, color: tempColor(cpuTemp) }
      : { label: "Temperature", value: "Not available", why: live ? "This PC does not share its CPU sensor with Windows." : undefined },
  ];
  if (hw?.cpu.threads) cpuMetrics.push({ label: "Cores", value: `${hw.cpu.cores} cores, ${hw.cpu.threads} threads` });

  const ramMetrics: Metric[] = [
    { label: "Speed", value: hw?.ram.speed_mts ? `${hw.ram.kind ? hw.ram.kind + " " : ""}${hw.ram.speed_mts} MT/s` : "Not available" },
    { label: "In use", value: stats ? `${memPct.toFixed(0)}%` : "..." },
  ];
  if (hw?.ram.modules) ramMetrics.push({ label: "Modules", value: String(hw.ram.modules) });

  const gpuMetrics: Metric[] = [
    { label: "Speed", value: gpu?.core_mhz != null ? formatMhz(gpu.core_mhz) : "Not available", why: gpu && gpu.core_mhz == null ? "Only NVIDIA cards report speed for now." : undefined },
    gpu?.temp_c != null
      ? { label: "Temperature", value: `${gpu.temp_c.toFixed(0)} °C`, color: tempColor(gpu.temp_c) }
      : { label: "Temperature", value: "Not available", why: gpu ? "Only NVIDIA cards report temperature for now." : undefined },
  ];
  if (gpu?.mem_mhz != null) gpuMetrics.push({ label: "Video memory speed", value: formatMhz(gpu.mem_mhz) });
  if (gpu?.vram_total_mb != null) gpuMetrics.push({ label: "Video memory", value: `${((gpu.vram_used_mb ?? 0) / 1024).toFixed(1)} of ${(gpu.vram_total_mb / 1024).toFixed(0)} GB` });

  const [open, setOpen] = useState(false);
  return (
    <div className="flex flex-col gap-2">
    <section aria-label="Hardware" className="card grid grid-cols-3 items-start overflow-hidden">
      <Card open={open} side={cpuTemp != null ? { text: `${cpuTemp.toFixed(0)} °C`, color: tempColor(cpuTemp) } : undefined} label="Processor" model={hw?.cpu.name ?? ""} usage={stats?.cpu ?? null} usageNote={stats ? (stats.cpu < 60 ? "Normal load" : "Busy") : "Reading"} data={history.cpu} max={100} metrics={cpuMetrics} />
      <Card open={open} side={stats ? { text: `${memPct.toFixed(0)}% used` } : undefined} label="Memory" model={hw ? `${hw.ram.kind || "RAM"}, ${stats ? stats.mem_total_gb.toFixed(0) : "?"} GB` : ""} usage={stats?.mem_used_gb ?? null} usageNote={stats ? `of ${stats.mem_total_gb.toFixed(0)} GB` : "Reading"} data={history.mem} max={stats?.mem_total_gb ?? 16} metrics={ramMetrics} />
      <Card open={open} side={gpu?.temp_c != null ? { text: `${gpu.temp_c.toFixed(0)} °C`, color: tempColor(gpu.temp_c) } : undefined} label="Graphics" model={gpuName + others} usage={gpu?.usage_pct ?? null} usageNote={live ? (gpu?.usage_pct != null ? (gpu.usage_pct < 70 ? "Normal load" : "Busy") : gpu ? "Load not available" : "No graphics card found") : "Reading"} data={history.gpu} max={100} metrics={gpuMetrics} />
    </section>
    <div className="flex items-center justify-between px-1 text-[.8125rem] text-mute">
      <span>{latency != null ? `Ping ${latency} ms` : ""}</span>
      <button aria-expanded={open} className="hover:text-white" onClick={() => setOpen((v) => !v)}>
        {open ? "Hide hardware details" : "Show hardware details"}
      </button>
    </div>
    </div>
  );
}

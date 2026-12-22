import { motion } from "framer-motion";
import { formatMhz, tempColor } from "../lib/format";
import type { HardwareInfo, LiveHardware, Stats } from "../lib/types";
import AnimatedNumber from "./AnimatedNumber";
import Icon, { type IconName } from "./Icon";
import Gauge from "./Gauge";
import Sparkline from "./Sparkline";

interface Props {
  stats: Stats | null;
  live: LiveHardware | null;
  hw: HardwareInfo | null;
  history: { cpu: number[]; mem: number[]; gpu: number[] };
}

interface Metric {
  label: string;
  value: string;
  color?: string;
  /** Shown when the value is missing, so nobody wonders why. */
  why?: string;
}

function Card({ i, icon, label, model, usage, usageNote, data, max, metrics }: { i: number; icon: IconName; label: string; model: string; usage: number | null; usageNote: string; data: number[]; max?: number; metrics: Metric[] }) {
  return (
    <motion.div initial={{ opacity: 0, y: 16 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.55, delay: 0.06 * i }} className="card min-w-[200px] flex-1 !rounded-[20px] px-5 py-[18px]">
      <div className="flex items-center justify-between text-[13px] text-mute">
        <span className="font-medium text-ink">{label}</span>
        <Icon name={icon} size={18} color="var(--color-dim)" />
      </div>
      <div className="mt-1 truncate text-[12.5px] text-dim" title={model}>{model || "Reading"}</div>
      <div className="mt-3">
        <Gauge ratio={usage == null ? 0 : usage / (max ?? 100)}>
          <div className="text-center">
            <div className="font-display text-[38px] leading-none font-bold">
              {usage == null ? "..." : <AnimatedNumber value={usage} decimals={label === "Memory" ? 1 : 0} />}
              <span className="ml-0.5 text-base text-mute">{label === "Memory" ? "GB" : "%"}</span>
            </div>
            <div className="mt-1 max-w-[96px] text-[11px] leading-tight text-dim">{usageNote}</div>
          </div>
        </Gauge>
      </div>
      <div className="mt-3"><Sparkline values={data} max={max} /></div>
      <dl className="mt-3 grid gap-x-4 gap-y-2 border-t border-white/[.06] pt-3 text-[13px]" style={{ gridTemplateColumns: "1fr auto" }}>
        {metrics.map((m) => (
          <div key={m.label} className="contents">
            <dt className="text-mute">{m.label}</dt>
            <dd className="text-right font-medium" style={{ color: m.color }}>
              {m.value}
              {m.why && <span className="block max-w-[190px] text-[11px] leading-snug font-normal text-dim">{m.why}</span>}
            </dd>
          </div>
        ))}
      </dl>
    </motion.div>
  );
}

export default function HardwareCards({ stats, live, hw, history }: Props) {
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

  return (
    <section aria-label="Hardware" className="flex flex-wrap gap-4">
      <Card i={3} icon="cpu" label="Processor" model={hw?.cpu.name ?? ""} usage={stats?.cpu ?? null} usageNote={stats ? (stats.cpu < 60 ? "Normal load" : "Busy") : "Reading"} data={history.cpu} max={100} metrics={cpuMetrics} />
      <Card i={4} icon="ram" label="Memory" model={hw ? `${hw.ram.kind || "RAM"}, ${stats ? stats.mem_total_gb.toFixed(0) : "?"} GB` : ""} usage={stats?.mem_used_gb ?? null} usageNote={stats ? `of ${stats.mem_total_gb.toFixed(0)} GB` : "Reading"} data={history.mem} max={stats?.mem_total_gb ?? 16} metrics={ramMetrics} />
      <Card i={5} icon="monitor" label="Graphics" model={gpuName + others} usage={gpu?.usage_pct ?? null} usageNote={live ? (gpu?.usage_pct != null ? (gpu.usage_pct < 70 ? "Normal load" : "Busy") : gpu ? "Load not available" : "No graphics card found") : "Reading"} data={history.gpu} max={100} metrics={gpuMetrics} />
    </section>
  );
}

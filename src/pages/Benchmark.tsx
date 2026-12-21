import { motion } from "framer-motion";
import { useEffect, useState } from "react";
import { PageHeader } from "../components/PageHeader";
import { api } from "../lib/api";
import type { BenchResult } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}

const grow = (delay: number) => ({ initial: { scaleX: 0 }, animate: { scaleX: 1 }, transition: { duration: 1, delay, ease: "easeOut" as const } });

interface Metric {
  key: keyof BenchResult;
  label: string;
  unit: string;
  lower?: boolean;
}
const METRICS: Metric[] = [
  { key: "cpu_single", label: "CPU, one core", unit: "M steps/s" },
  { key: "cpu_multi", label: "CPU, all cores", unit: "M steps/s" },
  { key: "memory_mbs", label: "Memory copy", unit: "MB/s" },
  { key: "disk_write_mbs", label: "Disk write", unit: "MB/s" },
  { key: "disk_read_mbs", label: "Disk read", unit: "MB/s" },
  { key: "latency_ms", label: "Internet latency", unit: "ms", lower: true },
];

const num = (v: number | null) => (v === null ? "n/a" : v >= 100 ? Math.round(v).toLocaleString("en") : v.toFixed(1));
const change = (b: number | null, a: number | null, lower?: boolean) => {
  if (b === null || a === null || b <= 0) return null;
  const p = ((a - b) / b) * 100 * (lower ? -1 : 1);
  return p;
};

export default function Benchmark({ say, log }: Props) {
  const [runs, setRuns] = useState<BenchResult[]>([]);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.benchmarkHistory().then(setRuns).catch(() => undefined);
  }, []);

  async function run(label: string) {
    setBusy(true);
    try {
      setRuns(await api.runBenchmark(label));
      log(`Benchmark finished (${label})`);
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(false);
    }
  }

  async function clear() {
    try {
      await api.clearBenchmarks();
      setRuns([]);
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    }
  }

  const after = runs[0];
  const before = runs[runs.length > 1 ? runs.length - 1 : 0];
  const compare = runs.length > 1;

  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pt-7 pb-12">
      <PageHeader eyebrow="Benchmark" title="Before and after">
        <div className="flex items-center gap-3">
          {runs.length > 0 && <button className="btn px-5 py-[11px] text-[13px]" disabled={busy} onClick={clear}>Clear results</button>}
          <button className="btn-primary px-5 py-[11px] text-[13px]" disabled={busy} onClick={() => run(runs.length === 0 ? "Before" : "After")}>
            {busy ? "Measuring, about 10 seconds" : runs.length === 0 ? "Run first benchmark" : "Run again"}
          </button>
        </div>
      </PageHeader>
      <p className="max-w-2xl text-[13.5px] leading-relaxed text-mute">
        Measures what this PC can do: processor, memory, disk and connection. Run it before you apply tweaks and again afterwards. Close other programs first for a fair result. It measures the PC itself, not frame rates in a particular game.
      </p>

      {!after ? (
        <div className="card !rounded-[22px] px-6 py-12 text-center text-sm text-mute">No results yet. Run the first benchmark to set your starting point.</div>
      ) : (
        <>
          {compare && <div className="text-[13px] text-mute">Comparing your first run to the latest one. {runs.length} runs are saved.</div>}
          <section className="grid gap-4" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(300px, 1fr))" }}>
            {METRICS.map((m, i) => {
              const a = after[m.key] as number | null;
              const b = before[m.key] as number | null;
              const d = compare ? change(b, a, m.lower) : null;
              const max = Math.max(a ?? 0, b ?? 0, 1);
              return (
                <div key={m.key} className="card !rounded-[20px] px-6 py-[22px]">
                  <div className="text-[13px] text-mute">{m.label}</div>
                  <div className="mt-2.5 flex items-baseline gap-2.5">
                    {compare && <><span className="font-display text-[20px] font-semibold text-dim">{num(b)}</span><span className="text-dim">to</span></>}
                    <span className="font-display text-4xl font-semibold">{num(a)}</span>
                    <span className="text-[12px] text-dim">{m.unit}</span>
                    {d !== null && <span className="ml-auto font-display text-sm font-semibold" style={{ color: d >= 0 ? "var(--color-accent)" : "var(--color-amber)" }}>{d >= 0 ? "+" : ""}{d.toFixed(0)}%</span>}
                  </div>
                  {compare && (
                    <div className="mt-[18px] flex flex-col gap-2">
                      <div className="h-2 rounded-full bg-white/[.06]"><motion.div {...grow(0.1 + i * 0.05)} className="h-full origin-left rounded-full bg-white/35" style={{ width: `${((b ?? 0) / max) * 100}%` }} /></div>
                      <div className="h-2 rounded-full bg-white/[.06]"><motion.div {...grow(0.2 + i * 0.05)} className="h-full origin-left rounded-full bg-accent" style={{ width: `${((a ?? 0) / max) * 100}%` }} /></div>
                    </div>
                  )}
                </div>
              );
            })}
          </section>
          <p className="max-w-2xl text-[12.5px] leading-relaxed text-dim">Small differences of a few percent are normal noise between runs. Disk reads can be served from Windows' cache, so compare them only with each other.</p>
        </>
      )}
    </div>
  );
}

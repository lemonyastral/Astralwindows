import { motion } from "framer-motion";
import { useEffect, useState } from "react";
import Stage from "../components/Stage";
import { PageHeader } from "../components/PageHeader";
import Tabs from "../components/Tabs";
import Fps from "./Fps";
import TweakTest from "../components/TweakTest";
import { api } from "../lib/api";
import { core } from "../lib/core3d";
import type { BenchResult, Listing, TweakInfo } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
  tweaks: TweakInfo[];
  onListing: (l: Listing) => void;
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

const TABS = [["pc", "This PC"], ["games", "In games"], ["tweak", "Test a tweak"]] as const;

export default function Benchmark(props: Props) {
  const [tab, setTab] = useState<"pc" | "games" | "tweak">("pc");
  const tabs = <Tabs label="Benchmark" tabs={TABS} tab={tab} onTab={setTab} />;
  if (tab === "pc") return <Pc {...props} tabs={tabs} />;
  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pb-12">
      {tab === "games" ? (
        <>
          <PageHeader title="Frame rate in games" sub="Average and 1% low in any DirectX 9 to 12 game, and why it stuttered.">{tabs}</PageHeader>
          <Fps {...props} />
        </>
      ) : (
        <>
          <PageHeader title="Test a tweak" sub="Four runs in your own game, so you know what it gives on your PC.">{tabs}</PageHeader>
          <TweakTest {...props} />
        </>
      )}
    </div>
  );
}

function Pc({ say, log, tabs }: Pick<Props, "say" | "log"> & { tabs: React.ReactNode }) {
  const [runs, setRuns] = useState<BenchResult[]>([]);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.benchmarkHistory().then(setRuns).catch(() => undefined);
  }, []);

  // The ring round the logo is the progress bar. Astral does not know the exact time left, so it slows down near the end.
  useEffect(() => {
    if (!busy) return;
    const from = performance.now();
    core.energy = 0.6;
    core.fill = 0;
    core.dirty();
    // Give the logo a moment to settle, then stop drawing while the PC is measured.
    const quiet = window.setTimeout(() => (core.measuring = true), 250);
    const id = window.setInterval(() => {
      core.fill = 1 - Math.exp(-(performance.now() - from) / 5000);
      core.dirty();
    }, 1000);
    return () => {
      window.clearInterval(id);
      window.clearTimeout(quiet);
      core.measuring = false;
      core.fill = 1;
      core.energy = core.rest;
      core.spin += Math.PI * 2;
      core.pulse(1.3);
      window.setTimeout(() => {
        core.fill = -1;
        core.dirty();
      }, 1200);
    };
  }, [busy]);

  async function run(label: string) {
    setBusy(true);
    try {
      await new Promise((r) => setTimeout(r, 400));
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
    <div className="flex min-h-full flex-col gap-5 px-8 pb-12">
      <Stage
        title={busy ? "Measuring" : compare ? "Before and after" : after ? "Your starting point" : "How fast is this PC?"}
        sub={busy ? "About ten seconds. Leave the PC alone for a fair result." : after ? "Run it again after your tweaks to see what really changed. It measures the PC itself, not a game." : "Measures processor, memory, disk and connection. Run it before your tweaks and again afterwards, with other programs closed."}
      >
        <button className="btn-primary px-7 py-3 text-[.9375rem]" disabled={busy} onClick={() => run(runs.length === 0 ? "Before" : "After")}>
          {busy ? "Measuring" : runs.length === 0 ? "Run benchmark" : "Run again"}
        </button>
        {runs.length > 0 && <button className="btn px-6 py-3 text-[.9375rem]" disabled={busy} onClick={clear}>Clear results</button>}
        <div className="basis-full">{!busy && tabs}</div>
      </Stage>

      {!after ? (
        <p className="text-sm text-mute">No results yet.</p>
      ) : (
        <>
          {compare && <div className="text-[0.8125rem] text-mute">Comparing your first run to the latest one. {runs.length} runs are saved.</div>}
          <section className="grid gap-4" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(18rem, 1fr))" }}>
            {METRICS.map((m, i) => {
              const a = after[m.key] as number | null;
              const b = before[m.key] as number | null;
              const d = compare ? change(b, a, m.lower) : null;
              const max = Math.max(a ?? 0, b ?? 0, 1);
              return (
                <div key={m.key} className="card !rounded-[1.125rem] px-6 py-[1.375rem]">
                  <div className="text-[0.8125rem] text-mute">{m.label}</div>
                  <div className="mt-2.5 flex items-baseline gap-2.5">
                    {compare && <><span className="font-display text-[1.25rem] font-semibold text-dim">{num(b)}</span><span className="text-dim">to</span></>}
                    <span className="font-display text-4xl font-semibold">{num(a)}</span>
                    <span className="text-[0.75rem] text-dim">{m.unit}</span>
                    {d !== null && <span className="ml-auto font-display text-sm font-semibold" style={{ color: d >= 0 ? "var(--color-accent)" : "var(--color-amber)" }}>{d >= 0 ? "+" : ""}{d.toFixed(0)}%</span>}
                  </div>
                  {compare && (
                    <div className="mt-[1.125rem] flex flex-col gap-2">
                      <div className="h-2 rounded-full bg-white/[.06]"><motion.div {...grow(0.1 + i * 0.05)} className="h-full origin-left rounded-full bg-white/35" style={{ width: `${((b ?? 0) / max) * 100}%` }} /></div>
                      <div className="h-2 rounded-full bg-white/[.06]"><motion.div {...grow(0.2 + i * 0.05)} className="h-full origin-left rounded-full bg-accent" style={{ width: `${((a ?? 0) / max) * 100}%` }} /></div>
                    </div>
                  )}
                </div>
              );
            })}
          </section>
          <p className="max-w-2xl text-[0.7812rem] leading-relaxed text-dim">Small differences of a few percent are normal noise between runs. Disk reads can be served from Windows' cache, so compare them only with each other.</p>
        </>
      )}
    </div>
  );
}

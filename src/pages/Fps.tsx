import { useEffect, useState } from "react";
import { api } from "../lib/api";
import Hogs from "../components/Hogs";
import Stutter from "../components/Stutter";
import type { FpsRun, Overlays } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}
const WAIT = 10;
const LENGTHS = [30, 60, 120];
const round = (n: number) => (n >= 100 ? Math.round(n).toString() : n.toFixed(1));

/** The frame rate over time. */
function Curve({ values }: { values: number[] }) {
  if (values.length < 3) return null;
  const top = Math.max(...values) * 1.1 || 1;
  const points = values.map((v, i) => `${(i / (values.length - 1)) * 100},${40 - (v / top) * 40}`).join(" ");
  return (
    <svg viewBox="0 0 100 40" preserveAspectRatio="none" className="mt-4 h-24 w-full" role="img" aria-label={`Frame rate over time, between ${Math.round(Math.min(...values))} and ${Math.round(Math.max(...values))} FPS`}>
      <polygon points={`0,40 ${points} 100,40`} fill="rgba(217,128,245,.12)" />
      <polyline points={points} fill="none" stroke="#d980f5" strokeWidth="2" vectorEffect="non-scaling-stroke" strokeLinejoin="round" />
    </svg>
  );
}

export default function Fps({ say, log }: Props) {
  const [runs, setRuns] = useState<FpsRun[]>([]);
  const [length, setLength] = useState(60);
  const [from, setFrom] = useState<number | null>(null);
  const [now, setNow] = useState(0);
  const [over, setOver] = useState<Overlays | null>(null);

  useEffect(() => {
    api.fpsHistory().then(setRuns).catch(() => undefined);
    api.overlayList().then(setOver).catch(() => undefined);
    return () => void api.fpsStop().catch(() => undefined);
  }, []);
  useEffect(() => {
    if (from === null) return;
    const t = setInterval(() => setNow(Date.now()), 250);
    return () => clearInterval(t);
  }, [from]);

  async function measure() {
    setFrom(Date.now());
    setNow(Date.now());
    try {
      const r = await api.fpsMeasure(WAIT, length);
      setRuns(r);
      log(`Measured ${r[0].game}`);
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setFrom(null);
    }
  }
  async function clear() {
    try {
      await api.fpsClear();
      setRuns([]);
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    }
  }

  const passed = from === null ? 0 : (now - from) / 1000;
  const last = runs[0];
  const same = runs.filter((r) => r.game === last?.game);
  const first = same.length > 1 ? same[same.length - 1] : null;
  return (
    <>
      <section className="card flex flex-wrap items-center justify-between gap-5 !rounded-[1.125rem] px-6 py-5">
        <div className="min-w-0 flex-1 basis-72">
          <h2 className="font-display text-[1.0625rem] font-semibold" role="status">
            {from === null ? "Measure a game" : passed < WAIT ? `Go to your game. Starts in ${Math.ceil(WAIT - passed)}` : passed < WAIT + length ? `Measuring, ${Math.ceil(WAIT + length - passed)} seconds left` : "Working out the result"}
          </h2>
          <p className="mt-1 text-sm leading-relaxed text-mute">Start the game first, press Start here, and go back to the game. Play the same place each time, before and after your tweaks. Astral only listens to Windows and does not touch the game.</p>
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <div role="radiogroup" aria-label="How long" className="flex rounded-xl border border-white/10 p-1">
            {LENGTHS.map((l) => (
              <button key={l} role="radio" aria-checked={length === l} disabled={from !== null} onClick={() => setLength(l)} className="rounded-lg px-3 py-1.5 text-[0.8125rem]" style={{ background: length === l ? "rgba(185,156,248,.18)" : "transparent", color: length === l ? "#efe6ff" : "var(--color-mute)" }}>{l} s</button>
            ))}
          </div>
          {from === null ? <button className="btn-primary px-6 py-3 text-sm" onClick={() => void measure()}>Start</button> : <button className="btn px-6 py-3 text-sm" onClick={() => void api.fpsStop()}>Stop</button>}
        </div>
      </section>

      {last && (
        <section aria-label="Result" className="card !rounded-[1.125rem] px-6 py-5">
          <div className="flex flex-wrap items-baseline justify-between gap-3">
            <h2 className="font-display text-[1.0625rem] font-semibold">{last.game}</h2>
            <span className="text-[0.8125rem] text-dim">{last.stats.frames.toLocaleString("en")} frames in {Math.round(last.stats.seconds)} seconds</span>
          </div>
          <div className="mt-4 grid gap-4" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(9rem, 1fr))" }}>
            {([["Average", "average"], ["1% low", "low1"], ["0.1% low", "low01"]] as const).map(([label, key]) => {
              const d = first && first.stats[key] > 0 ? (last.stats[key] / first.stats[key] - 1) * 100 : null;
              return (
                <div key={key}>
                  <div className="text-[0.8125rem] text-mute">{label}</div>
                  <div className="mt-1 flex items-baseline gap-2">
                    <span className="font-display text-4xl font-semibold">{round(last.stats[key])}</span>
                    <span className="text-[0.75rem] text-dim">FPS</span>
                    {d !== null && <span className="font-display text-sm font-semibold" style={{ color: d >= 0 ? "var(--color-accent)" : "var(--color-amber)" }}>{d >= 0 ? "+" : ""}{d.toFixed(1)}%</span>}
                  </div>
                </div>
              );
            })}
          </div>
          <Curve values={last.stats.curve} />
          <p className="mt-3 text-[0.7812rem] leading-relaxed text-dim">{first ? "Compared with your first run of this game. " : ""}1% low is the average of the slowest 1% of the frames. Two runs without any change can differ by a few percent.</p>
        </section>
      )}

      {last?.report && <Stutter report={last.report} seconds={last.stats.seconds} />}

      {runs.length > 1 && (
        <section aria-label="Earlier runs" className="card !rounded-[1.125rem] px-6 py-4">
          <div className="flex items-center justify-between"><h2 className="font-display text-[1.0625rem] font-semibold">Earlier runs</h2><button className="btn px-4 py-2 text-[0.8125rem]" onClick={() => void clear()}>Clear</button></div>
          <table className="mt-2 w-full text-left text-[0.8125rem]">
            <thead className="text-dim"><tr><th className="py-2 font-normal">Game</th><th className="font-normal">When</th><th className="text-right font-normal">Average</th><th className="text-right font-normal">1% low</th></tr></thead>
            <tbody>
              {runs.slice(1, 11).map((r) => (
                <tr key={r.at} className="border-t border-white/[.06]"><td className="py-2 pr-3 break-all">{r.game}</td><td className="text-mute">{new Date(r.at * 1000).toLocaleString("sv-SE", { dateStyle: "short", timeStyle: "short" })}</td><td className="text-right tabular-nums">{round(r.stats.average)}</td><td className="text-right tabular-nums">{round(r.stats.low1)}</td></tr>
              ))}
            </tbody>
          </table>
        </section>
      )}

      {over && (
        <section aria-label="Overlays" className="card !rounded-[1.125rem] px-6 py-5">
          <div className="flex items-center justify-between gap-3">
            <h2 className="font-display text-[1.0625rem] font-semibold">Programs that can draw over games</h2>
            <button className="btn px-4 py-2 text-[0.8125rem]" onClick={() => void api.overlayList().then(setOver).catch((e) => say({ kind: "error", text: (e as Error).message }))}>Look again</button>
          </div>
          <p className="mt-1 text-sm text-mute">These are running now. Astral cannot see whether their overlay is on. Turn off the ones you do not use, one at a time, and measure again.</p>
          {over.running.length === 0 ? <p className="mt-3 text-sm">None of the known ones are running.</p> : (
            <dl className="mt-3 divide-y divide-white/[.06]">
              {over.running.map((o) => <div key={o.title} className="flex flex-wrap justify-between gap-x-6 gap-y-1 py-2.5 text-[0.875rem]"><dt className="font-medium">{o.title}</dt><dd className="text-mute">{o.how}</dd></div>)}
            </dl>
          )}
          {over.vulkan.length > 0 && <p className="mt-3 text-[0.7812rem] break-words text-dim">Loaded into every Vulkan game: {over.vulkan.join(", ")}</p>}
        </section>
      )}
      <Hogs say={say} log={log} />
    </>
  );
}

import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import type { LagPart } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}
const PARTS = [["idle", "Resting", "The line with nothing going on"], ["down", "Full download", "As when somebody at home downloads a game"], ["up", "Full upload", "As when a phone sends its pictures to the cloud"]] as const;
type Id = (typeof PARTS)[number][0];
const SECONDS = 8;

/** Same steps as most tests of this use, from how many ms the ping grows. */
const grade = (more: number) => {
  const word = more < 5 ? "A+" : more < 30 ? "A" : more < 60 ? "B" : more < 200 ? "C" : more < 400 ? "D" : "F";
  return { word, color: more < 30 ? "#8fe3b4" : more < 60 ? "var(--color-amber)" : "#ff9d8a" };
};

/** What the line is good enough for while somebody else uses it. */
function verdicts(r: Record<Id, LagPart | undefined>) {
  const full = [r.down, r.up].filter((p): p is LagPart => !!p);
  if (!r.idle || !full.length) return [];
  const ping = Math.max(...full.map((p) => p.internet.usual_ms)), jitter = Math.max(...full.map((p) => p.internet.jitter_ms));
  const lost = Math.max(...full.map((p) => p.internet.lost / Math.max(1, p.internet.sent)));
  const say = (good: boolean, fair: boolean) => (good ? { word: "Good", color: "#8fe3b4" } : fair ? { word: "Fair", color: "var(--color-amber)" } : { word: "Bad", color: "#ff9d8a" });
  const up = r.up?.mbps ?? null;
  return [
    { what: "Shooters online", ...say(ping < 50 && jitter < 10 && lost < 0.01, ping < 100 && jitter < 30 && lost < 0.03) },
    { what: "Voice chat", ...say(ping < 150 && jitter < 30 && lost < 0.02, ping < 300 && lost < 0.05) },
    ...(up === null ? [] : [{ what: "Streaming your game", ...say(up >= 12 && lost < 0.02, up >= 6 && lost < 0.05) }]),
  ];
}

function advice(r: Record<Id, LagPart | undefined>): string[] {
  const { idle, down, up } = r;
  if (!idle || !down) return [];
  const more = (p?: LagPart) => (p ? p.internet.usual_ms - idle.internet.usual_ms : 0);
  const out: string[] = [];
  const home = Math.max(idle.router?.worst_ms ?? 0, 0);
  if (home > 15) out.push(`Even your own router takes up to ${Math.round(home)} ms to answer while nothing happens. That is between the PC and the router, so use a cable, or move closer and use 5 or 6 GHz Wi-Fi.`);
  const worst = Math.max(more(down), more(up));
  const routerToo = Math.max(down.router?.usual_ms ?? 0, up?.router?.usual_ms ?? 0) - (idle.router?.usual_ms ?? 0) > worst * 0.6;
  if (worst >= 15) {
    if (routerToo && down.router) out.push("The delay is already there on the way to your router. That points at Wi-Fi: a cable helps most.");
    else out.push(`Turn on SQM or Smart Queue in your router, and set it to about 90% of your speed: ${Math.round((down.mbps ?? 0) * 0.9)} Mbit/s down${up ? ` and ${Math.round((up.mbps ?? 0) * 0.9)} up` : ""}. It lets small game packets go first. Not every router has it. Ordinary QoS with your PC first also helps some.`);
    out.push("Until then, pause downloads and cloud backup on every device while you play. No setting in Windows can fix a line that is full.");
  }
  const lost = [idle, down, up].reduce((a, p) => a + (p?.internet.lost ?? 0), 0);
  const sent = [idle, down, up].reduce((a, p) => a + (p?.internet.sent ?? 0), 0);
  if (lost / sent > 0.02) out.push(`${lost} of ${sent} pings never came back. Lost packets are felt as rubber-banding. Try another cable, restart the router, and tell your provider if it stays.`);
  if (!out.length) out.push("Your line stays quick when it is full. If a game still lags, it is the server, the way there, or the game itself.");
  return out;
}

/** How much the ping grows while the line is full. */
export default function LagTest({ say, log }: Props) {
  const [at, setAt] = useState<Id | null>(null);
  const [r, setR] = useState<Record<Id, LagPart | undefined>>({ idle: undefined, down: undefined, up: undefined });
  const gone = useRef(false);
  useEffect(() => {
    gone.current = false;
    return () => { gone.current = true; void api.fpsStop().catch(() => undefined); };
  }, []);

  async function run() {
    let now: typeof r = { idle: undefined, down: undefined, up: undefined };
    setR(now);
    try {
      for (const [id] of PARTS) {
        if (gone.current) return;
        setAt(id);
        try {
          now = { ...now, [id]: await api.lagPart(id, SECONDS) };
        } catch (e) {
          // The upload's server can say no. The rest is still worth showing.
          if (id !== "up" || (e as Error).message === "Stopped.") throw e;
          if (!gone.current) say({ kind: "info", text: `The upload could not be measured. ${(e as Error).message}` });
        }
        setR(now);
      }
      const plus = (p?: LagPart) => Math.max(0, Math.round((p?.internet.usual_ms ?? 0) - (now.idle?.internet.usual_ms ?? 0)));
      log(`Connection test: +${plus(now.down)} ms with a full download${now.up ? `, +${plus(now.up)} ms with a full upload` : ""}`);
    } catch (e) {
      if (!gone.current && (e as Error).message !== "Stopped.") say({ kind: "error", text: (e as Error).message });
    } finally {
      setAt(null);
    }
  }
  const tips = at ? [] : advice(r);
  return (
    <section aria-label="Lag test" className="card !rounded-[1.125rem] px-6 py-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="min-w-0 flex-1 basis-72">
          <h2 className="font-display text-[1.0625rem] font-semibold">Lag when the line is full</h2>
          <p className="mt-1 max-w-3xl text-[0.8438rem] leading-relaxed text-mute">Your ping can be fine until somebody downloads something. Astral fills the line for a few seconds and measures the ping meanwhile. It can use up to 1.5 GB on a fast line, so do not run it on mobile data.</p>
        </div>
        {at ? <button className="btn px-6 py-3 text-sm" onClick={() => void api.fpsStop()}>Stop</button> : <button className="btn-primary px-6 py-3 text-sm" onClick={() => void run()}>{r.down ? "Test again" : "Start"}</button>}
      </div>
      {(at || r.idle) && (
        <div className="mt-5 grid gap-3" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(14rem, 1fr))" }}>
          {PARTS.map(([id, title, sub]) => {
            const p = r[id], more = p && r.idle ? Math.max(0, p.internet.usual_ms - r.idle.internet.usual_ms) : 0;
            const g = id === "idle" ? null : p ? grade(more) : null;
            return (
              <div key={id} className="rounded-xl border border-white/10 px-4 py-3.5" aria-busy={at === id}>
                <div className="flex items-baseline justify-between gap-2"><h3 className="text-[0.875rem] font-medium">{title}</h3>{g && <span className="text-[0.8125rem] font-semibold" style={{ color: g.color }}>{g.word}</span>}</div>
                <p className="mt-0.5 text-[0.75rem] text-dim">{sub}</p>
                <div className="mt-3 flex items-baseline gap-2"><span className="font-display text-3xl font-semibold tabular-nums">{p ? Math.round(p.internet.usual_ms) : at === id ? "..." : "-"}</span><span className="text-[0.75rem] text-dim">ms ping</span>{p && id !== "idle" && <span className="text-[0.8125rem] text-mute">+{Math.round(more)}</span>}</div>
                <p className="mt-1.5 text-[0.7812rem] text-mute">{p ? <>Slowest {Math.round(p.internet.worst_ms)} ms{p.router && `, router ${p.router.usual_ms < 1 ? "under 1" : Math.round(p.router.usual_ms)} ms`}{p.mbps !== null && `, ${Math.round(p.mbps)} Mbit/s`}</> : at === id ? "Measuring" : " "}</p>
              </div>
            );
          })}
        </div>
      )}
      {!at && verdicts(r).length > 0 && (
        <dl aria-label="While the line is full" className="mt-4 flex flex-wrap gap-x-8 gap-y-2 text-[0.875rem]">
          {verdicts(r).map((v) => <div key={v.what} className="flex gap-2"><dt className="text-mute">{v.what}</dt><dd className="font-semibold" style={{ color: v.color }}>{v.word}</dd></div>)}
        </dl>
      )}
      {tips.length > 0 && <ul className="mt-4 space-y-2 text-[0.875rem] leading-relaxed">{tips.map((t) => <li key={t}>{t}</li>)}</ul>}
    </section>
  );
}

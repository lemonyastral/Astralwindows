import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../lib/api";
import type { FpsRun, Listing, TweakInfo } from "../lib/types";

interface Props {
  tweaks: TweakInfo[];
  onListing: (l: Listing) => void;
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}
const WAIT = 15;
const LENGTH = 60;
/** Without, with, with, without: a game or a PC that slowly gets warmer then weighs the same on both sides. */
const ORDER = [false, true, true, false];
type Key = "average" | "low1";

/** The gain in percent, and how much two equal runs differed by themselves. */
function judge(runs: FpsRun[], key: Key) {
  const v = runs.map((r) => r.stats[key]);
  const off = (v[0] + v[3]) / 2, on = (v[1] + v[2]) / 2;
  const noise = Math.max((Math.abs(v[0] - v[3]) / off) * 100, (Math.abs(v[1] - v[2]) / on) * 100, 1);
  const gain = (on / off - 1) * 100;
  return { off, on, gain, noise, clear: Math.abs(gain) > noise };
}

/** Measures one tweak the fair way: four runs in the same place, with it off, on, on and off. */
export default function TweakTest({ tweaks, onListing, say, log }: Props) {
  const list = useMemo(() => tweaks.filter((t) => t.kind === "toggle" && t.implemented && t.requires === "none" && !t.risk && !t.unsupported_reason).sort((a, b) => Number(!!b.helps) - Number(!!a.helps) || Number(b.category === "Gaming") - Number(a.category === "Gaming") || a.title.localeCompare(b.title)), [tweaks]);
  const [id, setId] = useState("");
  const [runs, setRuns] = useState<FpsRun[]>([]);
  const [from, setFrom] = useState<number | null>(null);
  const [now, setNow] = useState(0);
  const [busy, setBusy] = useState(false);
  const [going, setGoing] = useState(false);
  /** How it was before the test. Put back when the test is left half done. */
  /** Grows when a test ends, so that a run that is still on its way out is forgotten. */
  const round = useRef(0);
  const was = useRef<{ id: string; on: boolean } | null>(null);
  const t = list.find((x) => x.id === id) ?? list[0];

  /** What the test has set. If it is something else, "Undo all" or another page has changed it. */
  const expected = useRef<boolean | null>(null);
  useEffect(() => {
    if (!going || expected.current === null || t.applied === expected.current) return;
    // Putting it back now would go against what the user just did.
    was.current = null;
    expected.current = null;
    round.current++;
    void api.fpsStop().catch(() => undefined);
    setRuns([]);
    setFrom(null);
    setBusy(false);
    setGoing(false);
    say({ kind: "info", text: `${t.title} was changed somewhere else, so the test ended.` });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [t?.applied]);

  useEffect(() => () => {
    const w = was.current;
    round.current++;
    if (!w) return;
    void api.fpsStop().catch(() => undefined);
    void api.setTweak(w.id, w.on).then(onListing).catch(() => undefined);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => {
    if (from === null) return;
    const i = setInterval(() => setNow(Date.now()), 250);
    return () => clearInterval(i);
  }, [from]);

  const passed = from === null ? 0 : (now - from) / 1000;
  const done = runs.length === ORDER.length;

  async function put(on: boolean) {
    expected.current = on;
    onListing(await api.setTweak(t.id, on));
  }
  async function next() {
    const mine = round.current;
    setBusy(true);
    try {
      if (!going) {
        was.current = { id: t.id, on: t.applied };
        setGoing(true);
      }
      await put(ORDER[runs.length]);
      if (mine !== round.current) return;
      setFrom(Date.now());
      setNow(Date.now());
      const [r] = await api.fpsMeasure(WAIT, LENGTH, false);
      if (mine !== round.current) return;
      if (runs.length && r.game !== runs[0].game) throw new Error(`This run saw ${r.game}, but the ones before were ${runs[0].game}. Do this run again in the same game.`);
      if (r.stats.seconds < LENGTH * 0.6) throw new Error("This run was too short. Do it again and stay in the game until the time is up.");
      const all = [...runs, r];
      setRuns(all);
      if (all.length === ORDER.length) {
        const a = judge(all, "average");
        log(`Tested ${t.title}: ${a.gain >= 0 ? "+" : ""}${a.gain.toFixed(1)}% average FPS, runs differ by ${a.noise.toFixed(1)}%`);
      }
    } catch (e) {
      if (mine === round.current) say({ kind: "error", text: (e as Error).message });
    } finally {
      if (mine === round.current) {
        setFrom(null);
        setBusy(false);
      }
    }
  }
  /** Ends the test, with the tweak as the user wants it or as it was. */
  async function end(on?: boolean) {
    const w = was.current;
    round.current++;
    setBusy(true);
    try {
      if (from !== null) await api.fpsStop();
      setFrom(null);
      expected.current = null;
      if (w) onListing(await api.setTweak(w.id, on ?? w.on));
      was.current = null;
      setRuns([]);
      setGoing(false);
      if (on !== undefined) say({ kind: "ok", text: `${t.title} is ${on ? "on" : "off"}.` });
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(false);
    }
  }

  if (!t) return <section className="card !rounded-[1.125rem] px-6 py-5 text-sm text-mute">The list of tweaks is not ready yet.</section>;
  const results = done ? ([["Average FPS", judge(runs, "average")], ["1% low", judge(runs, "low1")]] as const) : null;
  const clear = results?.filter((r) => r[1].clear) ?? [];
  const verdict = clear.length === 0 ? "No clear difference" : clear.every((r) => r[1].gain > 0) ? "It helped" : clear.every((r) => r[1].gain < 0) ? "It made things worse" : "It helped one thing and hurt another";
  return (
    <>
      <section className="card !rounded-[1.125rem] px-6 py-5">
        <h2 className="font-display text-[1.0625rem] font-semibold">Does a tweak help on your PC?</h2>
        <p className="mt-1 max-w-3xl text-sm leading-relaxed text-mute">You play the same place four times, {LENGTH} seconds each. Astral turns the tweak off, on, on and off in between, and compares. A training map or a replay is best, because every round has to be alike.</p>
        <div className="mt-4 flex flex-wrap items-end gap-3">
          <label className="flex min-w-64 flex-1 flex-col gap-1.5 text-[0.8125rem] text-mute">
            Tweak
            <select value={t.id} disabled={going} onChange={(e) => setId(e.target.value)} className="rounded-xl border border-white/15 bg-[#150e22] px-3.5 py-3 text-sm text-ink disabled:opacity-60">
              {list.map((x) => <option key={x.id} value={x.id}>{x.title}</option>)}
            </select>
          </label>
          {!going && <button className="btn-primary px-6 py-3 text-sm" disabled={busy} onClick={() => void next()}>Start the test</button>}
        </div>
        <p className="mt-3 text-[0.8125rem] text-dim">{t.sub}</p>
        {!going && <p className="mt-2 text-[0.7812rem] text-dim">Only tweaks that work at once are listed. For one that needs a restart, measure under In games before and after.</p>}
      </section>

      {going && (
        <section aria-label="Test" className="card !rounded-[1.125rem] px-6 py-5">
          <ol className="grid grid-cols-4 gap-3">
            {ORDER.map((on, i) => (
              <li key={i} className="rounded-xl border px-4 py-3" style={{ borderColor: i === runs.length ? "rgba(217,128,245,.6)" : "rgba(255,255,255,.1)", opacity: i > runs.length ? 0.55 : 1 }}>
                <div className="text-[0.75rem] text-dim">Run {i + 1}, {on ? "on" : "off"}</div>
                <div className="mt-1 font-display text-lg font-semibold tabular-nums">{runs[i] ? `${runs[i].stats.average.toFixed(1)} FPS` : i === runs.length && from !== null ? (passed < WAIT ? `In ${Math.ceil(WAIT - passed)}` : passed < WAIT + LENGTH ? `${Math.ceil(WAIT + LENGTH - passed)} s left` : "Reading") : "-"}</div>
              </li>
            ))}
          </ol>
          {results ? (
            <>
              <h3 className="mt-5 font-display text-2xl font-semibold" role="status">{verdict}</h3>
              <table className="mt-3 w-full text-left text-[0.875rem]">
                <thead className="text-dim"><tr><th className="py-2 font-normal"><span className="sr-only">What</span></th><th className="text-right font-normal">Off</th><th className="text-right font-normal">On</th><th className="text-right font-normal">Difference</th><th className="text-right font-normal">Equal runs differ by</th></tr></thead>
                <tbody>
                  {results.map(([name, r]) => (
                    <tr key={name} className="border-t border-white/[.06] tabular-nums">
                      <td className="py-2.5">{name}</td><td className="text-right">{r.off.toFixed(1)}</td><td className="text-right">{r.on.toFixed(1)}</td>
                      <td className="text-right font-semibold" style={{ color: !r.clear ? "var(--color-mute)" : r.gain > 0 ? "#8fe3b4" : "var(--color-amber)" }}>{r.gain >= 0 ? "+" : ""}{r.gain.toFixed(1)}%</td><td className="text-right text-mute">{r.noise.toFixed(1)}%</td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <p className="mt-3 text-[0.8125rem] leading-relaxed text-mute">{clear.length ? "The difference is bigger than the one between two equal runs, so it is probably real." : "The difference is no bigger than the one between two equal runs, so it can be chance. The tweak may still do other good, such as fewer things in the background."}</p>
              <div className="mt-4 flex flex-wrap gap-3">
                <button className="btn-primary px-6 py-3 text-sm" disabled={busy} onClick={() => void end(true)}>Keep it on</button>
                <button className="btn px-6 py-3 text-sm" disabled={busy} onClick={() => void end(false)}>Turn it off</button>
              </div>
            </>
          ) : (
            <div className="mt-5 flex flex-wrap items-center gap-3">
              {from === null && <button className="btn-primary px-6 py-3 text-sm" disabled={busy} onClick={() => void next()}>{runs.length ? `Start run ${runs.length + 1}` : "Try again"}</button>}
              <button className="btn px-6 py-3 text-sm" disabled={busy && from === null} onClick={() => void end()}>Stop the test</button>
              <p className="min-w-64 flex-1 text-[0.8438rem] text-mute" role="status">{from === null ? "Go to the same place in the game as before, and start the next run." : passed < WAIT ? "Go to your game now." : "Play. Do the same as in the other runs."}</p>
            </div>
          )}
        </section>
      )}
    </>
  );
}

import { useEffect, useState } from "react";
import { PageHeader } from "../components/PageHeader";
import { api } from "../lib/api";
import { formatBytes } from "../lib/format";
import type { Busy, Game } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}

export default function Games({ say, log }: Props) {
  const [busy, setBusy] = useState<Busy[] | null>(null);
  const [games, setGames] = useState<Game[] | null>(null);
  const [working, setWorking] = useState("");
  const [open, setOpen] = useState("");

  const look = () => api.busyPrograms().then(setBusy).catch((e) => { setBusy([]); say({ kind: "error", text: (e as Error).message }); });
  const read = () => api.gamesList().then(setGames).catch((e) => { setGames([]); say({ kind: "error", text: (e as Error).message }); });
  useEffect(() => {
    void look();
    void read();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function run(id: string, work: () => Promise<void>) {
    setWorking(id);
    try {
      await work();
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setWorking("");
    }
  }
  const close = (b: Busy) => run(b.name, async () => {
    const gone = await api.closeProgram(b.name);
    say(gone ? { kind: "ok", text: `${b.name} is closed.` } : { kind: "info", text: `${b.name} is still running. Close it by the clock on the taskbar, or it may be asking you to save.` });
    if (gone) log(`Closed ${b.name}`);
    await look();
  });
  const lower = (g: Game, on: boolean) => run(g.id, async () => {
    await api.gameLower(g.id, on);
    const text = on ? `${g.title} has low settings now.` : `${g.title} has its old settings back.`;
    say({ kind: "ok", text });
    log(text);
    await read();
  });

  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pb-12">
      <PageHeader title="Games" sub="Most esports games wait for the processor and the memory, not the graphics card. Here you free both." />

      <section aria-label="Taking power now" className="card !rounded-[1.125rem] px-6 py-5">
        <div className="flex items-center justify-between gap-3">
          <h2 className="font-display text-[1.0625rem] font-semibold">Taking processor and memory now</h2>
          <button className="btn px-4 py-2 text-[0.8125rem]" disabled={working !== ""} onClick={() => { setBusy(null); void look(); }}>Look again</button>
        </div>
        <p className="mt-1 text-sm text-mute">Close what you do not need while you play. Game Mode on Home holds back the ones marked "Gives way".</p>
        {busy === null ? <p className="mt-4 text-sm text-dim">Measuring</p> : busy.length === 0 ? <p className="mt-4 text-sm">Nothing takes much right now.</p> : (
          <div className="mt-3 divide-y divide-white/[.06]">
            {busy.map((b) => (
              <div key={b.name} className="flex items-center gap-4 py-2.5 text-[0.875rem]">
                <span className="min-w-0 flex-1 break-all"><span className="font-medium">{b.name}</span>{b.waits && <span className="ml-3 text-[0.75rem] text-mute">Gives way</span>}</span>
                <span className="w-14 text-right tabular-nums text-mute">{b.cpu.toFixed(1)}%</span>
                <span className="w-20 text-right tabular-nums text-mute">{formatBytes(b.bytes)}</span>
                <button className="btn px-4 py-2 text-[0.8125rem] disabled:opacity-40" aria-label={`Close ${b.name}`} disabled={working !== ""} onClick={() => void close(b)}>{working === b.name ? "Closing" : "Close"}</button>
              </div>
            ))}
          </div>
        )}
      </section>

      <section aria-label="Settings in your games" className="flex flex-col gap-3">
        <div>
          <h2 className="font-display text-[1.0625rem] font-semibold">Settings in your games</h2>
          <p className="mt-1 text-sm text-mute">Lowers the graphics in the game's own settings file. Resolution stays. Your old settings are saved first.</p>
        </div>
        {games === null ? <div className="card !rounded-[1.125rem] px-6 py-6 text-sm text-dim">Looking for games</div> : games.length === 0 ? (
          <div className="card !rounded-[1.125rem] px-6 py-6 text-sm text-mute">No game was found. Counter-Strike 2, Valorant, Fortnite, PUBG, Marvel Rivals and most games made with Unreal Engine show here after you have started them once.</div>
        ) : games.map((g) => (
          <div key={g.id} className="card !rounded-[1.125rem] px-6 py-4">
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div className="min-w-0 flex-1 basis-52">
                <h3 className="text-[0.9375rem] font-semibold break-words">{g.title}{g.on && <span className="ml-3 text-[0.8125rem] font-medium text-[#8fe3b4]">Low</span>}</h3>
                <p className="mt-0.5 text-[0.8125rem] text-mute">{g.on ? "Lowered by Astral" : g.changes.length === 0 ? "Already low" : `${g.changes.length} settings can go down, ${g.changes.filter((c) => c.cpu).length} of them help the processor`}</p>
              </div>
              <div className="flex gap-2">
                {!g.on && g.changes.length > 0 && <button className="btn px-4 py-2.5 text-[0.8125rem]" aria-expanded={open === g.id} onClick={() => setOpen(open === g.id ? "" : g.id)}>{open === g.id ? "Hide settings" : "Show settings"}</button>}
                {g.on ? <button className="btn px-5 py-2.5 text-[0.8125rem]" disabled={working !== ""} onClick={() => void lower(g, false)}>Undo</button>
                  : g.changes.length > 0 && <button className="btn-primary px-5 py-2.5 text-[0.8125rem]" disabled={working !== ""} onClick={() => void lower(g, true)}>Set to low</button>}
              </div>
            </div>
            {g.title.startsWith("Valorant") && <p className="mt-2 text-[0.8125rem] text-mute">Also turn on Multithreaded Rendering in the game, under Video, Graphics Quality. Riot can put back settings that it keeps for your account.</p>}
            {open === g.id && !g.on && (
              <dl className="mt-4 grid gap-x-8 border-t border-white/[.06] pt-3 text-[0.8125rem] lg:grid-cols-2">
                {g.changes.map((c) => (
                  <div key={c.name} className="flex justify-between gap-4 py-1.5">
                    <dt className="text-mute">{c.name}{c.cpu && <span className="ml-2 text-[0.75rem] text-accent">processor</span>}</dt>
                    <dd className="font-mono text-[0.75rem]">{c.now} to {c.low}</dd>
                  </div>
                ))}
              </dl>
            )}
          </div>
        ))}
      </section>
    </div>
  );
}

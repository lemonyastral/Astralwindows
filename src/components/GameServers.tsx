import { useState } from "react";
import { api } from "../lib/api";
import type { GameServers as Found, ServerPlace } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}
const color = (ms: number) => (ms < 40 ? "#8fe3b4" : ms < 80 ? "var(--color-amber)" : "#ff9d8a");

function List({ title, sub, places }: { title: string; sub: string; places: ServerPlace[] }) {
  const [all, setAll] = useState(false);
  const top = Math.max(60, ...places.slice(0, all ? undefined : 8).map((p) => p.ping.usual_ms));
  return (
    <div className="min-w-0">
      <h3 className="text-[0.9375rem] font-medium">{title}</h3>
      <p className="mt-0.5 text-[0.7812rem] leading-relaxed text-dim">{sub}</p>
      <ol className="mt-3 space-y-2.5">
        {(all ? places : places.slice(0, 8)).map((p) => (
          <li key={p.name}>
            <div className="flex items-baseline justify-between gap-3 text-[0.8438rem]">
              <span className="min-w-0 break-words">{p.name}</span>
              <span className="shrink-0 tabular-nums"><span className="font-semibold">{p.ping.usual_ms < 1 ? "<1" : Math.round(p.ping.usual_ms)}</span> <span className="text-[0.75rem] text-dim">ms{p.ping.lost > 0 && `, ${p.ping.lost} of ${p.ping.sent} lost`}</span></span>
            </div>
            <div className="mt-1 h-1 rounded-full bg-white/[.07]"><div className="h-full rounded-full" style={{ width: `${Math.max(1, (p.ping.usual_ms / top) * 100)}%`, background: color(p.ping.usual_ms) }} /></div>
          </li>
        ))}
      </ol>
      {places.length > 8 && <button className="btn mt-3 px-4 py-2 text-[0.8125rem]" aria-expanded={all} onClick={() => setAll(!all)}>{all ? "Show the nearest" : `Show all ${places.length}`}</button>}
    </div>
  );
}

/** Ping to the places where games have their servers. */
export default function GameServers({ say, log }: Props) {
  const [found, setFound] = useState<Found | null>(null);
  const [busy, setBusy] = useState(false);
  async function look() {
    setBusy(true);
    try {
      const f = await api.gameServers();
      setFound(f);
      const near = f.cs2[0] ?? f.cities[0];
      log(`Nearest game server: ${near.name}, ${Math.round(near.ping.usual_ms)} ms`);
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(false);
    }
  }
  return (
    <section aria-label="Game servers" className="card !rounded-[1.125rem] px-6 py-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="min-w-0 flex-1 basis-72">
          <h2 className="font-display text-[1.0625rem] font-semibold">Ping to game servers</h2>
          <p className="mt-1 max-w-3xl text-[0.8438rem] leading-relaxed text-mute">See which region to pick in a game. Distance decides most of it, so no tweak can go below these numbers.</p>
        </div>
        <button className="btn-primary px-6 py-3 text-sm" disabled={busy} onClick={() => void look()}>{busy ? "Asking the servers" : found ? "Ping again" : "Ping servers"}</button>
      </div>
      {found && (
        <div className="mt-5 grid gap-x-10 gap-y-6" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(17rem, 1fr))" }}>
          {found.cs2.length > 0 && <List title="Counter-Strike 2" sub="Valve's own servers, from Valve's list" places={found.cs2} />}
          {found.cities.length > 0 && <List title="Cities where most games have servers" sub="Measured at Amazon's data centres there. A game's own server in the same city is usually within a few ms." places={found.cities} />}
        </div>
      )}
      {found?.note && <p className="mt-4 text-[0.8125rem] text-mute">{found.note}</p>}
    </section>
  );
}

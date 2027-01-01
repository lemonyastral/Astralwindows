import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { loadProfiles, saveProfiles } from "../lib/profiles";
import type { Busy, Game, GameProfile } from "../lib/types";
import Toggle from "./Toggle";

interface Props {
  games: Game[] | null;
  busy: Busy[] | null;
  /** Whether Game Mode is on right now. */
  on: boolean;
  onStart: (p: GameProfile) => Promise<void>;
  onStop: () => Promise<void>;
}
const COMMON = ["Counter-Strike 2", "Valorant", "Fortnite", "Apex Legends", "Marvel Rivals", "PUBG", "Overwatch 2", "League of Legends", "Rocket League", "Rainbow Six Siege", "Call of Duty", "Roblox", "Minecraft"];
const PARTS = [
  ["power", "Fastest power plan", "The processor keeps its speed. Uses more power."],
  ["services", "Pause background services", "Search, updates and maps wait until you stop."],
  ["background", "Background programs give way", "Browsers, launchers and sync programs get less of the processor."],
  ["memory", "Free memory first", "Takes back what programs hold but do not use."],
] as const;

/** Game Mode with its own choices for each game. */
export default function Profiles({ games, busy, on, onStart, onStop }: Props) {
  const [list, setList] = useState<GameProfile[]>(loadProfiles);
  const [open, setOpen] = useState("");
  const [name, setName] = useState("");
  const [working, setWorking] = useState("");
  useEffect(() => saveProfiles(list), [list]);

  const known = [...new Set([...(games ?? []).map((g) => g.title), ...COMMON])].filter((t) => !list.some((p) => p.title.toLowerCase() === t.toLowerCase()));
  const change = (id: string, part: Partial<GameProfile>) => setList((l) => l.map((p) => (p.id === id ? { ...p, ...part } : p)));
  function add() {
    const title = name.trim().slice(0, 60);
    if (!title) return;
    const there = list.find((p) => p.title.toLowerCase() === title.toLowerCase());
    const id = there?.id ?? `p${Date.now()}`;
    if (!there) setList((l) => [...l, { id, title, power: true, services: true, background: true, memory: false, close: [] }]);
    setOpen(id);
    setName("");
  }
  async function run(id: string, work: () => Promise<void>) {
    setWorking(id);
    try {
      await work();
    } finally {
      setWorking("");
    }
  }
  const sum = (p: GameProfile) => [...PARTS.filter(([k]) => p[k]).map(([, t]) => t.toLowerCase()), ...(p.close.length ? [`closes ${p.close.join(", ")}`] : [])].join(", ");
  return (
    <section aria-label="Profiles" className="flex flex-col gap-3">
      <div>
        <h2 className="font-display text-[1.0625rem] font-semibold">A profile for each game</h2>
        <p className="mt-1 max-w-3xl text-sm text-mute">Choose what Game Mode does for each game. Press Start here instead of on Home, and then open the game. Stop puts everything back.</p>
      </div>
      {list.map((p) => (
        <div key={p.id} className="card !rounded-[1.125rem] px-6 py-4">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="min-w-0 flex-1 basis-52">
              <h3 className="text-[0.9375rem] font-semibold break-words">{p.title}</h3>
              <p className="mt-0.5 text-[0.8125rem] break-words text-mute first-letter:uppercase">{sum(p) || "Nothing is chosen"}</p>
            </div>
            <div className="flex gap-2">
              <button className="btn px-4 py-2.5 text-[0.8125rem]" aria-expanded={open === p.id} onClick={() => setOpen(open === p.id ? "" : p.id)}>{open === p.id ? "Done" : "Change"}</button>
              {on ? <button className="btn px-5 py-2.5 text-[0.8125rem]" disabled={working !== ""} onClick={() => void run(p.id, onStop)}>Stop Game Mode</button>
                : <button className="btn-primary px-5 py-2.5 text-[0.8125rem]" aria-label={`Start for ${p.title}`} disabled={working !== "" || !sum(p)} onClick={() => void run(p.id, () => onStart(p))}>Start</button>}
            </div>
          </div>
          {open === p.id && (
            <div className="mt-4 border-t border-white/[.06] pt-2">
              {PARTS.map(([k, title, sub]) => (
                <div key={k} className="flex items-center justify-between gap-4 py-2.5">
                  <div><div className="text-[0.875rem]">{title}</div><div className="text-[0.75rem] text-dim">{sub}</div></div>
                  <Toggle on={p[k]} label={`${title}, ${p.title}`} onChange={(v) => change(p.id, { [k]: v })} />
                </div>
              ))}
              <Close chosen={p.close} busy={busy} onChange={(close) => change(p.id, { close })} />
              <button className="btn mt-3 px-4 py-2 text-[0.8125rem]" onClick={() => setList((l) => l.filter((x) => x.id !== p.id))}>Remove this profile</button>
            </div>
          )}
        </div>
      ))}
      <form className="card flex flex-wrap items-end gap-3 !rounded-[1.125rem] px-6 py-4" onSubmit={(e) => { e.preventDefault(); add(); }}>
        <label className="flex min-w-56 flex-1 flex-col gap-1.5 text-[0.8125rem] text-mute">
          Add a game
          <input list="astral-games" value={name} maxLength={60} onChange={(e) => setName(e.target.value)} placeholder="Name of the game" className="rounded-xl border border-white/15 bg-[#150e22] px-3.5 py-3 text-sm text-ink placeholder:text-dim" />
          <datalist id="astral-games">{known.map((t) => <option key={t} value={t} />)}</datalist>
        </label>
        <button className="btn px-6 py-3 text-sm" disabled={!name.trim()}>Add</button>
      </form>
    </section>
  );
}

/** Which programs to close first. Only ones that are running now can be picked, so that no name is misspelled. */
function Close({ chosen, busy, onChange }: { chosen: string[]; busy: Busy[] | null; onChange: (c: string[]) => void }) {
  const names = [...new Set([...chosen, ...(busy ?? []).map((b) => b.name)])];
  return (
    <fieldset className="mt-2">
      <legend className="text-[0.875rem]">Close these programs first</legend>
      <p className="text-[0.75rem] text-dim">They are asked to close, so they can save. Stop does not open them again.</p>
      <div className="mt-2.5 flex flex-wrap gap-2">
        {names.length === 0 && <span className="text-[0.8125rem] text-mute">{busy === null ? "Looking at what is running" : "Open the program you want to close, and press Look again above."}</span>}
        {names.map((n) => {
          const is = chosen.includes(n);
          return <button key={n} type="button" aria-pressed={is} onClick={() => onChange(is ? chosen.filter((c) => c !== n) : [...chosen, n])} className="rounded-lg border px-3 py-1.5 text-[0.8125rem]" style={{ borderColor: is ? "rgba(217,128,245,.6)" : "rgba(255,255,255,.14)", background: is ? "rgba(217,128,245,.14)" : "transparent", color: is ? "#efe6ff" : "var(--color-mute)" }}>{n}</button>;
        })}
      </div>
    </fieldset>
  );
}

/** Gets the PC ready the way a profile says, before Game Mode starts. Tells what could not be closed. */
export async function prepare(p: GameProfile): Promise<string[]> {
  const open: string[] = [];
  for (const n of p.close) if (!(await api.closeProgram(n).catch(() => false))) open.push(n);
  if (p.memory) await api.freeMemory().catch(() => undefined);
  return open;
}

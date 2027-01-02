import { useEffect, useRef, useState } from "react";
import BiosGuide from "../components/BiosGuide";
import { PageHeader } from "../components/PageHeader";
import Tabs from "../components/Tabs";
import { api } from "../lib/api";
import type { DelayReport, DriverItem, DriversFound } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}
const TABS = [["new", "Newest drivers"], ["delay", "Delay test"], ["bios", "BIOS and memory"]] as const;

export default function Drivers(props: Props) {
  const [tab, setTab] = useState<"new" | "delay" | "bios">("new");
  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pb-12">
      <PageHeader title={tab === "bios" ? "BIOS and memory" : "Drivers"} sub={tab === "new" ? "Looks on the makers' own pages for what fits your PC." : tab === "delay" ? "Finds the driver that makes games stutter or the sound crackle." : "The settings that Windows cannot reach, for exactly your parts."}>
        <Tabs label="Drivers" tabs={TABS} tab={tab} onTab={setTab} />
      </PageHeader>
      {tab === "new" ? <Newest {...props} /> : tab === "delay" ? <Delay {...props} /> : <BiosGuide say={props.say} />}
    </div>
  );
}

const STATE: Record<DriverItem["state"], { text: string; color: string }> = {
  new: { text: "Newer one available", color: "var(--color-accent)" },
  ok: { text: "You have the newest", color: "#8fe3b4" },
  compare: { text: "Compare yourself", color: "var(--color-amber)" },
  missing: { text: "Driver missing", color: "#ff9d8a" },
  page: { text: "See the maker's page", color: "var(--color-mute)" },
};
/** The last answer, so that changing page does not ask every maker again. */
let last: DriversFound | null = null;

function Newest({ say, log }: Props) {
  const [found, setFound] = useState<DriversFound | null>(last);
  const [busy, setBusy] = useState(false);

  async function look() {
    setBusy(true);
    try {
      last = await api.driversLook();
      setFound(last);
      const n = last.items.filter((i) => i.state === "new" || i.state === "missing").length;
      log(n ? `${n} newer ${n === 1 ? "driver" : "drivers"} found` : "Looked for newer drivers");
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(false);
    }
  }
  const open = (url: string, text?: string) => api.openMaker(url).then(() => text && say({ kind: "info", text })).catch((e) => say({ kind: "error", text: (e as Error).message }));
  const groups = [...new Set(found?.items.map((i) => i.group))];
  return (
    <>
      <section className="card flex flex-wrap items-center justify-between gap-5 !rounded-[1.125rem] px-6 py-5">
        <div className="min-w-0 flex-1 basis-72">
          <h2 className="font-display text-[1.0625rem] font-semibold" role="status">{busy ? "Asking the makers" : found ? found.board || "Your PC" : "Look for newer drivers"}</h2>
          <p className="mt-1 max-w-3xl text-sm leading-relaxed text-mute">{busy ? "This takes up to half a minute." : "Graphics from NVIDIA, AMD or Intel, chipset from AMD or Intel, and sound, network and Bluetooth from your motherboard's maker. Astral installs nothing by itself. You get the file or the page from the maker."}</p>
        </div>
        <button className="btn-primary px-6 py-3 text-sm" disabled={busy} onClick={() => void look()}>{busy ? "Looking" : found ? "Look again" : "Look for drivers"}</button>
      </section>
      {groups.map((g) => (
        <section key={g} aria-label={g} className="flex flex-col gap-3">
          <h2 className="font-display text-[1.0625rem] font-semibold">{g}</h2>
          {found!.items.filter((i) => i.group === g).map((i) => {
            const s = !i.installed && i.newest ? { text: "Not installed here", color: "var(--color-mute)" } : STATE[i.state] ?? STATE.page;
            return (
              <div key={i.id} className="card !rounded-[1.125rem] px-6 py-5">
                <div className="flex flex-wrap items-start justify-between gap-4">
                  <div className="min-w-0 flex-1 basis-64">
                    <h3 className="text-[0.9375rem] font-semibold break-words">{i.part || i.title}</h3>
                    <p className="mt-0.5 text-[0.8125rem] text-mute">{i.title}, from {i.maker}</p>
                    <p className="mt-2 text-[0.8125rem] font-semibold" style={{ color: s.color }}>{s.text}</p>
                  </div>
                  <div className="flex gap-2">
                    {i.file && i.state !== "ok" && <button className={`${i.state === "new" ? "btn-primary" : "btn"} px-5 py-2.5 text-[0.8125rem]`} onClick={() => void open(i.file!, "Your browser downloads it from the maker. Open the file when it is ready.")}>Download</button>}
                    <button className={`${(i.state === "new" && !i.file) || i.state === "missing" ? "btn-primary" : "btn"} px-5 py-2.5 text-[0.8125rem]`} onClick={() => void open(i.page)}>Open page</button>
                  </div>
                </div>
                {(i.installed || i.newest) && (
                  <dl className="mt-4 grid gap-x-8 gap-y-3 border-t border-white/[.06] pt-4 sm:grid-cols-2">
                    <div><dt className="text-[0.75rem] text-dim">On this PC</dt><dd className="mt-0.5 text-[0.9375rem] tabular-nums">{i.installed ?? "Not installed"}{i.installed_date && <span className="ml-2 text-[0.8125rem] text-mute">from {i.installed_date}</span>}</dd></div>
                    <div><dt className="text-[0.75rem] text-dim">Newest at {i.maker}</dt><dd className="mt-0.5 text-[0.9375rem] tabular-nums">{i.newest ?? "Not told"}{i.released && <span className="ml-2 text-[0.8125rem] text-mute">from {i.released}</span>}</dd></div>
                  </dl>
                )}
                {i.note && <p className="mt-3 text-[0.8125rem] leading-relaxed text-mute">{i.note}</p>}
              </div>
            );
          })}
        </section>
      ))}
      {found && found.items.length === 0 && <section className="card !rounded-[1.125rem] px-6 py-5 text-sm text-mute">Astral does not know the makers of the parts in this PC.</section>}
      {found && <p className="text-[0.7812rem] leading-relaxed text-dim">Create a restore point on Home before you change a graphics or chipset driver. A driver that works well does not have to be changed: go for a newer one when a new game needs it, or when something is wrong.</p>}
    </>
  );
}

const LENGTHS = [30, 60, 120];
const ms = (us: number) => (us >= 1000 ? `${(us / 1000).toFixed(2)} ms` : `${Math.round(us)} µs`);

function Delay({ say, log }: Props) {
  const [length, setLength] = useState(30);
  const [from, setFrom] = useState<number | null>(null);
  const [now, setNow] = useState(0);
  const [r, setR] = useState<DelayReport | null>(null);
  const gone = useRef(false);
  useEffect(() => {
    gone.current = false;
    return () => { gone.current = true; void api.fpsStop().catch(() => undefined); };
  }, []);
  useEffect(() => {
    if (from === null) return;
    const t = setInterval(() => setNow(Date.now()), 250);
    return () => clearInterval(t);
  }, [from]);

  async function run() {
    setFrom(Date.now());
    setNow(Date.now());
    try {
      const d = await api.driverDelay(length);
      if (gone.current) return;
      setR(d);
      if (d.drivers[0]) log(`Delay test: ${d.drivers[0].file} held the processor for ${ms(d.drivers[0].worst_us)} at most`);
    } catch (e) {
      if (!gone.current) say({ kind: "error", text: (e as Error).message });
    } finally {
      setFrom(null);
    }
  }
  const left = from === null ? 0 : Math.max(0, Math.ceil(length - (now - from) / 1000));
  const blame = r?.drivers.filter((d) => d.level !== "good") ?? [];
  const top = Math.max(1000, ...(r?.drivers.map((d) => d.worst_us) ?? []));
  return (
    <>
      <section className="card flex flex-wrap items-center justify-between gap-5 !rounded-[1.125rem] px-6 py-5">
        <div className="min-w-0 flex-1 basis-72">
          <h2 className="font-display text-[1.0625rem] font-semibold" role="status">{from === null ? "Time every driver" : left > 0 ? `Measuring, ${left} seconds left` : "Working out the result"}</h2>
          <p className="mt-1 max-w-3xl text-sm leading-relaxed text-mute">While a driver handles its hardware, a game on the same core has to wait. Start this and play, or do what usually makes the sound crackle. Astral only listens to Windows and installs nothing.</p>
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <div role="radiogroup" aria-label="How long" className="flex rounded-xl border border-white/10 p-1">
            {LENGTHS.map((l) => <button key={l} role="radio" aria-checked={length === l} disabled={from !== null} onClick={() => setLength(l)} className="rounded-lg px-3 py-1.5 text-[0.8125rem]" style={{ background: length === l ? "rgba(185,156,248,.18)" : "transparent", color: length === l ? "#efe6ff" : "var(--color-mute)" }}>{l} s</button>)}
          </div>
          {from === null ? <button className="btn-primary px-6 py-3 text-sm" onClick={() => void run()}>Start</button> : <button className="btn px-6 py-3 text-sm" onClick={() => void api.fpsStop()}>Stop</button>}
        </div>
      </section>
      {r && from === null && (
        <section aria-label="Result" className="card !rounded-[1.125rem] px-6 py-5">
          <h2 className="font-display text-[1.0625rem] font-semibold">{blame.length === 0 ? "No driver is in the way" : blame[0].level === "bad" ? `${blame[0].what} is in the way` : `${blame[0].what} is a little slow`}</h2>
          <p className="mt-1 text-sm leading-relaxed text-mute">{blame.length === 0 ? "No driver held the processor for more than half a millisecond. If a game stutters, it is something else." : blame[0].tip ?? "This is a part of Windows itself. Something else usually works through it, so look at the next ones in the list."}</p>
          <div className="mt-4 divide-y divide-white/[.06] border-t border-white/[.06]">
            {r.drivers.slice(0, 12).map((d) => (
              <div key={d.file} className="py-3">
                <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 text-[0.875rem]">
                  <span className="min-w-0 break-words"><span className="font-medium">{d.what}</span><span className="ml-2 text-[0.75rem] text-dim">{d.file}</span></span>
                  <span className="tabular-nums"><span className="font-semibold">{ms(d.worst_us)}</span><span className="ml-3 text-[0.75rem] text-dim">mean {ms(d.average_us)}, {Math.round(d.per_second).toLocaleString("en")} times a second</span></span>
                </div>
                <div className="mt-2 h-1.5 rounded-full bg-white/[.07]"><div className="h-full rounded-full" style={{ width: `${Math.max(0.6, (d.worst_us / top) * 100)}%`, background: d.level === "bad" ? "#ff9d8a" : d.level === "high" ? "var(--color-amber)" : "#b99cf8" }} /></div>
                {d.level !== "good" && d !== blame[0] && d.tip && <p className="mt-2 text-[0.8125rem] leading-relaxed text-mute">{d.tip}</p>}
              </div>
            ))}
          </div>
          <p className="mt-3 text-[0.7812rem] leading-relaxed text-dim">The number is the longest single time. Over 0.5 ms can be felt, over 1 ms often is. One long time in a minute can be chance, so measure twice.</p>
        </section>
      )}
    </>
  );
}

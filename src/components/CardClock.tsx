import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { Boost, CardClock as Clock } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}
const NONE: Boost = { core: 0, memory: 0 };

/** A little higher clocks, first on trial and then kept. */
export default function CardClock({ say, log }: Props) {
  const [clock, setClock] = useState<Clock | null>(null);
  const [want, setWant] = useState<Boost>(NONE);
  const [sure, setSure] = useState(false);
  const [busy, setBusy] = useState(false);
  const read = async () => {
    const c = await api.gpuClock();
    setClock(c);
    setWant(c.cards[0]?.now ?? NONE);
  };
  useEffect(() => { read().catch(() => undefined); }, []);

  async function run(work: () => Promise<void>, text: string) {
    setBusy(true);
    try {
      await work();
      log(text);
      say({ kind: "ok", text });
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      await read().catch(() => undefined);
      setSure(false);
      setBusy(false);
    }
  }
  if (!clock) return null;
  const card = clock.cards[0];
  if (!card)
    return (
      <section aria-label="Clock speed" className="card !rounded-[1.125rem] px-6 py-5 opacity-60">
        <h2 className="font-display text-[1.0625rem] font-semibold">Higher clock speed</h2>
        <p className="mt-1 text-sm text-mute">Not on this PC. It needs an NVIDIA card whose driver allows it, and a driver from 2024 or newer.</p>
      </section>
    );
  const on = card.now.core > 0 || card.now.memory > 0;
  const same = want.core === card.now.core && want.memory === card.now.memory;
  const trial = on && clock.saved !== null && !clock.saved.kept;
  const set = (b: Boost, text: string) => run(() => api.gpuClockTry(card.index, b.core, b.memory), text);
  return (
    <section aria-label="Clock speed" className="card !rounded-[1.125rem] px-6 py-5">
      <h2 className="font-display text-[1.0625rem] font-semibold">Higher clock speed{on && <span className="ml-3 text-[0.8125rem] font-medium" style={{ color: trial ? "var(--color-amber)" : "#8fe3b4" }}>{trial ? "On trial" : "On"}</span>}</h2>
      <p className="mt-1 max-w-4xl text-sm leading-relaxed text-mute">For {card.name}. Helps when the graphics card is what holds the game back, usually by a few percent. The voltage is never changed. Go up in small steps and play between them.</p>
      <div className="mt-4 grid gap-x-10 gap-y-4 md:grid-cols-2">
        {([["core", "Core", 15], ["memory", "Memory", 50]] as const).map(([k, label, step]) => (
          <label key={k} className="block text-[0.8438rem]">
            <span className="flex justify-between"><span>{label}</span><span className="tabular-nums">+{want[k]} MHz</span></span>
            <input type="range" min={0} max={Math.floor(card.most[k] / step) * step} step={step} value={want[k]} disabled={busy || card.most[k] < step} onChange={(e) => setWant({ ...want, [k]: Number(e.target.value) })} className="mt-2 w-full accent-[#b99cf8]" />
          </label>
        ))}
      </div>
      {trial ? (
        <p className="mt-4 text-[0.8438rem] leading-relaxed">On trial. Play the heaviest game you have for an hour. If nothing flickers, freezes or crashes, keep it. A restart also takes it away.</p>
      ) : !same && (want.core > 0 || want.memory > 0) ? (
        <label className="mt-4 flex cursor-pointer items-start gap-3 text-[0.8438rem] leading-relaxed">
          <input type="checkbox" className="mt-0.5 h-[1.125rem] w-[1.125rem] shrink-0 accent-[#b99cf8]" checked={sure} onChange={(e) => setSure(e.target.checked)} />
          <span>I know that too much makes games or the whole PC crash, and that memory can get slower without crashing. Astral takes it away by itself after a crash.</span>
        </label>
      ) : null}
      <div className="mt-4 flex flex-wrap gap-2">
        {trial && same && <button className="btn-primary px-5 py-2.5 text-[0.8125rem]" disabled={busy} onClick={() => void run(() => api.gpuClockKeep(), "Your clocks are kept. Astral sets them again when it opens after a restart.")}>Keep it</button>}
        {!same && (want.core > 0 || want.memory > 0) && <button className="btn-primary px-5 py-2.5 text-[0.8125rem]" disabled={busy || (!trial && !sure)} onClick={() => void set(want, `Trying core +${want.core} and memory +${want.memory} MHz.`)}>Try it</button>}
        {(on || clock.saved) && <button className="btn px-5 py-2.5 text-[0.8125rem]" disabled={busy} onClick={() => void set(NONE, "The graphics card has its normal clocks.")}>Normal clocks</button>}
      </div>
    </section>
  );
}

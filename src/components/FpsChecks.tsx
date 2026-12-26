import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import type { Display, HardwareInfo, TweakInfo } from "../lib/types";
import Icon from "./Icon";

interface Props {
  hw: HardwareInfo | null;
  tweaks: TweakInfo[];
  onShow: (title: string) => void;
  onError: (text: string) => void;
}

interface Tip {
  id: string;
  title: string;
  text: string;
  action?: { label: string; run: () => Promise<void> | void };
}

const SECONDS = 12;

/** Things on this PC that tests have shown to cost frames. Only shown when they are really there. */
export default function FpsChecks({ hw, tweaks, onShow, onError }: Props) {
  const [displays, setDisplays] = useState<Display[]>([]);
  const [trying, setTrying] = useState<{ id: string; left: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const pending = useRef<string | null>(null);

  const read = () => api.displays().then(setDisplays).catch(() => {});
  useEffect(() => {
    void read();
    // Leaving the page while a refresh rate is on trial must never leave a black screen behind.
    return () => {
      if (pending.current) void api.displayReset(pending.current);
    };
  }, []);

  async function giveUp(id: string) {
    pending.current = null;
    setTrying(null);
    await api.displayReset(id).catch(() => {});
    await read();
  }

  useEffect(() => {
    if (!trying) return;
    const t = window.setTimeout(() => (trying.left <= 1 ? void giveUp(trying.id) : setTrying({ ...trying, left: trying.left - 1 })), 1000);
    return () => window.clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [trying]);

  async function attempt(work: () => Promise<void>) {
    setBusy(true);
    try {
      await work();
    } catch (e) {
      onError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }

  const tips: Tip[] = [];
  for (const d of displays) {
    if (d.max_hz - d.hz < 5 || trying?.id === d.id) continue;
    tips.push({
      id: `hz-${d.id}`,
      title: `${d.name && !/pnp/i.test(d.name) ? d.name : "Your screen"} runs at ${d.hz} Hz but can do ${d.max_hz} Hz`,
      text: "You only see as many frames as the screen shows.",
      action: {
        label: `Try ${d.max_hz} Hz`,
        run: async () => {
          await api.displayTry(d.id);
          pending.current = d.id;
          setTrying({ id: d.id, left: SECONDS });
        },
      },
    });
  }
  if (hw?.ram.modules === 1 && !hw.ram.kind.startsWith("LP"))
    tips.push({ id: "ram", title: "Only one memory stick", text: "Two matching sticks give clearly better 1% lows in tests. This is the one thing here that has to be bought." });
  if (hw?.ram.rated_mts && hw.ram.speed_mts && hw.ram.rated_mts - hw.ram.speed_mts >= 200)
    tips.push({ id: "ram-speed", title: `Your memory is sold as ${hw.ram.rated_mts} MT/s but runs at ${hw.ram.speed_mts}`, text: "Turn on EXPO or XMP in the BIOS. It gave clearly better 1% lows in many games in tests. If the PC becomes unstable, turn it off again." });
  if (hw?.slow_windows)
    tips.push({ id: "ryzen", title: "Windows is too old for your Ryzen", text: "A Windows 11 update from August 2024 made newer Ryzen processors about 10% faster in games in tests. Install the latest updates in Settings, Windows Update." });
  if (hw?.small_bar)
    tips.push({ id: "bar", title: "Resizable BAR is off", text: `${hw.small_bar.replace("NVIDIA ", "")} can use it. Turn on Above 4G Decoding and Resizable BAR in the BIOS. In tests it gave a few percent on average, and much more in some games.` });
  const plan = tweaks.find((t) => t.id === "ultimate-power-plan");
  if (hw?.two_die_x3d && plan?.applied)
    tips.push({ id: "x3d", title: "The power plan is wrong for your processor", text: "Only half of its cores have the extra game cache. The Balanced plan lets AMD keep games on them, Ultimate Performance can stop that.", action: { label: "Show", run: () => onShow(plan.title) } });
  const gameMode = tweaks.find((t) => t.id === "windows-game-mode");
  if (gameMode?.selected === "off") tips.push({ id: "game-mode", title: "Windows Game Mode is off", text: "Tests show better 1% lows with it on, most of all with a browser or Discord open.", action: { label: "Show", run: () => onShow(gameMode.title) } });
  const integrity = tweaks.find((t) => t.id === "memory-integrity");
  if (hw?.memory_integrity && integrity && !integrity.applied)
    tips.push({ id: "integrity", title: "Memory Integrity is on", text: "Turning it off gave a few percent better 1% lows in tests, but protects Windows less. Some anti-cheat needs it on.", action: { label: "Show", run: () => onShow(integrity.title) } });

  if (tips.length === 0 && !trying) return null;
  return (
    <section aria-label="Found on this PC" className="card px-5 py-4">
      <h2 className="text-[0.9375rem] font-semibold">Found on this PC</h2>
      <p className="mt-0.5 text-[0.7812rem] text-dim">Things that affect games, found by looking at your hardware and settings.</p>
      {trying && (
        <div role="alert" className="mt-3 flex flex-wrap items-center gap-3 rounded-xl border border-accent/40 px-4 py-3 text-[0.8125rem]">
          <span className="flex-1">Does the picture look right? The old refresh rate comes back in {trying.left} s.</span>
          <button className="btn-primary px-4 py-2" onClick={() => attempt(async () => { const id = trying.id; pending.current = null; setTrying(null); await api.displayKeep(id); await read(); })}>Keep it</button>
          <button className="btn px-4 py-2" onClick={() => void giveUp(trying.id)}>Go back</button>
        </div>
      )}
      <ul className="mt-2">
        {tips.map((t) => (
          <li key={t.id} className="flex items-center gap-3.5 border-t border-white/[.06] py-3 first:border-0">
            <Icon name="bolt" size={18} color="var(--color-gold)" />
            <div className="min-w-0 flex-1">
              <div className="text-[0.8438rem] font-semibold">{t.title}</div>
              <div className="mt-0.5 text-[0.75rem] text-dim">{t.text}</div>
            </div>
            {t.action && <button className="btn shrink-0 px-3.5 py-2 text-[0.7812rem]" disabled={busy || trying !== null} onClick={() => attempt(async () => t.action!.run())}>{t.action.label}</button>}
          </li>
        ))}
      </ul>
    </section>
  );
}

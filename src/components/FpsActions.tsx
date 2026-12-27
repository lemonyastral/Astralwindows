import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { CardPower } from "../lib/types";
import { formatBytes } from "../lib/format";
import Toggle from "./Toggle";

const box = "card flex flex-wrap items-center gap-x-6 gap-y-3 px-5 py-4";

export function MemoryCard({ onDone, onError }: { onDone: (text: string) => void; onError: (text: string) => void }) {
  const [busy, setBusy] = useState(false);
  async function free() {
    setBusy(true);
    try {
      const f = await api.freeMemory();
      const more = f.after - f.before;
      onDone(more > 50_000_000 ? `${formatBytes(more)} more memory for your game.` : "Done. The programs in the background held almost nothing they did not use.");
    } catch (e) {
      onError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className={box}>
      <div className="min-w-[18rem] flex-1">
        <h3 className="text-[0.9375rem] font-medium">Free memory before you play</h3>
        <p className="mt-1 text-[0.8125rem] text-mute">Takes back memory that browsers, launchers and sync programs hold but do not use, and empties Windows' store of read files. Helps PCs with 8 to 16 GB the most. Game Mode takes it back from the programs by itself when memory is short.</p>
      </div>
      <button className="btn-primary px-5 py-2.5 text-[0.8125rem]" disabled={busy} onClick={free}>{busy ? "Freeing" : "Free memory"}</button>
    </section>
  );
}

export function CardPowerCard({ onError }: { onError: (text: string) => void }) {
  const [power, setPower] = useState<CardPower | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api.gpuPower().then(setPower).catch(() => {});
  }, []);
  // Cards from other makers, and most laptops, do not let the driver change it.
  const cards = power?.cards.filter((c) => c.max - c.normal >= 1) ?? [];
  async function set(on: boolean) {
    setBusy(true);
    try {
      await api.gpuPowerSet(on);
    } catch (e) {
      onError((e as Error).message);
    } finally {
      setPower(await api.gpuPower().catch(() => power));
      setBusy(false);
    }
  }
  if (!power) return null;
  const can = power.on || cards.length > 0;
  return (
    <section className={box} style={{ opacity: can ? 1 : 0.6 }}>
      <div className="min-w-[18rem] flex-1">
        <h3 className="text-[0.9375rem] font-medium">Highest power limit</h3>
        <p className="mt-1 text-[0.8125rem] text-mute">
          {can
            ? "Lets the graphics card use all the power its maker allows, so it can hold higher clocks in heavy games. It gets warmer and louder. Astral sets it again when it opens after a restart."
            : "Not on this PC. The driver here has no higher limit to give, which is common on laptops. It only works with NVIDIA."}
        </p>
        {cards.map((c) => <p key={c.index} className="mt-1.5 text-[0.8125rem]">{c.name}: {Math.round(c.now)} W now, {Math.round(c.max)} W at most</p>)}
      </div>
      {can && <Toggle on={power.on} disabled={busy} label="Highest power limit" onChange={() => void set(!power.on)} />}
    </section>
  );
}

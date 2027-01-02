import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { TweakInfo } from "../lib/types";
import Icon from "./Icon";

/** Tweaks that change how the graphics driver or the screen works. */
const GRAPHICS = ["multiplane-overlay", "fullscreen-optimizations", "windowed-games", "gpu-scheduling", "windowed-vrr", "auto-hdr", "xbox-mode", "game-graphics-card", "amd-shader-cache", "exp-nvidia-hidden", "exp-nvidia-power", "exp-amd-driver", "exp-amd-latency", "exp-graphics-boost", "exp-latency-tolerance", "exp-desktop-schedule", "exp-energy-driver"];
const SEEN = "astral-crash-seen";
const seen = () => {
  try {
    return Number(localStorage.getItem(SEEN)) || 0;
  } catch {
    return 0;
  }
};

interface Props {
  tweaks: TweakInfo[];
  onUndo: (ids: string[]) => Promise<void>;
  onDone: (text: string) => void;
  onError: (text: string) => void;
}

/** Shown when the graphics driver has crashed while graphics changes made by Astral are on. */
export default function CrashCard({ tweaks, onUndo, onDone, onError }: Props) {
  const [at, setAt] = useState(0);
  const [power, setPower] = useState(false);
  const [clock, setClock] = useState<number | null>(null);
  const [profiles, setProfiles] = useState<{ id: string; title: string }[]>([]);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.graphicsCrashes().then((all) => setAt(all[all.length - 1] ?? 0)).catch(() => {});
    api.gpuPower().then((p) => setPower(p.on)).catch(() => {});
    api.gpuClock().then((c) => setClock(c.saved?.index ?? null)).catch(() => {});
    api.nvidiaPage().then((p) => setProfiles(p.items.filter((i) => i.on))).catch(() => {});
  }, []);

  const mine = tweaks.filter((t) => t.origin === "astral" && GRAPHICS.includes(t.id));
  const names = [...mine.map((t) => t.title), ...(power ? ["Highest power limit"] : []), ...(clock !== null ? ["Higher clock speed"] : []), ...profiles.map((p) => p.title)];
  if (at <= seen() || names.length === 0) return null;

  function hide() {
    try {
      localStorage.setItem(SEEN, String(at));
    } catch {
      /* it is shown again next time */
    }
    setAt(0);
  }
  async function undo() {
    setBusy(true);
    try {
      if (power) await api.gpuPowerSet(false);
      if (clock !== null) await api.gpuClockTry(clock, 0, 0);
      for (const p of profiles) await api.nvidiaSet(p.id, false);
      if (mine.length) {
        await onUndo(mine.map((t) => t.id));
        // What went wrong is shown already. The card must stay.
        if ((await api.listTweaks()).tweaks.some((t) => t.origin === "astral" && mine.some((m) => m.id === t.id))) return;
      }
      hide();
      onDone("Astral's graphics changes are undone. Restart the PC before you play.");
    } catch (e) {
      onError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }
  return (
    <section role="alert" className="card flex flex-wrap items-center gap-x-6 gap-y-3 !border-[rgba(255,194,122,.5)] px-5 py-4">
      <div className="min-w-[18rem] flex-1">
        <h2 className="flex items-center gap-2.5 text-[0.9375rem] font-semibold"><Icon name="alert" size={18} color="var(--color-amber)" />The graphics driver crashed {new Date(at).toLocaleString([], { weekday: "long", hour: "2-digit", minute: "2-digit" })}</h2>
        <p className="mt-1 text-[0.8125rem] text-mute">It can have other causes, but these graphics changes from Astral are on: {names.join(", ")}. Undo them and restart first. If it stays away, turn them on again one at a time.</p>
      </div>
      <div className="flex gap-2">
        <button className="btn px-4 py-2.5 text-[0.8125rem]" disabled={busy} onClick={hide}>Not now</button>
        <button className="btn-primary px-5 py-2.5 text-[0.8125rem]" disabled={busy} onClick={undo}>{busy ? "Undoing" : "Undo them"}</button>
      </div>
    </section>
  );
}

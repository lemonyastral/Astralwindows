import { motion } from "framer-motion";
import { useState } from "react";
import Icon from "../components/Icon";
import type { Page } from "../components/Sidebar";
import Toggle from "../components/Toggle";
import Stage from "../components/Stage";
import CrashCard from "../components/CrashCard";
import FpsChecks from "../components/FpsChecks";
import HardwareCards from "../components/HardwareCards";
import type { Part } from "../components/HardwareDetail";
import type { Sample } from "../lib/samples";
import type { AppInfo, HardwareInfo, LiveHardware, Stats, TweakInfo } from "../lib/types";

export interface Activity {
  t: number;
  text: string;
}

interface Props {
  info: AppInfo;
  tweaks: TweakInfo[];
  game: boolean;
  onGame: (active: boolean) => Promise<void>;
  stats: Stats | null;
  samples: Sample[];
  part: Part | null;
  onPart: (p: Part | null) => void;
  live: LiveHardware | null;
  hw: HardwareInfo | null;
  onRestorePoint: () => Promise<void>;
  activity: Activity[];
  onNavigate: (p: Page) => void;
  onRecommended: () => void;
  onUndoGraphics: (ids: string[]) => Promise<void>;
  onDone: (text: string) => void;
  onToggle: (id: string, enabled: boolean) => Promise<void>;
  onShowTweak: (title: string) => void;
  onError: (text: string) => void;
}

const rise = (i: number) => ({ initial: { opacity: 0, y: 16 }, animate: { opacity: 1, y: 0 }, transition: { duration: 0.55, delay: 0.06 * i, ease: "easeOut" as const } });

function timeLabel(t: number) {
  const d = new Date(t);
  const today = new Date();
  const hm = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  return d.toDateString() === today.toDateString() ? `Today, ${hm}` : `${d.toLocaleDateString([], { day: "numeric", month: "short" })}, ${hm}`;
}

export default function Dashboard({ info, tweaks, game, onGame, stats, samples, part, onPart, live, hw, onRestorePoint, activity, onNavigate, onRecommended, onUndoGraphics, onDone, onToggle, onShowTweak, onError }: Props) {
  const [busy, setBusy] = useState<string | null>(null);
  const impl = tweaks.filter((t) => t.implemented);
  const on = impl.filter((t) => t.applied).length;
  const already = impl.filter((t) => t.origin === "already").length;
  const pendingSafe = impl.filter((t) => !t.advanced && !t.applied).length;
  const forGaming = impl.filter((t) => t.kind === "toggle" && !t.advanced && (t.category === "Gaming" || t.id === "ultimate-power-plan")).slice(0, 4);

  async function run(id: string, work: () => Promise<void>) {
    setBusy(id);
    try {
      await work();
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="flex flex-col gap-4 px-8 pb-8">
      <Stage
        title={game ? "Game Mode is on" : "Game Mode is off"}
        sub={game ? "Go play. Press Stop when you are done, and everything goes back." : "Start your game, then press Start. Stop puts everything back."}
      >
        <motion.button whileHover={{ scale: 1.03 }} whileTap={{ scale: 0.95 }} aria-pressed={game} disabled={busy !== null} onClick={() => run("game", () => onGame(!game))} className={`${game ? "btn font-bold" : "btn-primary shine"} flex min-w-44 items-center justify-center gap-2.5 px-9 py-3.5 text-[1.0625rem]`}>
          <Icon name="power" size={21} stroke={2.2} />
          {game ? "Stop" : "Start"}
        </motion.button>
        {!info.is_admin && <span className="text-[.8125rem] text-amber">Run as administrator to make changes</span>}
        {info.other_user && <span className="max-w-[24rem] text-[.8125rem] text-amber">Astral runs as another account than {info.other_user}. Personal settings would end up on the wrong one. Sign in as an administrator instead.</span>}
      </Stage>

      <CrashCard tweaks={tweaks} onUndo={onUndoGraphics} onDone={onDone} onError={onError} />

      <HardwareCards stats={stats} live={live} hw={hw} samples={samples} part={part} onPart={onPart} onError={onError} />

      <FpsChecks hw={hw} tweaks={tweaks} onShow={onShowTweak} onError={onError} />

      <div className="flex flex-wrap items-start gap-4">
        <motion.section {...rise(5)} className="card min-w-[26.25rem] flex-[3_1_26.25rem] px-5 py-4">
          <div className="mb-1 flex items-center justify-between">
            <h2 className="text-[0.9375rem] font-semibold">Recommended for gaming</h2>
            <button className="text-[0.8125rem] text-[#d980f5]" onClick={() => onNavigate("tweaks")}>All tweaks</button>
          </div>
          {forGaming.map((t, i) => (
            <motion.div key={t.id} data-tweak={t.id} initial={{ opacity: 0, x: -14 }} animate={{ opacity: 1, x: 0 }} transition={{ delay: 0.25 + i * 0.07 }} className="flex items-center gap-3 border-t border-white/[.06] py-3">
              <div className="min-w-0 flex-1">
                <div className="text-[0.8438rem] font-semibold">{t.title}</div>
                <div className="mt-0.5 text-[0.75rem] text-dim">{t.sub}</div>
              </div>
              <Toggle on={t.applied} label={t.title} disabled={busy !== null} onChange={(v) => run(t.id, () => onToggle(t.id, v))} />
            </motion.div>
          ))}
          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-white/[.06] pt-3 text-[0.7812rem] text-dim">
            <span>{on} of {impl.length} tweaks on{already > 0 ? `, ${already} of them before Astral` : ""}</span>
            {pendingSafe > 0 && <button className="btn px-3 py-1.5 text-[0.7812rem] text-white" onClick={onRecommended}>Review {pendingSafe} safe tweaks</button>}
          </div>
        </motion.section>

        <motion.section {...rise(6)} className="card min-w-[16.875rem] flex-[2_1_16.875rem] px-5 py-4">
          <h2 className="text-[0.9375rem] font-semibold">Safety</h2>
          <p className="mt-1 text-[0.7812rem] leading-relaxed text-mute">Every change is saved first and can be undone.</p>
          <button className="btn mt-3 w-full py-2.5 text-[0.8125rem] font-semibold" disabled={busy !== null} onClick={() => run("rp", onRestorePoint)}>
            {busy === "rp" ? "Creating" : "Create restore point"}
          </button>
          <h3 className="mt-5 mb-1 text-[0.8125rem] font-semibold">Recent activity</h3>
          {activity.length === 0 && <div className="text-[0.7812rem] text-dim">Nothing yet.</div>}
          {activity.slice(0, 5).map((a) => (
            <div key={a.t + a.text} className="border-t border-white/[.06] py-2.5">
              <div className="text-[0.7812rem]">{a.text}</div>
              <div className="text-[0.75rem] text-dim">{timeLabel(a.t)}</div>
            </div>
          ))}
        </motion.section>
      </div>
    </div>
  );
}

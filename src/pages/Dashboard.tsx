import { motion } from "framer-motion";
import { useState } from "react";
import Icon from "../components/Icon";
import type { Page } from "../components/Sidebar";
import Toggle from "../components/Toggle";
import HardwareCards from "../components/HardwareCards";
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
  history: { cpu: number[]; mem: number[]; lat: number[]; gpu: number[] };
  live: LiveHardware | null;
  hw: HardwareInfo | null;
  onRestorePoint: () => Promise<void>;
  activity: Activity[];
  onNavigate: (p: Page) => void;
  onRecommended: () => void;
  onToggle: (id: string, enabled: boolean) => Promise<void>;
}

const rise = (i: number) => ({ initial: { opacity: 0, y: 16 }, animate: { opacity: 1, y: 0 }, transition: { duration: 0.55, delay: 0.06 * i, ease: "easeOut" as const } });

function timeLabel(t: number) {
  const d = new Date(t);
  const today = new Date();
  const hm = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  return d.toDateString() === today.toDateString() ? `Today, ${hm}` : `${d.toLocaleDateString([], { day: "numeric", month: "short" })}, ${hm}`;
}

export default function Dashboard({ info, tweaks, game, onGame, stats, history, live, hw, onRestorePoint, activity, onNavigate, onRecommended, onToggle }: Props) {
  const [busy, setBusy] = useState<string | null>(null);
  const impl = tweaks.filter((t) => t.implemented);
  const on = impl.filter((t) => t.applied).length;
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
    <div className="flex flex-col gap-4 px-7 py-6">
      <motion.header {...rise(0)} className="flex flex-wrap items-center justify-between gap-3">
        <h1>Home</h1>
        <div className="flex items-center gap-2 text-[12.5px] text-mute">
          {!info.is_admin && <span className="text-amber">Run as administrator to make changes</span>}
          <span className="rounded-full border border-white/10 px-3 py-1.5">{stats?.latency_ms != null ? `Ping ${stats.latency_ms} ms` : "Ping ..."}</span>
        </div>
      </motion.header>

      <motion.section {...rise(1)} className={`beam flex flex-wrap items-center gap-5 px-6 py-5 ${game ? "on" : ""}`}>
        <div className="min-w-[260px] flex-1">
          <h2 className="text-[20px] font-semibold">{game ? "Game Mode is on" : "Game Mode is off"}</h2>
          <p className="mt-1 text-[13px] text-mute">{game ? "Go play. Press Stop when you are done, and everything goes back." : "Start your game, then press Start. Stop puts everything back."}</p>
          <p className="mt-2 text-[12px] text-dim">Power plan and background services. Choose which in Settings.</p>
        </div>
        <motion.button whileHover={{ scale: 1.05 }} whileTap={{ scale: 0.93 }} aria-pressed={game} disabled={busy !== null} onClick={() => run("game", () => onGame(!game))} className="btn-primary shine flex min-w-[180px] items-center justify-center gap-2.5 px-10 py-4 text-lg">
          <Icon name="power" size={22} stroke={2.2} />
          {game ? "Stop" : "Start"}
        </motion.button>
      </motion.section>

      <HardwareCards stats={stats} live={live} hw={hw} history={history} />

      <div className="flex flex-wrap items-start gap-4">
        <motion.section {...rise(5)} className="card min-w-[420px] flex-[3_1_420px] px-5 py-4">
          <div className="mb-1 flex items-center justify-between">
            <h2 className="text-[15px] font-semibold">Recommended for gaming</h2>
            <button className="text-[13px] text-[#d980f5]" onClick={() => onNavigate("tweaks")}>All tweaks</button>
          </div>
          {forGaming.map((t, i) => (
            <motion.div key={t.id} initial={{ opacity: 0, x: -14 }} animate={{ opacity: 1, x: 0 }} transition={{ delay: 0.25 + i * 0.07 }} className="flex items-center gap-3 border-t border-white/[.06] py-3">
              <div className="min-w-0 flex-1">
                <div className="text-[13.5px] font-semibold">{t.title}</div>
                <div className="mt-0.5 text-[12px] text-dim">{t.sub}</div>
              </div>
              <Toggle on={t.applied} label={t.title} disabled={busy !== null} onChange={(v) => run(t.id, () => onToggle(t.id, v))} />
            </motion.div>
          ))}
          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-white/[.06] pt-3 text-[12.5px] text-dim">
            <span>{on} of {impl.length} tweaks on</span>
            {pendingSafe > 0 && <button className="btn px-3 py-1.5 text-[12.5px] text-white" onClick={onRecommended}>Review {pendingSafe} safe tweaks</button>}
          </div>
        </motion.section>

        <motion.section {...rise(6)} className="card min-w-[270px] flex-[2_1_270px] px-5 py-4">
          <h2 className="text-[15px] font-semibold">Safety</h2>
          <p className="mt-1 text-[12.5px] leading-relaxed text-mute">Every change is saved first and can be undone.</p>
          <button className="btn mt-3 w-full py-2.5 text-[13px] font-semibold" disabled={busy !== null} onClick={() => run("rp", onRestorePoint)}>
            {busy === "rp" ? "Creating" : "Create restore point"}
          </button>
          <h3 className="mt-5 mb-1 text-[13px] font-semibold">Recent activity</h3>
          {activity.length === 0 && <div className="text-[12.5px] text-dim">Nothing yet.</div>}
          {activity.slice(0, 5).map((a) => (
            <div key={a.t + a.text} className="border-t border-white/[.06] py-2.5">
              <div className="text-[12.5px]">{a.text}</div>
              <div className="text-[11px] text-dim">{timeLabel(a.t)}</div>
            </div>
          ))}
        </motion.section>
      </div>
    </div>
  );
}

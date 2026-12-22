import { motion } from "framer-motion";
import { useState } from "react";
import AnimatedNumber from "../components/AnimatedNumber";
import Icon, { FALLBACK_TWEAK_ICON, TWEAK_ICON } from "../components/Icon";
import type { Page } from "../components/Sidebar";
import Sparkline from "../components/Sparkline";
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
}

const rise = (i: number) => ({ initial: { opacity: 0, y: 16 }, animate: { opacity: 1, y: 0 }, transition: { duration: 0.55, delay: 0.06 * i, ease: "easeOut" as const } });

function timeLabel(t: number) {
  const d = new Date(t);
  const today = new Date();
  const hm = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  return d.toDateString() === today.toDateString() ? `Today, ${hm}` : `${d.toLocaleDateString([], { day: "numeric", month: "short" })}, ${hm}`;
}

export default function Dashboard({ info, tweaks, game, onGame, stats, history, live, hw, onRestorePoint, activity, onNavigate, onRecommended }: Props) {
  const [gameBusy, setGameBusy] = useState(false);
  const [rpBusy, setRpBusy] = useState(false);
  const impl = tweaks.filter((t) => t.implemented);
  const on = impl.filter((t) => t.applied).length;
  const pendingSafe = impl.filter((t) => !t.advanced && !t.applied).length;

  async function toggleGame() {
    setGameBusy(true);
    try {
      await onGame(!game);
    } finally {
      setGameBusy(false);
    }
  }
  async function restorePoint() {
    setRpBusy(true);
    try {
      await onRestorePoint();
    } finally {
      setRpBusy(false);
    }
  }

  const cards = [
    { label: "Network latency", icon: "wifi" as const, value: stats?.latency_ms ?? 0, unit: "ms", dec: 0, note: stats ? (stats.latency_ms == null ? "No connection" : stats.latency_ms < 40 ? "Stable" : "Slow") : "Reading", data: history.lat, max: undefined },
  ];

  return (
    <div className="flex flex-col gap-4 px-8 py-6">
      <motion.section {...rise(0)} className="flex flex-col items-center gap-4 pt-1 text-center">
        <div className="rounded-full border border-white/10 bg-white/[.03] px-4 py-1.5 text-[11px] font-semibold tracking-[.22em] text-accent">
          {game ? "GAME MODE IS ON" : info.is_admin ? "READY WHEN YOU ARE" : "RUN AS ADMINISTRATOR TO MAKE CHANGES"}
        </div>
        <h1 className="!text-[64px] leading-[.95]">
          {game ? "Locked in." : "Your frames."} <em className="serif grad-text font-normal">{game ? "Go play." : "Your rules."}</em>
        </h1>
        <div className="relative my-1 flex h-[190px] w-full items-center justify-center">
          <svg width="520" height="190" viewBox="0 0 520 190" fill="none" aria-hidden="true" className="absolute">
            {[[250, 62, -7, 11], [205, 84, 9, 7]].map(([rx, ry, tilt, dur], i) => (
              <g key={rx} transform={`rotate(${tilt} 260 95)`}>
                <ellipse cx="260" cy="95" rx={rx} ry={ry} stroke="rgba(185,156,248,.28)" />
                <circle r={i ? 3.5 : 5} fill={i ? "#f2c14e" : "#d980f5"}>
                  <animateMotion dur={`${game ? dur / 5 : dur}s`} repeatCount="indefinite" path={`M${260 - rx} 95a${rx} ${ry} 0 1 0 ${rx * 2} 0a${rx} ${ry} 0 1 0 ${-rx * 2} 0`} />
                </circle>
              </g>
            ))}
          </svg>
          <div aria-hidden="true" className="absolute h-[150px] w-[150px] rounded-full bg-[rgba(217,128,245,.35)] blur-[46px]" style={{ animation: "pulseGlow 2.6s ease-in-out infinite alternate" }} />
          <div aria-hidden="true" className="absolute h-[158px] w-[158px] rounded-full" style={{ background: "conic-gradient(from 0deg, #a18bf5, #d980f5, #f2c14e, transparent 75%, #a18bf5)", animation: `orbitSpin ${game ? 1.4 : 7}s linear infinite` }} />
          <motion.button
            onClick={toggleGame}
            disabled={gameBusy}
            aria-pressed={game}
            whileHover={{ scale: 1.08 }}
            whileTap={{ scale: 0.9 }}
            className="relative flex h-[148px] w-[148px] flex-col items-center justify-center gap-1 rounded-full font-display text-[30px] font-bold tracking-[.14em]"
            style={{ background: game ? "linear-gradient(135deg, #a18bf5, #d980f5 55%, #f2c14e)" : "radial-gradient(circle at 50% 30%, #33224d, #0e0916 72%)", color: game ? "#140a1f" : "var(--color-ink)" }}
          >
            <Icon name="power" size={28} stroke={2.2} />
            {game ? "STOP" : "START"}
          </motion.button>
        </div>
        <p className="max-w-[52ch] text-[14.5px] leading-relaxed text-mute">
          {game ? "Press STOP when you are done, and everything goes back." : "Start your game, then press START. STOP brings everything back."}
        </p>
        <div className="flex flex-wrap justify-center gap-3">
          <button className="btn-primary px-6 py-3 disabled:opacity-50" disabled={pendingSafe === 0} onClick={onRecommended}>
            {pendingSafe > 0 ? `Review ${pendingSafe} safe tweaks` : "All safe tweaks are on"}
          </button>
          <button className="btn px-6 py-3 text-[13px] font-bold tracking-[.14em] uppercase" disabled={rpBusy} onClick={restorePoint}>
            {rpBusy ? "Creating" : "Create restore point"}
          </button>
        </div>
        <div className="text-[13px] text-dim">{on} of {impl.length} tweaks turned on</div>
      </motion.section>

      <HardwareCards stats={stats} live={live} hw={hw} history={history} />

      <section className="flex flex-wrap gap-4">
        {cards.map((c, i) => (
          <motion.div key={c.label} {...rise(6 + i)} className="card min-w-[200px] flex-1 !rounded-[20px] px-5 py-[18px]">
            <div className="flex items-center justify-between text-[13px] text-mute">
              <span>{c.label}</span>
              <Icon name={c.icon} size={18} color="var(--color-dim)" />
            </div>
            <div className="mt-2 font-display text-[30px] font-semibold">
              {stats ? <AnimatedNumber value={c.value} decimals={c.dec} /> : "..."}
              <span className="ml-1 text-base text-mute">{c.unit}</span>
            </div>
            <div className="mt-0.5 text-[12.5px] text-dim">{c.note}</div>
            <div className="mt-3"><Sparkline values={c.data} max={c.max} /></div>
          </motion.div>
        ))}
        <motion.div {...rise(7)} className="card min-w-[200px] flex-1 !rounded-[20px] px-5 py-[18px]">
          <div className="flex items-center justify-between text-[13px] text-mute">
            <span>Your PC</span>
            <Icon name="monitor" size={18} color="var(--color-dim)" />
          </div>
          <div className="mt-2 font-display text-xl leading-snug font-semibold">{info.os}</div>
          <div className="mt-2 flex items-center gap-2 text-[12.5px]" style={{ color: info.is_admin ? "var(--color-accent-soft)" : "var(--color-amber)" }}>
            <Icon name={info.is_admin ? "shieldCheck" : "alert"} size={16} />
            {info.is_admin ? "Administrator rights" : "No administrator rights"}
          </div>
          <div className="mt-1 text-[12.5px] text-dim">Astral v{info.version}</div>
        </motion.div>
      </section>

      <section className="flex flex-wrap gap-6 pb-2">
        <motion.div {...rise(7)} className="card min-w-[440px] flex-[3_1_440px] px-6 pt-[22px] pb-2.5">
          <div className="mb-2 flex items-center justify-between">
            <h2 className="font-display text-lg font-semibold">Optimizations</h2>
            <button className="text-[13px] font-medium text-accent" onClick={() => onNavigate("tweaks")}>See all tweaks</button>
          </div>
          {impl.slice(0, 6).map((t) => (
            <button key={t.id} onClick={() => onNavigate("tweaks")} className="flex w-full items-center gap-3.5 border-t border-white/[.06] py-3.5 text-left">
              <div className="flex h-[38px] w-[38px] shrink-0 items-center justify-center rounded-[11px] bg-[rgba(185,156,248,.1)]">
                <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="#b99cf8" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={TWEAK_ICON[t.id] ?? FALLBACK_TWEAK_ICON} /></svg>
              </div>
              <div className="min-w-0 flex-1">
                <div className="text-sm font-medium">{t.title}</div>
                <div className="mt-0.5 text-[12.5px] text-dim">{t.sub}</div>
              </div>
              <span className="rounded-full px-3 py-1 text-[11.5px] font-semibold" style={{ background: t.applied ? "rgba(185,156,248,.16)" : "rgba(255,255,255,.06)", color: t.applied ? "var(--color-accent-soft)" : "var(--color-mute)" }}>
                {t.applied ? "On" : "Off"}
              </span>
              <Icon name="chevron" size={16} color="var(--color-dim)" />
            </button>
          ))}
          {impl.length === 0 && <div className="border-t border-white/[.06] py-6 text-sm text-dim">Loading optimizations</div>}
        </motion.div>

        <motion.div {...rise(8)} className="card min-w-[300px] flex-[2_1_300px] px-6 py-[22px]">
          <h2 className="mb-[18px] font-display text-lg font-semibold">Recent activity</h2>
          {activity.length === 0 ? (
            <div className="text-sm leading-relaxed text-dim">Nothing yet. Everything you change shows up here.</div>
          ) : (
            <div className="relative flex flex-col gap-5">
              <div aria-hidden="true" className="absolute top-2 bottom-2 left-1 w-px bg-white/10" />
              {activity.slice(0, 6).map((a, i) => (
                <div key={a.t + a.text} className="relative flex gap-4">
                  <span aria-hidden="true" className="mt-[5px] h-[9px] w-[9px] shrink-0 rounded-full" style={{ background: i === 0 ? "var(--color-accent)" : "#4a4f60", boxShadow: i === 0 ? "0 0 10px var(--color-accent)" : "none" }} />
                  <div>
                    <div className="text-[13.5px] font-medium">{a.text}</div>
                    <div className="mt-0.5 text-xs text-dim">{timeLabel(a.t)}</div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </motion.div>
      </section>
    </div>
  );
}

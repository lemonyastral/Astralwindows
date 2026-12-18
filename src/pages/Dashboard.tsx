import { motion } from "framer-motion";
import { useState } from "react";
import AnimatedNumber from "../components/AnimatedNumber";
import Icon, { FALLBACK_TWEAK_ICON, TWEAK_ICON } from "../components/Icon";
import type { Page } from "../components/Sidebar";
import Sparkline from "../components/Sparkline";
import type { AppInfo, Stats, TweakInfo } from "../lib/types";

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
  history: { cpu: number[]; mem: number[]; lat: number[] };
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

export default function Dashboard({ info, tweaks, game, onGame, stats, history, onRestorePoint, activity, onNavigate, onRecommended }: Props) {
  const [gameBusy, setGameBusy] = useState(false);
  const [rpBusy, setRpBusy] = useState(false);
  const impl = tweaks.filter((t) => t.implemented);
  const on = impl.filter((t) => t.applied).length;
  const ratio = impl.length ? on / impl.length : 0;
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

  const memPct = stats ? (stats.mem_used_gb / Math.max(0.1, stats.mem_total_gb)) * 100 : 0;
  const cards = [
    { label: "CPU load", icon: "cpu" as const, value: stats?.cpu ?? 0, unit: "%", dec: 0, note: stats ? (stats.cpu < 60 ? "Normal" : "Busy") : "Reading", data: history.cpu, max: 100 },
    { label: "Memory", icon: "ram" as const, value: stats?.mem_used_gb ?? 0, unit: "GB", dec: 1, note: stats ? `of ${stats.mem_total_gb.toFixed(0)} GB in use (${memPct.toFixed(0)}%)` : "Reading", data: history.mem, max: stats?.mem_total_gb ?? 16 },
    { label: "Network latency", icon: "wifi" as const, value: stats?.latency_ms ?? 0, unit: "ms", dec: 0, note: stats ? (stats.latency_ms == null ? "No connection" : stats.latency_ms < 40 ? "Stable" : "Slow") : "Reading", data: history.lat, max: undefined },
  ];

  return (
    <div className="flex flex-col gap-6 px-8 py-7">
      <motion.header {...rise(0)} className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="eyebrow">Dashboard</div>
          <h1 className="mt-1.5 font-display text-[32px] leading-[1.1] font-semibold">Welcome back</h1>
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <div className="flex items-center gap-2.5 rounded-full border border-white/10 bg-white/[.03] px-4 py-[9px] text-[13px] text-mute">
            <span aria-hidden="true" className="h-2 w-2 rounded-full bg-accent shadow-[0_0_12px_var(--color-accent)]" style={{ animation: "pulseGlow 1.8s ease-in-out infinite alternate" }} />
            {game ? "Game Mode active" : info.is_admin ? "Ready" : "Limited: run as administrator"}
          </div>
          <button className="btn flex items-center gap-2 px-4 py-2.5 text-[13px] font-medium" disabled={rpBusy} onClick={restorePoint}>
            <Icon name="plus" size={16} color="var(--color-accent)" stroke={1.8} />
            {rpBusy ? "Creating" : "Create restore point"}
          </button>
        </div>
      </motion.header>

      <section className="flex flex-wrap gap-6">
        <motion.div {...rise(1)} className="card relative flex min-w-[560px] flex-[2_1_560px] flex-wrap items-center gap-8 overflow-hidden p-7">
          <div className="flex min-w-[280px] flex-1 flex-col gap-3.5">
            <div className="eyebrow !text-accent">Game Mode</div>
            <h2 className="font-display text-[28px] leading-[1.15] font-semibold">One click. Peak performance.</h2>
            <p className="text-sm leading-relaxed text-mute">
              Switches Windows to the Ultimate Performance power plan while you play. Press STOP and it goes back exactly as it was. More tuning is on the way.
            </p>
            <div className="flex items-center gap-2.5 text-[13px] font-medium" style={{ color: game ? "var(--color-accent-soft)" : "var(--color-mute)" }}>
              <span aria-hidden="true" className="h-2 w-2 rounded-full" style={{ background: game ? "var(--color-accent)" : "var(--color-dim)", boxShadow: game ? "0 0 12px var(--color-accent)" : "none" }} />
              {game ? "Active: Ultimate Performance power plan is on" : "Ready. Start your game, then press START."}
            </div>
            <div className="mt-1 flex flex-wrap gap-2">
              {["Restores on STOP", "Safe by design", "Works on every Windows 11"].map((c) => (
                <span key={c} className="rounded-full border border-white/10 px-3 py-[7px] text-[12.5px] text-mute">{c}</span>
              ))}
            </div>
          </div>
          <div className="relative mx-auto h-[240px] w-[240px] shrink-0">
            <div aria-hidden="true" className="absolute inset-[34px] rounded-full bg-[rgba(157,176,255,.2)] blur-[36px]" style={{ animation: "pulseGlow 3.2s ease-in-out infinite alternate" }} />
            <svg width="240" height="240" viewBox="0 0 240 240" fill="none" aria-hidden="true" className="absolute inset-0">
              <g style={{ transformOrigin: "120px 120px", animation: `orbitSpin ${game ? 7 : 26}s linear infinite` }}>
                <circle cx="120" cy="120" r="116" stroke="rgba(157,176,255,.5)" strokeWidth="1.4" strokeDasharray="1 9" strokeLinecap="round" />
                <circle cx="236" cy="120" r="5" fill="#9db0ff" />
              </g>
              <g style={{ transformOrigin: "120px 120px", animation: `orbitSpinRev ${game ? 5 : 18}s linear infinite` }}>
                <circle cx="120" cy="120" r="98" stroke="rgba(255,255,255,.14)" strokeWidth="1" />
                <path d="M120 22a98 98 0 0 1 84.9 49" stroke="#9db0ff" strokeWidth="2" strokeLinecap="round" />
                <circle cx="22" cy="120" r="3" fill="#fff" />
              </g>
              <circle cx="120" cy="120" r="80" stroke="rgba(255,255,255,.08)" strokeWidth="1" />
            </svg>
            <div className="absolute inset-0 flex items-center justify-center">
              <motion.button
                onClick={toggleGame}
                disabled={gameBusy}
                aria-pressed={game}
                whileHover={{ scale: 1.04 }}
                whileTap={{ scale: 0.97 }}
                className="flex h-[132px] w-[132px] flex-col items-center justify-center gap-2 rounded-full border border-white/20 font-display text-xl font-semibold tracking-[.16em] disabled:opacity-70"
                style={{
                  background: game ? "var(--color-accent)" : "#0d0e14",
                  color: game ? "#05060a" : "var(--color-ink)",
                  boxShadow: game ? "0 0 70px rgba(157,176,255,.6)" : "0 0 40px rgba(157,176,255,.22)",
                  transition: "background .3s, color .3s, box-shadow .3s",
                }}
              >
                <Icon name="power" size={26} stroke={1.8} />
                {gameBusy ? "..." : game ? "STOP" : "START"}
              </motion.button>
            </div>
          </div>
        </motion.div>

        <motion.div {...rise(2)} className="card flex min-w-[290px] flex-[1_1_290px] flex-col items-center gap-4 p-[26px]">
          <div className="eyebrow self-start">Optimizations</div>
          <div className="relative h-[176px] w-[176px]">
            <svg width="176" height="176" viewBox="0 0 176 176" fill="none" aria-hidden="true">
              <circle cx="88" cy="88" r="76" stroke="rgba(255,255,255,.08)" strokeWidth="10" />
              <motion.circle cx="88" cy="88" r="76" stroke="#9db0ff" strokeWidth="10" strokeLinecap="round" pathLength={1} transform="rotate(-90 88 88)" strokeDasharray={1} initial={{ strokeDashoffset: 1 }} animate={{ strokeDashoffset: 1 - ratio }} transition={{ duration: 1.2, ease: "easeOut" }} />
            </svg>
            <div className="absolute inset-0 flex flex-col items-center justify-center">
              <div className="font-display text-[48px] leading-none font-bold">{on}</div>
              <div className="mt-1 text-xs text-dim">of {impl.length} turned on</div>
            </div>
          </div>
          <p className="text-center text-[13.5px] leading-relaxed text-mute">
            {pendingSafe > 0 ? <>There are <span className="font-semibold text-white">{pendingSafe} safe optimizations</span> you have not turned on yet.</> : "All safe optimizations are on."}
          </p>
          <button className="btn w-full !border-[rgba(157,176,255,.35)] !bg-[rgba(157,176,255,.12)] py-[13px] text-sm font-semibold !text-accent-soft disabled:!opacity-50" disabled={pendingSafe === 0} onClick={onRecommended}>
            Review recommended
          </button>
        </motion.div>
      </section>

      <section className="flex flex-wrap gap-4">
        {cards.map((c, i) => (
          <motion.div key={c.label} {...rise(3 + i)} className="card min-w-[200px] flex-1 !rounded-[20px] px-5 py-[18px]">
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
        <motion.div {...rise(6)} className="card min-w-[200px] flex-1 !rounded-[20px] px-5 py-[18px]">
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
              <div className="flex h-[38px] w-[38px] shrink-0 items-center justify-center rounded-[11px] bg-[rgba(157,176,255,.1)]">
                <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="#9db0ff" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={TWEAK_ICON[t.id] ?? FALLBACK_TWEAK_ICON} /></svg>
              </div>
              <div className="min-w-0 flex-1">
                <div className="text-sm font-medium">{t.title}</div>
                <div className="mt-0.5 text-[12.5px] text-dim">{t.sub}</div>
              </div>
              <span className="rounded-full px-3 py-1 text-[11.5px] font-semibold" style={{ background: t.applied ? "rgba(157,176,255,.16)" : "rgba(255,255,255,.06)", color: t.applied ? "var(--color-accent-soft)" : "var(--color-mute)" }}>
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

import { motion } from "framer-motion";
import { useState } from "react";
import Icon, { type IconName } from "./Icon";
import Logo from "./Logo";

export type Page = "dashboard" | "tweaks" | "benchmark" | "cleaner" | "debloat" | "startup" | "network" | "settings";

const ITEMS: { id: Page; label: string; short: string; icon: IconName }[] = [
  { id: "dashboard", label: "Dashboard", short: "Home", icon: "dashboard" },
  { id: "tweaks", label: "Windows Tweaks", short: "Tweaks", icon: "sliders" },
  { id: "cleaner", label: "Cleaner", short: "Cleaner", icon: "sparkle" },
  { id: "benchmark", label: "Benchmark", short: "Benchmark", icon: "chart" },
  { id: "debloat", label: "Debloat", short: "Debloat", icon: "trash" },
  { id: "startup", label: "Startup apps", short: "Startup", icon: "power" },
  { id: "network", label: "Network", short: "Network", icon: "wifi" },
];

interface Props {
  page: Page;
  onNavigate: (p: Page) => void;
  onUndoAll: () => Promise<void>;
  onSearch: () => void;
}

/** The floating menu bar at the top, shaped like the one on the Astral website. */
export default function Sidebar({ page, onNavigate, onUndoAll, onSearch }: Props) {
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);

  async function undo() {
    setBusy(true);
    try {
      await onUndoAll();
    } finally {
      setBusy(false);
      setConfirming(false);
    }
  }

  const round = "flex h-10 w-10 shrink-0 items-center justify-center rounded-full border border-white/12 bg-white/[.03] text-mute transition-colors hover:border-accent/60 hover:text-white";
  return (
    <header className="relative z-20 mx-4 mt-3 flex shrink-0 items-center gap-2 rounded-full border border-white/10 bg-[rgba(16,11,24,.82)] py-2 pr-2 pl-4 backdrop-blur-md">
      <button aria-label="Astral home" onClick={() => onNavigate("dashboard")} className="flex shrink-0 items-center gap-2.5">
        <Logo size={34} />
        <span className="hidden font-display text-xl font-bold tracking-[.24em] min-[1180px]:block">ASTRAL</span>
      </button>

      <nav aria-label="Main" className="flex min-w-0 flex-1 items-center justify-center gap-0.5">
        {ITEMS.map((n) => {
          const active = page === n.id;
          return (
            <button key={n.id} aria-label={n.label} aria-current={active ? "page" : undefined} onClick={() => onNavigate(n.id)} className={`relative rounded-full px-3 py-2 font-display text-[15px] font-semibold tracking-[.08em] uppercase transition-colors ${active ? "text-white" : "text-mute hover:text-white"}`}>
              {active && <motion.span layoutId="nav-pill" aria-hidden="true" className="absolute inset-0 rounded-full bg-accent/20 shadow-[0_0_22px_rgba(185,156,248,.35)]" transition={{ type: "spring", stiffness: 380, damping: 32 }} />}
              <span className="relative">{n.short}</span>
            </button>
          );
        })}
      </nav>

      <button aria-label="Search" title="Search (Ctrl+K)" onClick={onSearch} className={round}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" aria-hidden="true"><path d="M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l4 4" /></svg>
      </button>
      <button aria-label="Undo all changes" title="Undo all changes" onClick={() => setConfirming((v) => !v)} className={round}>
        <Icon name="undo" size={18} />
      </button>
      <button aria-label="Settings" title="Settings" aria-current={page === "settings" ? "page" : undefined} onClick={() => onNavigate("settings")} className={`${round} ${page === "settings" ? "!border-accent/70 !text-white" : ""}`}>
        <Icon name="cog" size={18} />
      </button>

      {confirming && (
        <motion.div initial={{ opacity: 0, y: -8 }} animate={{ opacity: 1, y: 0 }} className="absolute top-[calc(100%+8px)] right-2 w-[300px] rounded-2xl border border-accent/30 bg-[#140f1f] p-4 shadow-2xl">
          <div className="font-display text-lg font-semibold">Undo all changes?</div>
          <p className="mt-1 text-[13px] leading-normal text-mute">Astral puts Windows back the way it found it.</p>
          <div className="mt-3 flex gap-2">
            <button className="btn-primary flex-1 py-2" disabled={busy} onClick={undo}>{busy ? "Undoing" : "Yes, undo all"}</button>
            <button className="btn flex-1 py-2 text-[13px]" disabled={busy} onClick={() => setConfirming(false)}>Cancel</button>
          </div>
        </motion.div>
      )}
    </header>
  );
}

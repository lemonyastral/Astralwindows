import { AnimatePresence, motion } from "framer-motion";
import { useState } from "react";
import Icon, { type IconName } from "./Icon";
import Logo from "./Logo";

export type Page = "dashboard" | "tweaks" | "benchmark" | "cleaner" | "apps" | "windows" | "games" | "nvidia" | "startup" | "drivers" | "network" | "settings";

const ITEMS: { id: Page; label: string; icon: IconName; preview?: boolean }[] = [
  { id: "dashboard", label: "Home", icon: "dashboard" },
  { id: "tweaks", label: "Tweaks", icon: "sliders" },
  { id: "games", label: "Games", icon: "gamepad" },
  { id: "nvidia", label: "NVIDIA", icon: "monitor" },
  { id: "cleaner", label: "Cleaner", icon: "sparkle" },
  { id: "benchmark", label: "Benchmark", icon: "chart" },
  { id: "apps", label: "Apps", icon: "grid" },
  { id: "drivers", label: "Drivers and BIOS", icon: "cpu" },
  { id: "startup", label: "Startup apps", icon: "power" },
  { id: "windows", label: "Windows", icon: "shieldCheck" },
  { id: "network", label: "Network", icon: "wifi" },
  { id: "settings", label: "Settings", icon: "cog" },
];

interface Props {
  page: Page;
  onNavigate: (p: Page) => void;
  onUndoAll: () => Promise<void>;
  version: string;
  onSearch: () => void;
  /** How many things Astral has changed right now, not counting what was on before. */
  changed: number;
  /** Version number of a newer Astral, when there is one. */
  update: string | null;
  onUpdate: () => void;
}

export default function Sidebar({ page, onNavigate, onUndoAll, version, onSearch, changed, update, onUpdate }: Props) {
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

  return (
    <aside className="flex w-[15.625rem] shrink-0 flex-col gap-3 overflow-y-auto border-r border-white/[.07] bg-[#0d0817] px-[1.125rem] pt-5 pb-3">
      <div className="flex items-center gap-3 px-2">
        <Logo size={46} />
        <div>
          <div className="font-display text-[0.9375rem] font-bold tracking-[.16em]">ASTRAL</div>
          <div className="mt-0.5 text-[0.75rem] tracking-[.24em] text-dim">WINDOWS TOOL</div>
        </div>
      </div>

      <button onClick={onSearch} className="btn flex items-center justify-between px-3 py-2.5 text-[0.8125rem] text-mute">
        <span>Search</span>
        <kbd className="rounded-md border border-white/15 px-1.5 text-[0.75rem] text-dim">Ctrl K</kbd>
      </button>

      <nav aria-label="Main" className="flex flex-col gap-1">
        {ITEMS.map((n) => {
          const active = page === n.id;
          return (
            <button
              key={n.id}
              onClick={() => onNavigate(n.id)}
              aria-current={active ? "page" : undefined}
              className="relative flex items-center gap-3 rounded-xl px-3 py-[0.5rem] text-left text-sm font-medium transition-colors hover:bg-white/[.06] hover:text-white"
              style={{ color: active ? "var(--color-ink)" : "var(--color-mute)" }}
            >
              {active && <motion.span layoutId="nav-pill" aria-hidden="true" className="absolute inset-0 rounded-xl bg-accent/15 shadow-[inset_0.1875rem_0_#d980f5,0_0_1.375rem_rgba(217,128,245,.18)]" transition={{ type: "spring", stiffness: 420, damping: 34 }} />}
              <Icon name={n.icon} color={active ? "var(--color-accent)" : "currentColor"} />
              <span className="flex-1">{n.label}</span>
              {n.preview && <span className="rounded-full border border-white/15 px-[0.4375rem] py-[1px] text-[0.75rem] tracking-wide text-dim">Preview</span>}
            </button>
          );
        })}
      </nav>

      <div className="flex-1" />

      <AnimatePresence>
        {update && (
          <motion.button
            key="update"
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0 }}
            onClick={onUpdate}
            className="update-glow relative flex shrink-0 items-center gap-3 overflow-hidden rounded-xl border border-accent/50 bg-accent/15 px-3 py-2.5 text-left"
          >
            <Icon name="download" color="var(--color-accent)" />
            <span className="text-[.8125rem] font-semibold">
              New update
              <span className="block text-[.75rem] font-normal text-mute">Version {update} is ready</span>
            </span>
          </motion.button>
        )}
      </AnimatePresence>

      {confirming ? (
        <div className="flex flex-col gap-2.5 rounded-xl border border-accent/40 p-3 text-[.8125rem]">
          <span>Put everything Astral has changed back?</span>
          <div className="flex gap-2">
            <button className="btn-primary flex-1 py-2" disabled={busy} onClick={undo}>{busy ? "Undoing" : "Undo all"}</button>
            <button className="btn flex-1 py-2" disabled={busy} onClick={() => setConfirming(false)}>Cancel</button>
          </div>
        </div>
      ) : (
        <button className="btn flex items-center gap-3 px-3 py-2.5 text-left" onClick={() => setConfirming(true)}>
          <Icon name="undo" color="var(--color-accent)" />
          <span className="text-[.8125rem] font-semibold">
            Undo all changes
            <span className="block text-[.75rem] font-normal text-dim">{changed === 0 ? "Tweaks, games, NVIDIA, features" : `${changed} ${changed === 1 ? "tweak is" : "tweaks are"} on`}</span>
          </span>
        </button>
      )}
      <div className="px-2 text-[0.75rem] text-dim">Version {version} beta</div>
    </aside>
  );
}

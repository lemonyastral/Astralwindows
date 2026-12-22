import { motion } from "framer-motion";
import { useState } from "react";
import Icon, { type IconName } from "./Icon";
import Logo from "./Logo";

export type Page = "dashboard" | "tweaks" | "benchmark" | "cleaner" | "debloat" | "startup" | "network" | "settings";

const ITEMS: { id: Page; label: string; icon: IconName; preview?: boolean }[] = [
  { id: "dashboard", label: "Dashboard", icon: "dashboard" },
  { id: "tweaks", label: "Windows Tweaks", icon: "sliders" },
  { id: "cleaner", label: "Cleaner", icon: "sparkle" },
  { id: "benchmark", label: "Benchmark", icon: "chart" },
  { id: "debloat", label: "Debloat", icon: "trash" },
  { id: "startup", label: "Startup apps", icon: "power" },
  { id: "network", label: "Network", icon: "wifi" },
  { id: "settings", label: "Settings", icon: "cog" },
];

interface Props {
  page: Page;
  onNavigate: (p: Page) => void;
  onUndoAll: () => Promise<void>;
  version: string;
  onSearch: () => void;
}

export default function Sidebar({ page, onNavigate, onUndoAll, version, onSearch }: Props) {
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
    <aside className="flex w-[250px] shrink-0 flex-col gap-4 overflow-y-auto border-r border-white/[.07] bg-[rgba(8,9,13,.72)] px-[18px] pt-7 pb-6">
      <div className="flex items-center gap-3 px-2">
        <Logo size={46} />
        <div>
          <div className="font-display text-[15px] font-bold tracking-[.16em]">ASTRAL</div>
          <div className="mt-0.5 text-[10.5px] tracking-[.24em] text-dim">WINDOWS TOOL</div>
        </div>
      </div>

      <button onClick={onSearch} className="btn flex items-center justify-between px-3 py-2.5 text-[13px] text-mute">
        <span>Search</span>
        <kbd className="rounded-md border border-white/15 px-1.5 text-[11px] text-dim">Ctrl K</kbd>
      </button>

      <nav aria-label="Main" className="flex flex-col gap-1">
        {ITEMS.map((n) => {
          const active = page === n.id;
          return (
            <button
              key={n.id}
              onClick={() => onNavigate(n.id)}
              aria-current={active ? "page" : undefined}
              className="relative flex items-center gap-3 rounded-xl px-3 py-[10px] text-left text-sm font-medium transition-colors hover:bg-white/[.06] hover:text-white"
              style={{ color: active ? "var(--color-ink)" : "var(--color-mute)" }}
            >
              {active && <motion.span layoutId="nav-pill" aria-hidden="true" className="absolute inset-0 rounded-xl border border-accent/30 bg-accent/10 shadow-[0_0_24px_rgba(157,176,255,.18)]" transition={{ type: "spring", stiffness: 420, damping: 34 }} />}
              <Icon name={n.icon} color={active ? "var(--color-accent)" : "currentColor"} />
              <span className="flex-1">{n.label}</span>
              {n.preview && <span className="rounded-full border border-white/15 px-[7px] py-[1px] text-[10px] tracking-wide text-dim">Preview</span>}
            </button>
          );
        })}
      </nav>

      <div className="flex-1" />

      <div className="flex flex-col gap-2.5 rounded-[18px] border border-white/[.08] bg-white/[.03] p-4">
        <div className="flex items-center gap-2.5 text-[13px] font-semibold">
          <Icon name="shieldCheck" size={18} color="var(--color-accent)" />
          Every change can be undone
        </div>
        <div className="text-[12.5px] leading-normal text-mute">Astral remembers what Windows looked like before it touched anything.</div>
        {confirming ? (
          <div className="flex gap-2">
            <button className="btn-primary flex-1 py-2 text-[13px]" disabled={busy} onClick={undo}>
              {busy ? "Undoing" : "Yes, undo all"}
            </button>
            <button className="btn flex-1 py-2 text-[13px]" disabled={busy} onClick={() => setConfirming(false)}>
              Cancel
            </button>
          </div>
        ) : (
          <button className="btn py-2.5 text-[13px] font-medium" onClick={() => setConfirming(true)}>
            Undo all changes
          </button>
        )}
      </div>
      <div className="px-2 text-[11.5px] text-dim">Version {version} beta</div>
    </aside>
  );
}

import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useState } from "react";
import Icon, { type IconName } from "./Icon";

export interface Command {
  id: string;
  label: string;
  hint: string;
  icon: IconName;
  run: () => void;
}

/** Ctrl+K: find any page, tweak or action by typing. */
export default function CommandPalette({ open, onClose, commands }: { open: boolean; onClose: () => void; commands: Command[] }) {
  const [query, setQuery] = useState("");
  const [at, setAt] = useState(0);
  useEffect(() => {
    if (open) {
      setQuery("");
      setAt(0);
    }
  }, [open]);

  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const found = commands.filter((c) => words.every((w) => `${c.label} ${c.hint}`.toLowerCase().includes(w))).slice(0, 8);
  const run = (c?: Command) => {
    if (!c) return;
    onClose();
    c.run();
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} onMouseDown={onClose} className="fixed inset-0 z-50 flex items-start justify-center bg-black/60 pt-[14vh] backdrop-blur-sm">
          <motion.div
            role="dialog"
            aria-label="Search Astral"
            initial={{ y: -14, scale: 0.97 }}
            animate={{ y: 0, scale: 1 }}
            onMouseDown={(e) => e.stopPropagation()}
            className="w-[min(35rem,92vw)] overflow-hidden rounded-2xl border border-accent/30 bg-[#140f1f] shadow-[0_1.875rem_5.625rem_rgba(0,0,0,.7)]"
          >
            <input
              autoFocus
              value={query}
              onChange={(e) => (setQuery(e.target.value), setAt(0))}
              onKeyDown={(e) => {
                if (e.key === "Escape") onClose();
                if (e.key === "Enter") run(found[at]);
                if (e.key === "ArrowDown") (e.preventDefault(), setAt((a) => Math.min(a + 1, found.length - 1)));
                if (e.key === "ArrowUp") (e.preventDefault(), setAt((a) => Math.max(a - 1, 0)));
              }}
              aria-label="Search pages, tweaks and actions"
              placeholder="What do you want to do?"
              className="w-full border-b border-white/10 bg-transparent px-5 py-4 text-base outline-none focus-visible:outline-none placeholder:text-dim"
            />
            <ul className="p-2">
              {found.map((c, i) => (
                <li key={c.id}>
                  <button onMouseMove={() => setAt(i)} onClick={() => run(c)} className={`flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left ${i === at ? "bg-accent/15" : ""}`}>
                    <Icon name={c.icon} size={18} color={i === at ? "var(--color-accent)" : "var(--color-dim)"} />
                    <span className="flex-1 text-sm font-medium">{c.label}</span>
                    <span className="text-xs text-dim">{c.hint}</span>
                  </button>
                </li>
              ))}
              {found.length === 0 && <li className="px-3 py-4 text-sm text-dim">Nothing matches. Try another word.</li>}
            </ul>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

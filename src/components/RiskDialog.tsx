import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useState } from "react";
import type { TweakInfo } from "../lib/types";
import Icon from "./Icon";

/** The last question before experimental tweaks are turned on: what can go wrong, tweak by tweak. */
export default function RiskDialog({ tweaks, onAnswer }: { tweaks: TweakInfo[]; onAnswer: (yes: boolean) => void }) {
  const [sure, setSure] = useState(false);
  const open = tweaks.length > 0;
  useEffect(() => {
    if (!open) return;
    setSure(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && onAnswer(false);
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);
  return (
    <AnimatePresence>
      {open && (
        <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-6 pt-[calc(var(--bar)+.75rem)] backdrop-blur-sm">
          <motion.div
            role="dialog"
            aria-modal="true"
            aria-label="This can go wrong"
            initial={{ y: 18, scale: 0.97 }}
            animate={{ y: 0, scale: 1 }}
            exit={{ y: 10, opacity: 0 }}
            className="flex max-h-full w-[min(38rem,92vw)] flex-col overflow-hidden rounded-2xl border border-amber/40 bg-[#140f1f] shadow-[0_1.875rem_5.625rem_rgba(0,0,0,.7)]"
          >
            <div className="px-6 pt-6">
              <h2 className="flex items-center gap-3 font-display text-[1.375rem] font-bold"><Icon name="alert" size={22} color="var(--color-amber)" />This can go wrong</h2>
              <p className="mt-2 text-[.8438rem] text-mute">Astral saves how it was first. Turn on one at a time and restart in between, so you know which one it was if something breaks.</p>
            </div>
            <ul className="mx-6 mt-4 flex min-h-0 flex-col gap-3.5 overflow-y-auto rounded-xl border border-white/[.08] bg-black/20 px-4 py-3.5 text-[.8438rem] leading-relaxed">
              {tweaks.map((t) => <li key={t.id}><b className="font-medium">{t.title}</b><p className="text-amber">{t.risk}</p></li>)}
            </ul>
            <div className="flex flex-col gap-4 px-6 pt-4 pb-6">
              <label className="flex cursor-pointer items-center gap-3 text-[.8438rem]">
                <input type="checkbox" className="h-[1.125rem] w-[1.125rem] shrink-0 accent-[#b99cf8]" checked={sure} onChange={(e) => setSure(e.target.checked)} />
                I have read this and want to turn {tweaks.length === 1 ? "it" : "them"} on
              </label>
              <div className="flex gap-3">
                <button autoFocus className="btn flex-1 py-2.5" onClick={() => onAnswer(false)}>Cancel</button>
                <button className="btn-primary flex-1 py-2.5" disabled={!sure} onClick={() => onAnswer(true)}>Turn on anyway</button>
              </div>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

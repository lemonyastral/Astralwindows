import { motion } from "framer-motion";
import Icon from "./Icon";

export function PageHeader({ eyebrow, title, children }: { eyebrow: string; title: string; children?: React.ReactNode }) {
  return (
    <motion.header initial={{ opacity: 0, y: 16 }} animate={{ opacity: 1, y: 0 }} className="flex flex-wrap items-center justify-between gap-4">
      <div>
        <div className="eyebrow">{eyebrow}</div>
        <h1 className="mt-1.5 font-display text-[32px] leading-[1.1] font-semibold">{title}</h1>
      </div>
      {children}
    </motion.header>
  );
}

/** Shown on pages whose buttons are not wired to Windows yet, so nobody mistakes sample data for their PC. */
export function PreviewBanner({ children }: { children: React.ReactNode }) {
  return (
    <div role="note" className="flex items-start gap-3 rounded-2xl border border-[rgba(255,194,122,.35)] bg-[rgba(255,194,122,.06)] px-5 py-4 text-[13.5px] leading-relaxed">
      <span className="mt-0.5 shrink-0"><Icon name="info" size={18} color="var(--color-amber)" /></span>
      <span><b className="font-semibold">Preview.</b> {children}</span>
    </div>
  );
}

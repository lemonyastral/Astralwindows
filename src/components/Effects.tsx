import { AnimatePresence, motion } from "framer-motion";
import { useMemo } from "react";
import Icon from "./Icon";
import Logo from "./Logo";

/** Full-screen sequence while Game Mode starts or stops. */
export function Launch({ state, steps }: { state: "start" | "stop" | null; steps: string[] }) {
  return (
    <AnimatePresence>
      {state && (
        <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0, scale: 1.12 }} transition={{ duration: 0.35 }} role="status" className="fixed inset-0 z-40 flex flex-col items-center justify-center gap-12 bg-[rgba(8,5,14,.92)] backdrop-blur-md">
          <div className="relative flex h-[200px] w-[200px] items-center justify-center">
            {[0, 0.45, 0.9].map((d) => <span key={d} aria-hidden="true" className="absolute inset-[55px] rounded-full border-2 border-accent opacity-0" style={{ animation: `shockwave 1.35s ${d}s ease-out infinite` }} />)}
            <motion.div initial={{ scale: 0.3, rotate: state === "start" ? -200 : 200 }} animate={{ scale: 1, rotate: 0 }} transition={{ type: "spring", stiffness: 90, damping: 13 }}>
              <Logo size={130} />
            </motion.div>
          </div>
          <h2 className="font-display text-[44px] leading-none font-bold">
            {state === "start" ? "Game Mode" : "Back to"} <em className="serif grad-text font-normal">{state === "start" ? "engaging." : "normal."}</em>
          </h2>
          <ul className="flex flex-col gap-2.5">
            {steps.map((s, i) => (
              <motion.li key={s} initial={{ opacity: 0, x: -24 }} animate={{ opacity: 1, x: 0 }} transition={{ delay: 0.25 + i * 0.35 }} className="flex items-center gap-3 text-[15px] text-mute">
                <Icon name="bolt" size={16} color="var(--color-gold)" />
                {s}
              </motion.li>
            ))}
          </ul>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

/** A shower of sparks from the middle of the window. A new `n` fires it again. */
export function Burst({ n }: { n: number }) {
  const sparks = useMemo(
    () =>
      Array.from({ length: 70 }, (_, i) => {
        const angle = Math.random() * Math.PI * 2;
        const far = 130 + Math.random() * 330;
        return { x: Math.cos(angle) * far, y: Math.sin(angle) * far, size: 4 + Math.random() * 7, color: ["#a18bf5", "#d980f5", "#f2c14e", "#ffffff"][i % 4] };
      }),
    [n],
  );
  if (n === 0) return null;
  return (
    <div key={n} aria-hidden="true" className="pointer-events-none fixed top-1/2 left-1/2 z-50">
      {sparks.map((s, i) => (
        <motion.span key={i} className="absolute rounded-full" style={{ width: s.size, height: s.size, background: s.color, boxShadow: `0 0 10px ${s.color}` }} initial={{ x: 0, y: 0, opacity: 1 }} animate={{ x: s.x, y: s.y + 90, opacity: 0, scale: 0.2 }} transition={{ duration: 1.1, ease: [0.15, 0.7, 0.3, 1] }} />
      ))}
    </div>
  );
}

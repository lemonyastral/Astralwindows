import { motion } from "framer-motion";
import Logo from "./Logo";

export default function Splash({ message }: { message: string }) {
  return (
    <motion.div
      className="fixed inset-0 z-50 flex flex-col items-center justify-center gap-6 bg-void"
      initial={{ opacity: 1 }}
      exit={{ opacity: 0, transition: { duration: 0.5 } }}
    >
      <div className="stars" aria-hidden="true" />
      <div className="relative h-[9.375rem] w-[9.375rem]">
        <svg aria-hidden="true" width="35rem" height="35rem" viewBox="0 0 560 560" fill="none" className="pointer-events-none absolute" style={{ left: "-12.8rem", top: "-12.8rem" }}>
          <g style={{ transformOrigin: "280px 280px", animation: "orbitSpin 44s linear infinite" }}>
            <ellipse cx="280" cy="280" rx="262" ry="84" transform="rotate(-24 280 280)" stroke="rgba(185,156,248,.18)" strokeWidth="1.2" />
            <circle cx="505" cy="190" r="4" fill="#b99cf8" />
          </g>
          <g style={{ transformOrigin: "280px 280px", animation: "orbitSpinRev 60s linear infinite" }}>
            <circle cx="280" cy="280" r="200" stroke="rgba(255,255,255,.07)" strokeWidth="1" strokeDasharray="2 8" />
            <circle cx="80" cy="280" r="3" fill="#fff" />
          </g>
        </svg>
        <div aria-hidden="true" className="absolute -inset-5 rounded-full bg-[rgba(185,156,248,.28)] blur-[2.75rem]" style={{ animation: "pulseGlow 3s ease-in-out infinite alternate" }} />
        <Logo size={150} style={{ position: "relative", animation: "floatLogo 4s ease-in-out infinite alternate" }} />
      </div>
      <motion.div initial={{ opacity: 0, y: 14 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: 0.2, duration: 0.9 }} className="text-center">
        <div className="font-display text-[1.875rem] font-bold tracking-[.34em] pl-[.34em]">ASTRAL</div>
        <div className="mt-2 text-xs tracking-[.42em] pl-[.42em] text-mute">WINDOWS TOOL</div>
      </motion.div>
      <motion.div initial={{ opacity: 0, y: 14 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: 0.4, duration: 0.9 }} className="mt-3 flex flex-col items-center gap-3.5">
        <div className="relative h-1 w-[17.5rem] overflow-hidden rounded-full bg-white/10">
          <div className="h-full origin-left rounded-full bg-accent shadow-[0_0_1rem_rgba(185,156,248,.8)]" style={{ width: "62%", animation: "loadGrow 2.4s ease-out" }} />
          <div aria-hidden="true" className="absolute top-0 left-0 h-full w-[3.75rem] bg-white/50 blur-[0.375rem]" style={{ animation: "shimmer 2s linear infinite" }} />
        </div>
        <div className="text-[0.8125rem] text-mute">{message}</div>
      </motion.div>
    </motion.div>
  );
}

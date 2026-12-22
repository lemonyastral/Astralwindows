import { motion } from "framer-motion";
import { useId } from "react";

/** A three-quarter dial that sweeps to `ratio` (0 to 1). */
export default function Gauge({ ratio, children }: { ratio: number; children: React.ReactNode }) {
  const id = useId().replace(/[^a-zA-Z0-9]/g, "");
  const arc = "M29 111A58 58 0 1 1 111 111";
  return (
    <div className="relative mx-auto h-[140px] w-[140px]">
      <svg viewBox="0 0 140 140" fill="none" aria-hidden="true">
        <defs>
          <linearGradient id={id} x1="0" x2="1">
            <stop offset="0" stopColor="#a18bf5" />
            <stop offset=".6" stopColor="#d980f5" />
            <stop offset="1" stopColor="#f2c14e" />
          </linearGradient>
        </defs>
        <path d={arc} stroke="rgba(255,255,255,.08)" strokeWidth="10" strokeLinecap="round" />
        <motion.path d={arc} stroke={`url(#${id})`} strokeWidth="10" strokeLinecap="round" pathLength={1} strokeDasharray={1} initial={{ strokeDashoffset: 1 }} animate={{ strokeDashoffset: 1 - Math.min(1, Math.max(0.005, ratio)) }} transition={{ duration: 1, ease: "easeOut" }} />
      </svg>
      <div className="absolute inset-0 flex items-center justify-center">{children}</div>
    </div>
  );
}

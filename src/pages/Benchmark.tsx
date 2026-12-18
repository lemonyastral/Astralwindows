import { motion } from "framer-motion";

const rise = (i: number) => ({ initial: { opacity: 0, y: 16 }, animate: { opacity: 1, y: 0 }, transition: { duration: 0.55, delay: 0.06 * i } });
const grow = (delay: number) => ({ initial: { scaleX: 0 }, animate: { scaleX: 1 }, transition: { duration: 1.1, delay, ease: "easeOut" as const } });

const METRICS = [
  { label: "1% low FPS", before: "71", after: "98", delta: "+38%", b: 72, a: 100 },
  { label: "0.1% low FPS", before: "49", after: "80", delta: "+63%", b: 61, a: 100 },
  { label: "Stutter time", before: "0.9%", after: "0.1%", delta: "-89%", b: 100, a: 11 },
];

export default function Benchmark() {
  return (
    <div className="flex flex-col gap-6 px-8 py-7">
      <motion.header {...rise(0)} className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="eyebrow">Benchmark</div>
          <h1 className="mt-1.5 font-display text-[32px] leading-[1.1] font-semibold">Before and after</h1>
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <span className="rounded-full border border-[rgba(255,194,122,.4)] px-3.5 py-2 text-xs font-semibold tracking-[.08em] text-amber">PREVIEW WITH SAMPLE DATA</span>
          <button className="btn-primary px-5 py-[11px] text-[13px]" disabled title="The benchmark engine is not built yet">Run benchmark, coming soon</button>
        </div>
      </motion.header>

      <motion.div {...rise(1)} className="card flex items-start gap-3 !rounded-[18px] px-5 py-4 text-[13.5px] leading-relaxed text-mute">
        <svg className="mt-0.5 shrink-0" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="#9db0ff" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v5M12 8h.01" /></svg>
        The numbers below show how results will look. They are not measured on your PC. The real benchmark comes in a later version.
      </motion.div>

      <motion.div {...rise(2)} className="card p-7">
        <div className="eyebrow">Average FPS</div>
        <div className="mt-3.5 flex flex-wrap items-center gap-[18px]">
          <div className="font-display text-[56px] leading-none font-semibold text-dim">188</div>
          <svg width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="#7d8294" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M4 12h15M13 6l6 6-6 6" /></svg>
          <div className="font-display text-[56px] leading-none font-bold">227</div>
          <span className="rounded-full bg-[rgba(157,176,255,.14)] px-3.5 py-[7px] font-display text-[15px] font-semibold text-accent-soft">+21%</span>
        </div>
        <div className="mt-7 flex flex-col gap-3.5">
          <div className="flex items-center gap-3.5"><span className="w-[52px] text-[13px] text-mute">Before</span><div className="h-3.5 flex-1 rounded-full bg-white/[.06]"><motion.div {...grow(0.3)} className="h-full origin-left rounded-full bg-white/35" style={{ width: "83%" }} /></div></div>
          <div className="flex items-center gap-3.5"><span className="w-[52px] text-[13px] text-accent-soft">After</span><div className="h-3.5 flex-1 rounded-full bg-white/[.06]"><motion.div {...grow(0.5)} className="h-full origin-left rounded-full bg-accent shadow-[0_0_24px_rgba(157,176,255,.5)]" style={{ width: "100%" }} /></div></div>
        </div>
      </motion.div>

      <section className="flex flex-wrap gap-4">
        {METRICS.map((m, i) => (
          <motion.div key={m.label} {...rise(3 + i)} className="card min-w-[260px] flex-1 !rounded-[20px] px-6 py-[22px]">
            <div className="text-[13px] text-mute">{m.label}</div>
            <div className="mt-2.5 flex items-baseline gap-2.5">
              <span className="font-display text-[22px] font-semibold text-dim">{m.before}</span>
              <span className="text-dim">to</span>
              <span className="font-display text-4xl font-semibold">{m.after}</span>
              <span className="ml-auto font-display text-sm font-semibold text-accent">{m.delta}</span>
            </div>
            <div className="mt-[18px] flex flex-col gap-2">
              <div className="h-2 rounded-full bg-white/[.06]"><motion.div {...grow(0.4 + i * 0.1)} className="h-full origin-left rounded-full bg-white/35" style={{ width: `${m.b}%` }} /></div>
              <div className="h-2 rounded-full bg-white/[.06]"><motion.div {...grow(0.55 + i * 0.1)} className="h-full origin-left rounded-full bg-accent" style={{ width: `${m.a}%` }} /></div>
            </div>
          </motion.div>
        ))}
      </section>
    </div>
  );
}

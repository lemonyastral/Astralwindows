import type { StutterReport } from "../lib/types";

const LEVEL = {
  smooth: { title: "The game ran smoothly", color: "#8fe3b4" },
  some: { title: "The game stuttered now and then", color: "var(--color-amber)" },
  many: { title: "The game stuttered a lot", color: "#ff9d8a" },
};
const most = (v: (number | null)[]) => v.reduce<number | null>((a, b) => (b === null ? a : a === null ? b : Math.max(a, b)), null);
const mean = (v: (number | null)[]) => {
  const n = v.filter((x): x is number => x !== null);
  return n.length ? n.reduce((a, b) => a + b, 0) / n.length : null;
};

/** Every hitch on a line of time. The longer it took, the taller it is. */
function Line({ r, seconds }: { r: StutterReport; seconds: number }) {
  const top = Math.max(60, ...r.hitches.map((h) => h.ms));
  return (
    <div className="mt-4">
      <svg viewBox="0 0 1000 60" preserveAspectRatio="none" className="h-14 w-full" role="img" aria-label={`${r.hitches.length} hitches during ${Math.round(seconds)} seconds`}>
        <line x1="0" x2="1000" y1="59.5" y2="59.5" stroke="rgba(255,255,255,.14)" vectorEffect="non-scaling-stroke" />
        {r.hitches.map((h) => {
          const x = Math.min(998, (h.at / seconds) * 1000);
          return (
            <g key={h.at}>
              <line x1={x} x2={x} y1="59" y2={59 - 12 - (h.ms / top) * 44} stroke="var(--color-amber)" strokeWidth="2" vectorEffect="non-scaling-stroke" />
              <line x1={x} x2={x} y1="0" y2="60" stroke="transparent" strokeWidth="14" vectorEffect="non-scaling-stroke"><title>{`${h.at.toFixed(1)} s in: one frame took ${Math.round(h.ms)} ms`}</title></line>
            </g>
          );
        })}
      </svg>
      <div className="mt-1 flex justify-between text-[0.75rem] text-dim"><span>0 s</span><span>{Math.round(seconds)} s</span></div>
    </div>
  );
}

/** Says why the last measured game stuttered. */
export default function Stutter({ report: r, seconds }: { report: StutterReport; seconds: number }) {
  const l = LEVEL[r.level] ?? LEVEL.some;
  const m = r.moments;
  const facts: [string, string | null][] = [
    ["Processor in use", mean(m.map((x) => x.cpu)) === null ? null : `${Math.round(mean(m.map((x) => x.cpu))!)}%`],
    ["Graphics card in use", mean(m.map((x) => x.gpu)) === null ? null : `${Math.round(mean(m.map((x) => x.gpu))!)}%`],
    ["Warmest processor", most(m.map((x) => x.cpu_c)) === null ? null : `${Math.round(most(m.map((x) => x.cpu_c))!)} °C`],
    ["Warmest graphics card", most(m.map((x) => x.gpu_c)) === null ? null : `${Math.round(most(m.map((x) => x.gpu_c))!)} °C`],
    ["Most video memory", most(m.map((x) => x.vram)) === null ? null : `${Math.round(most(m.map((x) => x.vram))! * 100)}%`],
  ];
  return (
    <section aria-label="Stutter" className="card !rounded-[1.125rem] px-6 py-5">
      <div className="flex flex-wrap items-baseline justify-between gap-3">
        <h2 className="font-display text-[1.0625rem] font-semibold"><span aria-hidden="true" className="mr-2.5 inline-block h-2.5 w-2.5 rounded-full" style={{ background: l.color }} />{l.title}</h2>
        <span className="text-[0.8125rem] text-dim">{r.hitches.length} {r.hitches.length === 1 ? "hitch" : "hitches"}, {r.per_minute < 10 ? r.per_minute.toFixed(1) : Math.round(r.per_minute)} a minute</span>
      </div>
      {r.hitches.length > 0 && <Line r={r} seconds={seconds} />}
      {r.causes.length > 0 && (
        <ol className="mt-4 divide-y divide-white/[.06] border-t border-white/[.06]">
          {r.causes.map((c) => (
            <li key={c.id} className="py-3.5">
              <h3 className="text-[0.9375rem] font-semibold break-words">{c.title}</h3>
              <p className="mt-1 text-[0.8438rem] leading-relaxed text-mute">{c.seen}</p>
              <p className="mt-1 text-[0.8438rem] leading-relaxed">{c.tip}</p>
            </li>
          ))}
        </ol>
      )}
      <dl className="mt-3 flex flex-wrap gap-x-8 gap-y-2 border-t border-white/[.06] pt-4">
        {facts.filter((f) => f[1]).map(([k, v]) => <div key={k}><dt className="text-[0.75rem] text-dim">{k}</dt><dd className="mt-0.5 text-[0.9375rem] font-medium tabular-nums">{v}</dd></div>)}
      </dl>
      <p className="mt-3 text-[0.7812rem] leading-relaxed text-dim">
        {r.limit === "gpu" ? "The graphics card set the pace here, so lower graphics settings give more FPS. " : r.limit === "cpu" ? "The graphics card had power left, so the processor, the memory or an FPS limit set the pace here. " : ""}
        A hitch is a frame that took at least 2.5 times as long as the ones around it. Astral compares the hitches with the calm moments and says what was different. That is a strong hint, not a proof.
      </p>
    </section>
  );
}

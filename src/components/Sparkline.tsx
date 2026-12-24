import { useId } from "react";

export default function Sparkline({ values, max }: { values: number[]; max?: number }) {
  const id = useId().replace(/[^a-zA-Z0-9]/g, "");
  const data = values.length > 1 ? values : [0, 0];
  const top = max ?? Math.max(1, ...data) * 1.25;
  const pts = data.map((v, i) => [(i / (data.length - 1)) * 200, 40 - Math.min(1, Math.max(0, v / top)) * 36] as const);
  const line = pts.map(([x, y], i) => `${i === 0 ? "M" : "L"}${x.toFixed(1)} ${y.toFixed(1)}`).join(" ");
  return (
    <svg viewBox="0 0 200 44" preserveAspectRatio="none" width="100%" height="2.75rem" fill="none" style={{ display: "block" }} aria-hidden="true">
      <defs>
        <linearGradient id={`g${id}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#b99cf8" stopOpacity="0.22" />
          <stop offset="1" stopColor="#b99cf8" stopOpacity="0" />
        </linearGradient>
      </defs>
      <path d={`${line} L200 44 L0 44Z`} fill={`url(#g${id})`} />
      <path d={line} stroke="#b99cf8" strokeWidth="1.6" strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

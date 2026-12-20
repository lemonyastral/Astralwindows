import { useState } from "react";
import Toggle from "../components/Toggle";
import { PageHeader, PreviewBanner } from "../components/PageHeader";

type Impact = "High" | "Medium" | "Low";
const ITEMS: { name: string; by: string; impact: Impact; on: boolean }[] = [
  { name: "Microsoft Teams", by: "Microsoft", impact: "High", on: true },
  { name: "Spotify", by: "Spotify AB", impact: "High", on: true },
  { name: "Discord", by: "Discord Inc.", impact: "Medium", on: true },
  { name: "OneDrive", by: "Microsoft", impact: "Medium", on: true },
  { name: "Steam Client", by: "Valve", impact: "Medium", on: false },
  { name: "Realtek Audio", by: "Realtek", impact: "Low", on: true },
];
const COLOR: Record<Impact, string> = { High: "var(--color-amber)", Medium: "var(--color-accent)", Low: "var(--color-dim)" };

export default function Startup() {
  const [items, setItems] = useState(ITEMS);
  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pt-7 pb-10">
      <PageHeader eyebrow="Startup and services" title="Make Windows start faster" />
      <PreviewBanner>The list below is sample data. Toggles move on screen only and change nothing on your PC yet.</PreviewBanner>
      <div className="card divide-y divide-white/[.06] !rounded-[20px] px-5">
        {items.map((a, i) => (
          <div key={a.name} className="flex items-center gap-4 py-4">
            <div className="flex-1">
              <div className="text-[15px] font-medium">{a.name}</div>
              <div className="text-[12.5px] text-mute">{a.by}</div>
            </div>
            <span className="rounded-full border px-[9px] py-[3px] text-[11px]" style={{ borderColor: "rgba(255,255,255,.15)", color: COLOR[a.impact] }}>{a.impact} impact</span>
            <Toggle on={a.on} label={`Start ${a.name} with Windows`} onChange={(v) => setItems((l) => l.map((x, j) => (j === i ? { ...x, on: v } : x)))} />
          </div>
        ))}
      </div>
    </div>
  );
}

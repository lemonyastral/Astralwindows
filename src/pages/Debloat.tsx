import { useState } from "react";
import { PageHeader, PreviewBanner } from "../components/PageHeader";

const APPS: { name: string; by: string; size: string; group: string }[] = [
  { name: "Clipchamp", by: "Microsoft", size: "210 MB", group: "Microsoft apps" },
  { name: "Microsoft News", by: "Microsoft", size: "64 MB", group: "Microsoft apps" },
  { name: "Solitaire Collection", by: "Microsoft", size: "180 MB", group: "Microsoft apps" },
  { name: "Get Help", by: "Microsoft", size: "12 MB", group: "Microsoft apps" },
  { name: "Weather", by: "Microsoft", size: "48 MB", group: "Microsoft apps" },
  { name: "Xbox TCUI", by: "Microsoft", size: "6 MB", group: "Gaming" },
  { name: "Xbox Game Bar plugin", by: "Microsoft", size: "9 MB", group: "Gaming" },
  { name: "TikTok", by: "Preinstalled", size: "90 MB", group: "Preinstalled by PC makers" },
  { name: "Disney+", by: "Preinstalled", size: "120 MB", group: "Preinstalled by PC makers" },
];

export default function Debloat() {
  const [sel, setSel] = useState<Record<string, boolean>>({});
  const picked = APPS.filter((a) => sel[a.name]);
  const groups = [...new Set(APPS.map((a) => a.group))];
  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pt-7 pb-10">
      <PageHeader eyebrow="Debloat" title="Remove apps you never asked for" />
      <PreviewBanner>These apps are sample data, not read from your PC yet. Removing is switched off until the scanner is built.</PreviewBanner>
      {groups.map((g) => (
        <section key={g} className="flex flex-col gap-3">
          <h2 className="font-display text-[17px] font-semibold">{g}</h2>
          <div className="card divide-y divide-white/[.06] !rounded-[20px] px-5">
            {APPS.filter((a) => a.group === g).map((a) => (
              <label key={a.name} className="flex cursor-pointer items-center gap-4 py-3.5">
                <input type="checkbox" className="h-[18px] w-[18px] accent-[#9db0ff]" checked={!!sel[a.name]} onChange={(e) => setSel((s) => ({ ...s, [a.name]: e.target.checked }))} />
                <span className="flex-1">
                  <span className="block text-[15px] font-medium">{a.name}</span>
                  <span className="block text-[12.5px] text-mute">{a.by}</span>
                </span>
                <span className="text-[13px] text-dim">{a.size}</span>
              </label>
            ))}
          </div>
        </section>
      ))}
      <div className="flex items-center justify-between gap-4 rounded-[22px] border border-white/10 bg-white/[.03] px-6 py-5">
        <div className="text-sm text-mute">{picked.length === 0 ? "Pick apps to remove" : `${picked.length} selected`}</div>
        <button className="btn-primary px-6 py-3 text-sm" disabled>Remove selected (coming soon)</button>
      </div>
    </div>
  );
}

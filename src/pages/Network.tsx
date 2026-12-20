import { useState } from "react";
import { PageHeader, PreviewBanner } from "../components/PageHeader";

const DNS = [
  { id: "auto", name: "Automatic", sub: "What your provider gives you" },
  { id: "cloudflare", name: "Cloudflare", sub: "1.1.1.1, fast and private" },
  { id: "google", name: "Google", sub: "8.8.8.8, widely available" },
  { id: "quad9", name: "Quad9", sub: "9.9.9.9, blocks known bad sites" },
];
const RESETS = ["Flush DNS cache", "Reset Winsock", "Release and renew IP address"];

export default function Network() {
  const [dns, setDns] = useState("auto");
  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pt-7 pb-10">
      <PageHeader eyebrow="Network" title="Faster, steadier connection" />
      <PreviewBanner>Choices here are not applied to Windows yet. The buttons are switched off until the network tools are built.</PreviewBanner>
      <section className="flex flex-col gap-3">
        <h2 className="font-display text-[17px] font-semibold">DNS server</h2>
        <div role="radiogroup" aria-label="DNS server" className="grid gap-3" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(220px, 1fr))" }}>
          {DNS.map((d) => {
            const sel = dns === d.id;
            return (
              <button key={d.id} role="radio" aria-checked={sel} onClick={() => setDns(d.id)} className="card !rounded-[18px] px-5 py-4 text-left" style={{ borderColor: sel ? "rgba(157,176,255,.55)" : undefined, background: sel ? "rgba(157,176,255,.08)" : undefined }}>
                <div className="text-[15px] font-medium">{d.name}</div>
                <div className="mt-1 text-[12.5px] text-mute">{d.sub}</div>
              </button>
            );
          })}
        </div>
        <div><button className="btn-primary px-6 py-3 text-sm" disabled>Apply DNS (coming soon)</button></div>
      </section>
      <section className="flex flex-col gap-3">
        <h2 className="font-display text-[17px] font-semibold">Repair</h2>
        <div className="flex flex-wrap gap-3">
          {RESETS.map((r) => <button key={r} className="btn px-5 py-3 text-sm" disabled>{r}</button>)}
        </div>
      </section>
    </div>
  );
}

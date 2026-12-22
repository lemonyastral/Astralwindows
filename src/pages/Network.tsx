import { useEffect, useState } from "react";
import { PageHeader } from "../components/PageHeader";
import { api } from "../lib/api";
import type { NetworkInfo } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}

const DNS = [
  { id: "auto", name: "Automatic", sub: "What your provider gives you" },
  { id: "cloudflare", name: "Cloudflare", sub: "1.1.1.1, fast and private" },
  { id: "google", name: "Google", sub: "8.8.8.8, widely available" },
  { id: "quad9", name: "Quad9", sub: "9.9.9.9, blocks known bad sites" },
];
const REPAIRS = [
  { id: "flush-dns", title: "Flush DNS cache", sub: "Clears remembered website addresses. Safe any time." },
  { id: "renew-ip", title: "Renew IP address", sub: "Asks your router for a fresh address. The connection drops for a moment." },
  { id: "reset-winsock", title: "Reset Winsock", sub: "Fixes broken network settings. A restart is needed afterwards." },
];

export default function Network({ say, log }: Props) {
  const [info, setInfo] = useState<NetworkInfo | null>(null);
  const [pick, setPick] = useState<string>("auto");
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    api.networkInfo().then((n) => { setInfo(n); if (DNS.some((d) => d.id === n.current)) setPick(n.current); }).catch((e) => say({ kind: "error", text: (e as Error).message }));
  }, [say]);

  async function apply() {
    setBusy("dns");
    try {
      const n = await api.dnsSet(pick);
      setInfo(n);
      log(`DNS set to ${DNS.find((d) => d.id === pick)?.name}`);
      say({ kind: "ok", text: "DNS servers updated." });
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }

  async function repair(id: string) {
    setBusy(id);
    try {
      const msg = await api.networkRepair(id);
      log(msg);
      say({ kind: "ok", text: msg });
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }

  const same = info?.current === pick;
  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pt-7 pb-10">
      <PageHeader eyebrow="Network" title="Faster, steadier connection" />
      <section className="flex flex-col gap-3">
        <h2 className="font-display text-[17px] font-semibold">DNS server</h2>
        <p className="max-w-2xl text-[13.5px] leading-relaxed text-mute">
          Applies to every connected network adapter{info && info.adapters.length > 0 ? ` (${info.adapters.map((a) => a.name).join(", ")})` : ""}. Your original setting is saved, and Undo all changes in the sidebar puts it back.
          {info?.current === "custom" && " Your adapters currently use a custom DNS setup."}
        </p>
        <div role="radiogroup" aria-label="DNS server" className="grid gap-3" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(220px, 1fr))" }}>
          {DNS.map((d) => {
            const sel = pick === d.id;
            return (
              <button key={d.id} role="radio" aria-checked={sel} onClick={() => setPick(d.id)} className="card !rounded-[18px] px-5 py-4 text-left" style={{ borderColor: sel ? "rgba(157,176,255,.55)" : undefined, background: sel ? "rgba(157,176,255,.08)" : undefined }}>
                <div className="text-[15px] font-medium">{d.name}{info?.current === d.id && <span className="ml-2 text-[11px] text-dim">in use</span>}</div>
                <div className="mt-1 text-[12.5px] text-mute">{d.sub}</div>
              </button>
            );
          })}
        </div>
        <div><button className="btn-primary px-6 py-3 text-sm" disabled={busy !== null || !info || same} onClick={apply}>{busy === "dns" ? "Applying" : "Apply DNS"}</button></div>
      </section>
      <section className="flex flex-col gap-3">
        <h2 className="font-display text-[17px] font-semibold">Repair</h2>
        <div className="grid gap-3" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(260px, 1fr))" }}>
          {REPAIRS.map((r) => (
            <button key={r.id} className="card !rounded-[18px] px-5 py-4 text-left disabled:opacity-50" disabled={busy !== null} onClick={() => repair(r.id)}>
              <div className="text-[15px] font-medium">{busy === r.id ? "Working" : r.title}</div>
              <div className="mt-1 text-[12.5px] text-mute">{r.sub}</div>
            </button>
          ))}
        </div>
      </section>
    </div>
  );
}

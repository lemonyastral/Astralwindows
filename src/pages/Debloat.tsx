import { useMemo, useState } from "react";
import Icon from "../components/Icon";
import { PageHeader } from "../components/PageHeader";
import { api } from "../lib/api";
import { formatBytes } from "../lib/format";
import type { AppItem } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}

export default function Debloat({ say, log }: Props) {
  const [apps, setApps] = useState<AppItem[] | null>(null);
  const [sel, setSel] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState<"scan" | "remove" | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [failed, setFailed] = useState<string[]>([]);

  async function scan() {
    setBusy("scan");
    setConfirm(false);
    try {
      setApps(await api.scanApps());
      setSel({});
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }

  const picked = useMemo(() => (apps ?? []).filter((a) => sel[a.id]), [apps, sel]);
  const total = picked.reduce((n, a) => n + a.bytes, 0);
  const groups = [...new Set((apps ?? []).map((a) => a.group))];

  async function remove() {
    setBusy("remove");
    try {
      const r = await api.removeApps(picked.map((a) => a.id));
      setFailed(r.failed);
      log(`Removed ${r.removed.length} apps`);
      say({ kind: r.failed.length ? "info" : "ok", text: `${r.removed.length} apps removed${r.failed.length ? `, ${r.failed.length} failed` : ""}.` });
      setConfirm(false);
      setApps(await api.scanApps());
      setSel({});
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pt-7 pb-12">
      <PageHeader eyebrow="Debloat" title="Remove apps you never asked for" />
      <p className="max-w-2xl text-[13.5px] leading-relaxed text-mute">
        Only a short, checked list of preinstalled apps can be removed here. Windows itself, the Microsoft Store, Edge and security components are never on the list. Removed apps are not restored by Undo all, but every one can be installed again from the Microsoft Store.
      </p>

      {failed.length > 0 && (
        <div role="alert" className="card !rounded-[20px] px-6 py-4 text-[13px]" style={{ borderColor: "rgba(255,194,122,.4)" }}>
          <div className="mb-1 font-medium">Windows refused some apps</div>
          {failed.map((f) => <div key={f} className="text-mute">{f}</div>)}
        </div>
      )}

      {apps === null ? (
        <div className="card flex flex-col items-center gap-4 !rounded-[22px] px-6 py-12 text-center">
          <Icon name="sparkle" size={30} color="var(--color-accent)" />
          <div className="font-display text-lg font-semibold">{busy === "scan" ? "Looking at your apps" : "Find removable apps"}</div>
          <div className="max-w-sm text-sm text-mute">Shows which of the listed apps are installed on this PC. This only reads.</div>
          <button className="btn-primary px-7 py-3 text-sm" disabled={busy !== null} onClick={scan}>{busy === "scan" ? "Scanning" : "Scan apps"}</button>
        </div>
      ) : apps.length === 0 ? (
        <div className="card !rounded-[20px] px-6 py-8 text-sm text-mute">None of the listed apps are installed. Nothing to remove.</div>
      ) : (
        <>
          {groups.map((g) => (
            <section key={g} className="flex flex-col gap-3">
              <h2 className="font-display text-[17px] font-semibold">{g}</h2>
              <div className="card divide-y divide-white/[.06] !rounded-[20px] px-5">
                {apps.filter((a) => a.group === g).map((a) => (
                  <label key={a.id} className="flex cursor-pointer items-center gap-4 py-3.5">
                    <input type="checkbox" className="h-[18px] w-[18px] accent-[#9db0ff]" checked={!!sel[a.id]} onChange={(e) => setSel((s) => ({ ...s, [a.id]: e.target.checked }))} />
                    <span className="flex-1">
                      <span className="block text-[15px] font-medium">{a.title}</span>
                      <span className="block text-[12.5px] text-mute">{a.sub}</span>
                    </span>
                    <span className="text-[13px] text-dim">{a.bytes > 0 ? formatBytes(a.bytes) : ""}</span>
                  </label>
                ))}
              </div>
            </section>
          ))}
          <div className="flex flex-wrap items-center justify-between gap-4 rounded-[22px] border border-white/10 bg-white/[.03] px-6 py-5">
            <div className="text-sm text-mute">{picked.length === 0 ? "Pick apps to remove" : `${picked.length} selected, ${formatBytes(total)}`}</div>
            {confirm ? (
              <div className="flex items-center gap-3">
                <span className="text-[13px] text-mute">Remove {picked.length} apps? Undo all will not bring them back.</span>
                <button className="btn px-5 py-3 text-sm" disabled={busy !== null} onClick={() => setConfirm(false)}>Cancel</button>
                <button className="btn-primary px-6 py-3 text-sm" disabled={busy !== null} onClick={remove}>{busy === "remove" ? "Removing" : "Yes, remove"}</button>
              </div>
            ) : (
              <button className="btn-primary px-6 py-3 text-sm" disabled={picked.length === 0 || busy !== null} onClick={() => setConfirm(true)}>Remove selected</button>
            )}
          </div>
        </>
      )}
    </div>
  );
}

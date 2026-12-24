import { useEffect, useState } from "react";
import Toggle from "../components/Toggle";
import { PageHeader } from "../components/PageHeader";
import { api } from "../lib/api";
import type { StartupItem } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}

export default function Startup({ say, log }: Props) {
  const [items, setItems] = useState<StartupItem[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    api.startupList().then(setItems).catch((e) => { setItems([]); say({ kind: "error", text: (e as Error).message }); });
  }, [say]);

  async function set(i: StartupItem, on: boolean) {
    setBusy(i.id);
    try {
      setItems(await api.startupSet(i.id, on));
      log(`${on ? "Enabled" : "Disabled"} startup of ${i.name}`);
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }

  const sources = [...new Set((items ?? []).map((i) => i.source))];
  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pb-10">
      <PageHeader title="Make Windows start faster" sub="Turn off what you do not need right after you sign in. The program stays installed, and Undo all changes restores your original choices." />
      {items === null && <div className="text-sm text-mute">Reading your startup apps</div>}
      {items?.length === 0 && <div className="card !rounded-[1.125rem] px-6 py-8 text-sm text-mute">No startup apps were found.</div>}
      {sources.map((src) => (
        <section key={src} className="flex flex-col gap-3">
          <h2 className="font-display text-[1.0625rem] font-semibold">{src}</h2>
          <div className="card divide-y divide-white/[.06] !rounded-[1.125rem] px-5">
            {(items ?? []).filter((i) => i.source === src).map((i) => (
              <div key={i.id} className="flex items-center gap-4 py-4">
                <div className="min-w-0 flex-1">
                  <div className="text-[0.9375rem] font-medium">{i.name}</div>
                  <div className="truncate text-[0.7812rem] text-mute" title={i.command}>{i.command}</div>
                </div>
                <Toggle on={i.enabled} disabled={busy === i.id} label={`Start ${i.name} with Windows`} onChange={(v) => set(i, v)} />
              </div>
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}

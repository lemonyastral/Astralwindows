import { useEffect, useState } from "react";
import { PageHeader } from "../components/PageHeader";
import Tabs from "../components/Tabs";
import Toggle from "../components/Toggle";
import { api } from "../lib/api";
import type { Feature, Job } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  job: Job | null;
}
type Tab = "repair" | "features";

export default function Windows(props: Props) {
  const [tab, setTab] = useState<Tab>("repair");
  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pb-12">
      <PageHeader title={tab === "repair" ? "Repair Windows" : "Windows features"} sub={tab === "repair" ? "For crashes, errors and updates that fail. Uses Windows' own tools and does not touch your files." : "Parts of Windows that can be turned on and off. Undo all puts them back."}>
        <Tabs label="Windows" tabs={[["repair", "Repair"], ["features", "Features"]] as const} tab={tab} onTab={setTab} />
      </PageHeader>
      {tab === "repair" ? <Repair {...props} /> : <Features {...props} />}
    </div>
  );
}

const REPAIRS = [
  { id: "files", title: "Repair Windows files", sub: "Checks every Windows file and replaces damaged ones with healthy copies from Microsoft. Runs DISM and then SFC.", time: "10 to 30 minutes" },
  { id: "update", title: "Reset Windows Update", sub: "Use it when updates get stuck or fail. Clears what Windows Update remembers. Installed updates stay, but the list of past updates in Settings is emptied.", time: "Under a minute" },
] as const;

function Repair({ say, job }: Props) {
  return (
    <div className="grid gap-4" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(18rem, 1fr))" }}>
      {REPAIRS.map((r) => (
        <section key={r.id} className="card flex flex-col gap-3 !rounded-[1.125rem] px-6 py-5">
          <h2 className="font-display text-[1.0625rem] font-semibold">{r.title}</h2>
          <p className="flex-1 text-sm leading-relaxed text-mute">{r.sub}</p>
          <div className="mt-2 flex items-center justify-between gap-3">
            <span className="text-[0.8125rem] text-dim">{r.time}</span>
            <button className="btn-primary px-5 py-2.5 text-sm" aria-label={r.title} disabled={job?.running} onClick={() => void api.windowsRepair(r.id).catch((e) => say({ kind: "error", text: (e as Error).message }))}>Start</button>
          </div>
        </section>
      ))}
    </div>
  );
}

function Features({ say, job }: Props) {
  const [list, setList] = useState<Feature[] | null>(null);
  const [starting, setStarting] = useState(false);
  const running = job?.running ?? false;
  useEffect(() => {
    if (!running) api.featuresList().then(setList).catch((e) => { setList([]); say({ kind: "error", text: (e as Error).message }); });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [running]);

  async function set(f: Feature, on: boolean) {
    setStarting(true);
    try {
      await api.featureSet(f.id, on);
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setStarting(false);
    }
  }
  if (!list) return <div className="card !rounded-[1.125rem] px-6 py-8 text-sm text-mute">Asking Windows</div>;
  if (list.length === 0) return <div className="card !rounded-[1.125rem] px-6 py-8 text-sm text-mute">Windows gave no features.</div>;
  return (
    <div className="card divide-y divide-white/[.06] !rounded-[1.125rem] px-5">
      {list.map((f) => (
        <div key={f.id} className="flex items-center gap-4 py-3.5">
          <div className="min-w-0 flex-1">
            <div className="text-[0.9375rem] font-medium">{f.title}{f.pending && <span className="ml-3 text-[0.75rem] font-normal text-[#ffc27a]">Restart to finish</span>}</div>
            <div className="mt-0.5 text-[0.8125rem] text-mute">{f.sub}</div>
          </div>
          <Toggle on={f.on} label={f.title} disabled={running || starting || (f.only_off && !f.on)} onChange={(on) => void set(f, on)} />
        </div>
      ))}
    </div>
  );
}

import { useRef, useState } from "react";
import { api } from "../lib/api";
import { fromFile, toFile } from "../lib/choices";
import Toggle from "../components/Toggle";
import { PageHeader } from "../components/PageHeader";
import type { AppInfo, Change, Settings, TweakInfo, Update } from "../lib/types";

interface Props {
  info: AppInfo;
  settings: Settings;
  onChange: (s: Settings) => void;
  update: Update | null;
  onCheck: () => Promise<void>;
  onUpdate: () => void;
  tweaks: TweakInfo[];
  onApply: (changes: Change[]) => Promise<boolean>;
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
}

export default function SettingsPage({ info, settings, onChange, update, onCheck, onUpdate, tweaks, onApply, say }: Props) {
  const [checking, setChecking] = useState(false);
  const check = async () => {
    setChecking(true);
    await onCheck();
    setChecking(false);
  };
  const rows: { key: keyof Settings; title: string; sub: string }[] = [
    { key: "gamePowerPlan", title: "Game Mode: performance power plan", sub: "Switches to Ultimate Performance while Game Mode is on. Applies from the next START." },
    { key: "gamePauseServices", title: "Game Mode: pause background services", sub: "Pauses SysMain and Windows Search while Game Mode is on. Applies from the next START." },
    { key: "gameBackground", title: "Game Mode: background programs give way", sub: "Browsers and sync programs get less processor time than the game. Voice chat and recording are left alone. Applies from the next START." },
    { key: "restorePointFirst", title: "Create a restore point before applying", sub: "Recommended. Windows allows one automatic restore point per day." },
    { key: "showAdvanced", title: "Show advanced tweaks", sub: "Advanced tweaks change deeper settings. Each one can still be undone." },
    { key: "reduceMotion", title: "Reduce motion", sub: "Turns off most animations in Astral." },
    { key: "lookForUpdates", title: "Look for updates", sub: "Asks GitHub for a newer version when Astral starts and every six hours. Nothing is installed until you say so." },
  ];
  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pb-10">
      <PageHeader title="Make Astral yours" sub="Press F11 for full screen. Astral remembers the size of its window." />
      <div className="card divide-y divide-white/[.06] !rounded-[1.125rem] px-5">
        {rows.map((r) => (
          <div key={r.key} className="flex items-center gap-4 py-4">
            <div className="flex-1">
              <div className="text-[0.9375rem] font-medium">{r.title}</div>
              <div className="mt-[0.1875rem] text-[0.8125rem] text-mute">{r.sub}</div>
            </div>
            <Toggle on={settings[r.key]} label={r.title} onChange={(v) => onChange({ ...settings, [r.key]: v })} />
          </div>
        ))}
      </div>
      <Choices tweaks={tweaks} version={info.version} onApply={onApply} say={say} />
      <section className="card !rounded-[1.125rem] px-5 py-4">
        <div className="flex items-center justify-between gap-4">
          <h2 className="font-display text-[1.0625rem] font-semibold">About</h2>
          {update ? <button className="btn-primary px-4 py-2" onClick={onUpdate}>Update to {update.version}</button> : <button className="btn px-4 py-2 text-[0.8125rem]" disabled={checking} onClick={check}>{checking ? "Looking" : "Check for updates"}</button>}
        </div>
        <dl className="mt-3 grid gap-x-6 gap-y-2 text-[0.8438rem]" style={{ gridTemplateColumns: "max-content 1fr" }}>
          <dt className="text-dim">Version</dt><dd>{info.version} beta</dd>
          <dt className="text-dim">System</dt><dd>{info.os}</dd>
          <dt className="text-dim">Administrator</dt><dd>{info.is_admin ? "Yes" : "No, changes to Windows will fail"}</dd>
          <dt className="text-dim">Undo history</dt><dd className="break-all">{info.journal_path}</dd>
        </dl>
      </section>
    </div>
  );
}

function Choices({ tweaks, version, onApply, say }: Pick<Props, "tweaks" | "onApply" | "say"> & { version: string }) {
  const file = useRef<HTMLInputElement>(null);
  const [found, setFound] = useState<ReturnType<typeof fromFile> | null>(null);
  const [busy, setBusy] = useState(false);

  async function save() {
    try {
      say({ kind: "ok", text: `Saved as ${await api.saveChoices(toFile(tweaks, version))}` });
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    }
  }
  async function read(f: File) {
    try {
      if (f.size > 200_000) throw new Error("This is not a file with choices from Astral.");
      setFound(fromFile(await f.text(), tweaks));
    } catch (e) {
      setFound(null);
      say({ kind: "error", text: (e as Error).message });
    }
  }
  async function apply() {
    if (!found) return;
    setBusy(true);
    try {
      if (!(await onApply(found.changes))) return;
      setFound(null);
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="card !rounded-[1.125rem] px-5 py-4">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="min-w-0 flex-1 basis-64">
          <h2 className="font-display text-[1.0625rem] font-semibold">Your choices as a file</h2>
          <p className="mt-1 text-[0.8125rem] text-mute">Save the tweaks that are on now, and load them on another PC or after Windows is installed again.</p>
        </div>
        <div className="flex gap-2">
          <button className="btn px-4 py-2 text-[0.8125rem]" onClick={() => void save()}>Save to file</button>
          <button className="btn px-4 py-2 text-[0.8125rem]" onClick={() => file.current?.click()}>Load file</button>
          <input ref={file} type="file" accept=".json" aria-label="File with choices" className="hidden" onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) void read(f); }} />
        </div>
      </div>
      {found && (
        <div className="mt-4 border-t border-white/[.06] pt-4 text-[0.8438rem]">
          <p>{found.changes.length ? `${found.changes.length} tweaks will change:` : "Everything in the file is already on."}{found.same > 0 && found.changes.length > 0 && <span className="text-mute"> {found.same} are already on.</span>}{found.unknown > 0 && <span className="text-mute"> {found.unknown} do not fit this PC or version and are left out.</span>}</p>
          {found.changes.length > 0 && <p className="mt-2 leading-relaxed text-mute">{found.changes.map((c) => { const t = tweaks.find((x) => x.id === c.id)!; return "option" in c ? `${t.title}: ${t.options.find((o) => o.id === c.option)?.label}` : t.title; }).join(", ")}</p>}
          <div className="mt-3 flex justify-end gap-2">
            <button className="btn px-4 py-2 text-[0.8125rem]" disabled={busy} onClick={() => setFound(null)}>{found.changes.length ? "Cancel" : "Close"}</button>
            {found.changes.length > 0 && <button className="btn-primary px-4 py-2 text-[0.8125rem]" disabled={busy} onClick={() => void apply()}>{busy ? "Turning on" : "Turn them on"}</button>}
          </div>
        </div>
      )}
    </section>
  );
}

import Toggle from "../components/Toggle";
import { PageHeader } from "../components/PageHeader";
import type { AppInfo, Settings } from "../lib/types";

interface Props {
  info: AppInfo;
  settings: Settings;
  onChange: (s: Settings) => void;
}

export default function SettingsPage({ info, settings, onChange }: Props) {
  const rows: { key: keyof Settings; title: string; sub: string }[] = [
    { key: "gamePowerPlan", title: "Game Mode: performance power plan", sub: "Switches to Ultimate Performance while Game Mode is on. Applies from the next START." },
    { key: "gamePauseServices", title: "Game Mode: pause background services", sub: "Pauses SysMain and Windows Search while Game Mode is on. Applies from the next START." },
    { key: "restorePointFirst", title: "Create a restore point before applying", sub: "Recommended. Windows allows one automatic restore point per day." },
    { key: "showAdvanced", title: "Show advanced tweaks", sub: "Advanced tweaks change deeper settings. Each one can still be undone." },
    { key: "reduceMotion", title: "Reduce motion", sub: "Turns off most animations in Astral." },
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
      <section className="card !rounded-[1.125rem] px-5 py-4">
        <h2 className="font-display text-[1.0625rem] font-semibold">About</h2>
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

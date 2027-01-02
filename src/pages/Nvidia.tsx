import { useEffect, useRef, useState } from "react";
import CardClock from "../components/CardClock";
import { PageHeader } from "../components/PageHeader";
import { api } from "../lib/api";
import type { NvidiaPage } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}

export default function Nvidia({ say, log }: Props) {
  const [page, setPage] = useState<NvidiaPage | null>(null);
  const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState<string | null>(null);
  const file = useRef<HTMLInputElement>(null);

  useEffect(() => {
    api.nvidiaPage().then(setPage).catch((e) => say({ kind: "error", text: (e as Error).message }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function run(work: () => Promise<string>) {
    setBusy(true);
    try {
      const text = await work();
      log(text);
      say({ kind: "ok", text });
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setPage(await api.nvidiaPage().catch(() => page));
      setBusy(false);
    }
  }
  const skipped = (n: number) => (n ? ` ${n} ${n === 1 ? "setting was" : "settings were"} left out, because this driver does not have them.` : "");

  const blocked = busy || !page || page.problem !== null;
  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pb-12">
      <PageHeader title="NVIDIA" sub="Driver settings for one game at a time, the same ones NVIDIA Profile Inspector shows. The old values are saved first. Tests of profiles like these show little or no extra FPS, so compare before and after.">
        <input ref={file} type="file" accept=".nip" aria-label="Profile file" className="hidden" onChange={(e) => {
          const f = e.target.files?.[0];
          e.target.value = "";
          if (f) void run(async () => {
            const [names, n] = await api.nvidiaImport(Array.from(new Uint8Array(await f.arrayBuffer())));
            return `${names.join(", ")} is on.${skipped(n)}`;
          });
        }} />
        <button className="btn px-5 py-3 text-sm" disabled={blocked} onClick={() => file.current?.click()}>Use your own .nip file</button>
      </PageHeader>

      {page?.problem && <div role="alert" className="card !rounded-[1.125rem] px-6 py-4 text-sm text-[#ffc27a]">{page.problem}</div>}

      <CardClock say={say} log={log} />

      {page?.items.map((i) => (
        <section key={i.id} aria-label={i.title} className="card !rounded-[1.125rem] px-6 py-5">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="min-w-0 flex-1 basis-64">
              <h2 className="font-display text-[1.0625rem] font-semibold">{i.title}{i.on && <span className="ml-3 text-[0.8125rem] font-medium text-[#8fe3b4]">On</span>}</h2>
              <p className="mt-0.5 text-[0.8125rem] text-mute">{i.id.startsWith("file:") ? "From your file" : i.id === "cs2-astral" ? "Counter-Strike 2" : i.id === "all-astral" ? "No limit for saved shaders, against stutter in games you have played before. Uses more disk space" : "Low delay and full clock speed, G-SYNC stays as it is"}, {i.settings.length} {i.settings.length === 1 ? "setting" : "settings"}</p>
            </div>
            <div className="flex gap-2">
              <button className="btn px-4 py-2.5 text-[0.8125rem]" aria-expanded={open === i.id} onClick={() => setOpen(open === i.id ? null : i.id)}>{open === i.id ? "Hide settings" : "Show settings"}</button>
              {i.on
                ? <button className="btn px-5 py-2.5 text-[0.8125rem]" disabled={blocked} onClick={() => run(async () => { await api.nvidiaSet(i.id, false); return `${i.title} has its old driver settings back.`; })}>Undo</button>
                : <button className="btn-primary px-5 py-2.5 text-[0.8125rem]" disabled={blocked} onClick={() => run(async () => `${i.title} is on. Restart the game.${skipped(await api.nvidiaSet(i.id, true))}`)}>Apply</button>}
            </div>
          </div>
          {i.id === "cs2-astral" && <p className="mt-3 text-[0.8125rem] text-[#ffc27a]">Turns G-SYNC and V-Sync off in Counter-Strike 2, for the lowest delay. Skip it if you play with G-SYNC.</p>}
          {open === i.id && (
            <dl className="mt-4 grid gap-x-8 border-t border-white/[.06] pt-3 text-[0.8125rem] lg:grid-cols-2">
              {i.settings.map((s, n) => (
                <div key={`${n} ${s.name}`} className="flex justify-between gap-4 py-1.5">
                  <dt className="min-w-0 break-words text-mute">{s.name}</dt>
                  <dd className="shrink-0 font-mono text-[0.75rem]">{s.value}</dd>
                </div>
              ))}
            </dl>
          )}
        </section>
      ))}
    </div>
  );
}

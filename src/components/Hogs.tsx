import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { Hog } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}

/** Lights, sensors, recorders and heavy antivirus that are on this PC. */
export default function Hogs({ say, log }: Props) {
  const [list, setList] = useState<Hog[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const read = () => api.hogsList().then(setList);
  useEffect(() => { read().catch(() => undefined); }, []);

  async function close(h: Hog) {
    setBusy(h.title);
    try {
      let gone = true;
      for (const e of h.exes) gone = (await api.closeProgram(e)) && gone;
      await read();
      if (gone) log(`Closed ${h.title}`);
      say(gone ? { kind: "ok", text: `${h.title} is closed until you open it, or restart the PC.` } : { kind: "info", text: `${h.title} did not close. Close it yourself by the clock on the taskbar.` });
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }
  if (!list) return null;
  return (
    <section aria-label="Programs in the way" className="card !rounded-[1.125rem] px-6 py-5">
      <div className="flex items-center justify-between gap-3">
        <h2 className="font-display text-[1.0625rem] font-semibold">Programs that can make games stutter</h2>
        <button className="btn px-4 py-2 text-[0.8125rem]" disabled={busy !== null} onClick={() => void read().catch((e) => say({ kind: "error", text: (e as Error).message }))}>Look again</button>
      </div>
      <p className="mt-1 text-sm leading-relaxed text-mute">{list.length ? "These are on your PC. Many players have no trouble with them. Close one, measure again, and you know." : "None of the known ones are on this PC."}</p>
      {list.length > 0 && (
        <ul className="mt-3 divide-y divide-white/[.06]">
          {list.map((h) => (
            <li key={h.title} className="flex flex-wrap items-center gap-x-6 gap-y-2 py-3">
              <div className="min-w-0 flex-1 basis-72">
                <div className="text-[0.875rem] font-medium">{h.title}<span className="ml-3 text-[0.75rem] font-normal" style={{ color: h.running ? "var(--color-amber)" : "var(--color-dim)" }}>{h.running ? "Running now" : "Not running"}</span></div>
                <p className="mt-0.5 text-[0.8125rem] leading-relaxed text-mute">{h.why}. {h.tip}</p>
              </div>
              {h.running && <button className="btn px-4 py-2 text-[0.8125rem]" aria-label={`Close ${h.title}`} disabled={busy !== null} onClick={() => void close(h)}>{busy === h.title ? "Closing" : "Close"}</button>}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

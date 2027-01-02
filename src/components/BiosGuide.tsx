import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { BiosGuide as Guide, BiosStep } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
}
const STATE: Record<BiosStep["state"], { text: string; color: string }> = {
  do: { text: "Worth doing", color: "var(--color-accent)" },
  look: { text: "Look yourself", color: "var(--color-amber)" },
  free: { text: "For those who like to tinker", color: "var(--color-mute)" },
  ok: { text: "Already right", color: "#8fe3b4" },
};

/** What only the BIOS can change, for exactly this PC. */
export default function BiosGuide({ say }: Props) {
  const [g, setG] = useState<Guide | null>(null);
  const [failed, setFailed] = useState("");
  const [sure, setSure] = useState(false);
  useEffect(() => {
    let gone = false;
    api.biosGuide().then((x) => !gone && setG(x)).catch((e) => !gone && setFailed((e as Error).message));
    return () => { gone = true; };
  }, []);
  const fail = (e: unknown) => say({ kind: "error", text: (e as Error).message });
  if (!g) return <section role="status" className="card !rounded-[1.125rem] px-6 py-8 text-sm text-mute">{failed || "Reading what is in your PC"}</section>;
  return (
    <>
      <section className="card !rounded-[1.125rem] px-6 py-5">
        <div className="flex flex-wrap items-center justify-between gap-5">
          <div className="min-w-0 flex-1 basis-72">
            <h2 className="font-display text-[1.0625rem] font-semibold break-words">{g.board || "Your motherboard"}</h2>
            <p className="mt-1 text-[0.8438rem] text-mute">{[g.version && `BIOS ${g.version}`, g.date && `from ${g.date}`, g.microcode && `microcode ${g.microcode}`].filter(Boolean).join(", ")}</p>
            <p className="mt-2 max-w-3xl text-sm leading-relaxed text-mute">{g.keys ? `${g.keys} Astral reads and explains, and never changes the BIOS. Take a photo of each page before you change it.` : "Astral reads and explains, and never changes the BIOS."}</p>
          </div>
          <div className="flex flex-wrap gap-2">
            {g.page && <button className="btn px-5 py-2.5 text-[0.8125rem]" onClick={() => void api.openMaker(g.page!).catch(fail)}>BIOS files from the maker</button>}
            {!sure && g.keys && <button className="btn-primary px-5 py-2.5 text-[0.8125rem]" onClick={() => setSure(true)}>Restart into the BIOS</button>}
          </div>
        </div>
        {sure && (
          <div role="alert" className="mt-4 flex flex-wrap items-center gap-3 rounded-xl border border-accent/40 px-4 py-3 text-[0.8125rem]">
            <span className="min-w-0 flex-1 basis-64">The PC restarts in a few seconds. Save your work in other programs first.</span>
            <button className="btn-primary px-4 py-2" onClick={() => void api.biosRestart().then(() => say({ kind: "info", text: "Restarting." })).catch(fail).finally(() => setSure(false))}>Restart now</button>
            <button className="btn px-4 py-2" onClick={() => setSure(false)}>Cancel</button>
          </div>
        )}
      </section>
      {g.steps.map((s) => (
        <section key={s.id} aria-label={s.title} className="card !rounded-[1.125rem] px-6 py-5">
          <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
            <h3 className="min-w-0 text-[0.9688rem] font-semibold">{s.title}</h3>
            <span className="text-[0.8125rem] font-semibold" style={{ color: STATE[s.state].color }}>{STATE[s.state].text}</span>
          </div>
          <p className="mt-1.5 max-w-4xl text-sm leading-relaxed text-mute">{s.text}</p>
          {s.path && <p className="mt-3 text-[0.8438rem]"><span className="text-dim">Usually here: </span>{s.path}</p>}
          {s.warning && <p className="mt-2 max-w-4xl text-[0.8125rem] leading-relaxed text-amber">{s.warning}</p>}
        </section>
      ))}
      {g.keys && <p className="text-[0.7812rem] leading-relaxed text-dim">Makers move settings between versions, so the names can differ a little on your board.</p>}
    </>
  );
}

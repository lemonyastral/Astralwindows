import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import Icon, { FALLBACK_TWEAK_ICON, TWEAK_ICON } from "../components/Icon";
import FpsChecks from "../components/FpsChecks";
import { CardPowerCard, MemoryCard } from "../components/FpsActions";
import Stage from "../components/Stage";
import Toggle from "../components/Toggle";
import type { Change, Finding, HardwareInfo, Listing, TweakInfo } from "../lib/types";

interface Props {
  listing: Listing;
  /** Counts up each time the dashboard asks to preselect the recommended tweaks. */
  recommend: number;
  showAdvanced: boolean;
  /** A tweak picked in the Ctrl+K search. */
  jump: { query: string; n: number };
  onJumped: () => void;
  /** Harmful settings something else left on this PC. */
  findings: Finding[];
  onRepair: (ids: string[]) => Promise<void>;
  onApply: (changes: Change[]) => Promise<boolean>;
  hw: HardwareInfo | null;
  onGames: () => void;
  /** Opens the list of programs to install. */
  onPrograms: () => void;
  onDone: (text: string) => void;
  onError: (text: string) => void;
}

/** What helps games, sorted by the part of the PC. Not a category of its own: each tweak also stays where it belongs. */
const MOST = "Most FPS";
const PARTS = [["cpu", "Processor"], ["ram", "Memory"], ["gpu", "Graphics card"]] as const;

type StateFilter = "all" | "on" | "already" | "off";
const FILTER_LABEL: Record<StateFilter, string> = { all: "All", on: "On", already: "Already on", off: "Off" };

/** What the user wants this tweak to be: a boolean for toggles, an option id for choices. */
type Want = boolean | string;

export default function Tweaks({ listing, recommend, showAdvanced, onApply, jump, onJumped, findings, onRepair, hw, onGames, onPrograms, onDone, onError }: Props) {
  const { tweaks, categories } = listing;
  const [cat, setCat] = useState("All");
  const [query, setQuery] = useState("");
  const [state, setState] = useState<StateFilter>("all");
  const [pending, setPending] = useState<Record<string, Want>>({});
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState(false);
  const search = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (recommend === 0) return;
    const next: Record<string, Want> = {};
    tweaks.filter((t) => t.kind === "toggle" && t.implemented && !t.advanced && !t.applied).forEach((t) => (next[t.id] = true));
    setPending(next);
    setCat("All");
    setQuery("");
    setState("all");
    // Only react to the button press, not to every list refresh.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [recommend]);

  useEffect(() => {
    if (jump.n === 0) return;
    setQuery(jump.query);
    setCat("All");
    setState("all");
    onJumped();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [jump.n]);

  // "/" jumps to search, like most tools people use all day.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = document.activeElement as HTMLElement | null;
      const typing = el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT");
      if (e.key === "/" && !typing) {
        e.preventDefault();
        search.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const want = (t: TweakInfo): Want => pending[t.id] ?? (t.kind === "choice" ? (t.selected ?? t.baseline ?? "") : t.applied);
  const isOn = (t: TweakInfo) => (t.kind === "choice" ? want(t) !== t.baseline : (want(t) as boolean));

  const changes = useMemo(() => {
    const out: Change[] = [];
    for (const t of tweaks) {
      if (!t.implemented || !(t.id in pending)) continue;
      const w = pending[t.id];
      if (t.kind === "choice" && typeof w === "string" && w !== t.selected) out.push({ id: t.id, option: w });
      else if (t.kind === "toggle" && typeof w === "boolean" && w !== t.applied) out.push({ id: t.id, enabled: w });
    }
    return out;
  }, [tweaks, pending]);

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase();
    return tweaks.filter((t) => {
      if (t.advanced && !showAdvanced) return false;
      if (cat === MOST ? !t.helps : cat !== "All" && t.category !== cat) return false;
      if (state === "on" && !isOn(t)) return false;
      if (state === "already" && t.origin !== "already") return false;
      if (state === "off" && isOn(t)) return false;
      if (!q) return true;
      return [t.title, t.sub, t.category, ...t.tags].some((s) => s.toLowerCase().includes(q));
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tweaks, query, cat, state, showAdvanced, pending]);

  const groups = (cat === MOST
    // Those with a measured result first.
    ? PARTS.map(([id, name]) => ({ name: name as string, items: visible.filter((t) => t.helps === id).sort((a, b) => Number(!!b.gain) - Number(!!a.gain)) }))
    : categories.map((c) => ({ name: c, items: visible.filter((t) => t.category === c) }))
  ).filter((g) => g.items.length > 0);
  const inCat = (c: string) => tweaks.filter((t) => (showAdvanced || !t.advanced) && (c === MOST ? !!t.helps : c === "All" || t.category === c)).length;
  const searching = query.trim() !== "";

  async function apply() {
    setBusy(true);
    try {
      // Backing out of the warning keeps the choices, so one of them can be changed.
      if (await onApply(changes)) setPending({});
    } finally {
      setBusy(false);
    }
  }

  async function run(work: () => Promise<unknown>) {
    setBusy(true);
    try {
      await work();
    } finally {
      setBusy(false);
    }
  }

  const already = tweaks.filter((t) => t.origin === "already").length;
  const mine = tweaks.filter((t) => t.origin === "astral").length;
  const back = tweaks.filter((t) => t.reset);

  const clearFilters = () => {
    setQuery("");
    setCat("All");
    setState("all");
  };

  return (
    <div className="flex min-h-full flex-col gap-4 px-8 pb-28">
      <Stage low title="Tweaks" sub={<>{mine + already} of {tweaks.filter((t) => t.implemented).length} are on: {mine} by Astral, {already} before Astral. Every change is saved first and can be undone.</>} />

      {back.length > 0 && (
        <Found title={back.length === 1 ? "Windows changed 1 tweak back" : `Windows changed ${back.length} tweaks back`} text="An update, another program or you turned these off after Astral turned them on." items={back.map((t) => t.title)}>
          <button className="btn-primary px-4 py-2.5 text-[0.8125rem]" disabled={busy} onClick={() => run(() => onApply(back.map((t) => ({ id: t.id, enabled: true }))))}>Turn on again</button>
          <button className="btn px-4 py-2.5 text-[0.8125rem]" disabled={busy} onClick={() => run(() => onApply(back.map((t) => ({ id: t.id, enabled: false }))))}>Leave off</button>
        </Found>
      )}
      {findings.length > 0 && (
        <Found title={findings.length === 1 ? "1 harmful setting found on this PC" : `${findings.length} harmful settings found on this PC`} text="Another tool or guide has changed these. Repair puts Windows' own values back, and can be undone." items={findings.map((f) => `${f.title}. ${f.why} (${f.details.join(", ")})`)}>
          <button className="btn-primary px-4 py-2.5 text-[0.8125rem]" disabled={busy} onClick={() => run(() => onRepair(findings.map((f) => f.id)))}>Repair</button>
        </Found>
      )}

      <div className="tweak-bar flex flex-col gap-2.5">
      <div className="flex flex-wrap items-center gap-3">
        <label className="flex min-w-[16.25rem] flex-1 items-center gap-2.5 rounded-xl border border-white/10 bg-white/[.03] px-4 py-2.5 focus-within:border-[rgba(185,156,248,.6)]">
          <Icon name="search" size={17} color="var(--color-dim)" />
          <input
            ref={search}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => e.key === "Escape" && (setQuery(""), search.current?.blur())}
            placeholder="Search tweaks   ( / )"
            aria-label="Search tweaks"
            className="w-full bg-transparent text-sm outline-none placeholder:text-dim"
          />
          {searching && (
            <button aria-label="Clear search" className="text-dim hover:text-white" onClick={() => setQuery("")}>
              <Icon name="x" size={15} />
            </button>
          )}
        </label>
        <div role="group" aria-label="Show" className="flex rounded-xl border border-white/10 bg-white/[.03] p-1">
          {(["all", "on", "already", "off"] as const).map((s) => (
            <button
              key={s}
              aria-pressed={state === s}
              onClick={() => setState(s)}
              className="rounded-lg px-3.5 py-1.5 text-[0.8125rem] font-medium transition-colors"
              style={{ background: state === s ? "rgba(185,156,248,.18)" : "transparent", color: state === s ? "#efe6ff" : "var(--color-mute)" }}
            >
              {FILTER_LABEL[s]}
            </button>
          ))}
        </div>
      </div>

      <div role="group" aria-label="Categories" className="flex flex-wrap gap-2.5">
        {["All", MOST, ...categories].map((c) => {
          const sel = cat === c;
          return (
            <button
              key={c}
              aria-pressed={sel}
              onClick={() => setCat(c)}
              className="flex items-center gap-2 rounded-full border px-3.5 py-1.5 text-[0.8125rem] font-medium transition-colors"
              style={{ background: sel ? "rgba(185,156,248,.16)" : "rgba(255,255,255,.03)", borderColor: sel ? "rgba(185,156,248,.5)" : "rgba(255,255,255,.1)", color: sel ? "#efe6ff" : "var(--color-mute)" }}
            >
              {c}
              <span className="text-xs" style={{ color: sel ? "var(--color-accent)" : "var(--color-dim)" }}>{inCat(c)}</span>
            </button>
          );
        })}
      </div>

      </div>


      {groups.length === 0 ? (
        <div className="card flex flex-col items-center gap-3 !rounded-[1.125rem] px-6 py-14 text-center">
          <Icon name="info" size={28} color="var(--color-dim)" />
          <div className="font-display text-lg font-semibold">{tweaks.length === 0 ? "No tweaks loaded" : "No tweaks match"}</div>
          <div className="max-w-sm text-sm text-mute">
            {tweaks.length === 0 ? "Windows has not answered Astral yet. Open this page again in a moment." : "Try another word, or clear the filters to see everything again."}
          </div>
          {tweaks.length > 0 && <button className="btn mt-1 px-5 py-2.5 text-sm" onClick={clearFilters}>Clear filters</button>}
        </div>
      ) : (
        groups.map((g) => {
          const open = searching || !collapsed[g.name];
          const onCount = g.items.filter(isOn).length;
          return (
            <section key={g.name} aria-label={g.name} className="flex flex-col gap-3">
              <button
                className="flex items-center gap-3 text-left"
                aria-expanded={open}
                onClick={() => setCollapsed((c) => ({ ...c, [g.name]: !c[g.name] }))}
              >
                <span className="inline-block transition-transform" style={{ transform: open ? "rotate(90deg)" : "none" }}>
                  <Icon name="chevron" size={16} color="var(--color-dim)" />
                </span>
                <span className="font-display text-[1.0625rem] font-semibold">{g.name}</span>
                <span className="text-[0.7812rem] text-dim">{g.items.length} {g.items.length === 1 ? "tweak" : "tweaks"}{onCount > 0 ? `, ${onCount} on` : ""}</span>
              </button>
              {open && (
                <div className="card tweak-list divide-y divide-white/[.06] overflow-hidden">
                  {g.items.map((t) => (
                    <TweakCard key={t.id} t={t} want={want(t)} on={isOn(t)} busy={busy} onWant={(w) => setPending((p) => ({ ...p, [t.id]: w }))} />
                  ))}
                </div>
              )}
              {open && cat === MOST && g.name === "Memory" && <MemoryCard onDone={onDone} onError={onError} />}
              {open && cat === MOST && g.name === "Graphics card" && <CardPowerCard onError={onError} />}
            </section>
          );
        })
      )}

      {cat === MOST && (
        <>
          <FpsChecks hw={hw} tweaks={tweaks} onShow={(title) => { setCat("All"); setQuery(title); }} onError={onError} />
          <section className="card flex flex-wrap items-center gap-x-6 gap-y-3 px-5 py-4">
            <div className="min-w-[18rem] flex-1">
              <h2 className="text-[0.9375rem] font-semibold">Programs for more FPS</h2>
              <p className="mt-1 text-[0.8125rem] text-mute">Tune the processor and the graphics card further than Windows can, and check that the PC stays stable. Astral installs them for you.</p>
            </div>
            <button className="btn px-5 py-2.5 text-[0.8125rem]" onClick={onPrograms}>Show programs</button>
          </section>
          <section className="card flex flex-wrap items-center gap-x-6 gap-y-3 px-5 py-4">
            <div className="min-w-[18rem] flex-1">
              <h2 className="text-[0.9375rem] font-semibold">Settings in your games</h2>
              <p className="mt-1 text-[0.8125rem] text-mute">These give more FPS than anything in Windows can. Only if you want to change them. In one test Marvel Rivals went from 98 to 172 FPS. Astral lowers them for you and can put them back.</p>
            </div>
            <button className="btn px-5 py-2.5 text-[0.8125rem]" onClick={onGames}>Open Games</button>
          </section>
        </>
      )}

      <div className="flex-1" />

      <AnimatePresence>
        {changes.length > 0 && (
          <motion.section
            initial={{ opacity: 0, y: 24 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 24 }}
            className="sticky bottom-0 z-10 flex flex-wrap items-center justify-between gap-4 rounded-[1.125rem] border border-[rgba(185,156,248,.28)] bg-[rgba(14,15,22,.96)] px-6 py-5 backdrop-blur"
          >
            <div className="flex items-center gap-3.5">
              <div className="flex h-[2.625rem] w-[2.625rem] items-center justify-center rounded-xl bg-[rgba(185,156,248,.12)]">
                <Icon name="shieldCheck" color="var(--color-accent)" />
              </div>
              <div>
                <div className="font-display text-base font-semibold">{changes.length === 1 ? "1 change ready to apply" : `${changes.length} changes ready to apply`}</div>
                <div className="mt-[0.1875rem] text-[0.7812rem] text-mute">A restore point is created before anything changes.</div>
              </div>
            </div>
            <div className="flex gap-3">
              <button className="btn px-5 py-3 text-sm font-medium" disabled={busy} onClick={() => setPending({})}>Reset</button>
              <button className="btn-primary px-6 py-3 text-sm" disabled={busy} onClick={apply}>{busy ? "Applying" : "Apply changes"}</button>
            </div>
          </motion.section>
        )}
      </AnimatePresence>
    </div>
  );
}

/** Something Astral noticed on this PC, with what to do about it. */
function Found({ title, text, items, children }: { title: string; text: string; items: string[]; children: ReactNode }) {
  return (
    <section className="card flex flex-wrap items-center gap-x-6 gap-y-3 !border-amber/35 px-5 py-4">
      <div className="min-w-[18rem] flex-1">
        <h2 className="flex items-center gap-2.5 text-[0.9375rem] font-semibold"><Icon name="alert" size={18} color="var(--color-amber)" />{title}</h2>
        <p className="mt-1 text-[0.8125rem] text-mute">{text}</p>
        <ul className="mt-2 grid gap-1 text-[0.8125rem] break-words">{items.map((i) => <li key={i}>{i}</li>)}</ul>
      </div>
      <div className="flex gap-2.5">{children}</div>
    </section>
  );
}

function TweakCard({ t, want, on, busy, onWant }: { t: TweakInfo; want: Want; on: boolean; busy: boolean; onWant: (w: Want) => void }) {
  const soon = !t.implemented;
  const lit = on && !soon;
  return (
    <div
      data-tweak={t.id}
      className="flex min-w-0 items-center gap-3.5 px-4 py-3 transition-colors hover:bg-accent/[.07]"
      style={{ boxShadow: lit ? "inset 3px 0 #d980f5" : undefined, opacity: soon ? 0.55 : 1, contentVisibility: "auto", containIntrinsicSize: "auto 5.1rem" }}
    >
      <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[0.8125rem]" style={{ background: lit ? "rgba(185,156,248,.14)" : "rgba(255,255,255,.05)" }}>
        <svg width="1.3rem" height="1.3rem" viewBox="0 0 24 24" fill="none" stroke={lit ? "#b99cf8" : "#a0a4b3"} strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={TWEAK_ICON[t.id] ?? FALLBACK_TWEAK_ICON} /></svg>
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1">
          <div className="text-[0.9375rem] font-medium">{t.title}</div>
        <div className="flex flex-wrap items-center gap-1.5">
          {soon ? (
            <span className="rounded-full border border-white/20 px-[0.5625rem] py-[0.1875rem] text-[0.75rem] text-mute">{t.unsupported_reason ? "Not on this PC" : "Coming soon"}</span>
          ) : (
            <span className="rounded-full border px-[0.5625rem] py-[0.1875rem] text-[0.75rem]" style={{ borderColor: t.advanced ? "rgba(255,194,122,.4)" : "rgba(185,156,248,.35)", color: t.advanced ? "var(--color-amber)" : "var(--color-accent)" }}>
              {t.risk ? "Can go wrong" : t.advanced ? "Advanced" : "Safe"}
            </span>
          )}
          {t.origin && !soon && (
            <span className="rounded-full border px-[0.5625rem] py-[0.1875rem] text-[0.75rem]" style={{ borderColor: t.origin === "astral" ? "rgba(217,128,245,.5)" : "rgba(143,227,176,.4)", color: t.origin === "astral" ? "#e6b3f8" : "#8fe3b0" }}>
              {t.kind === "choice" ? (t.origin === "astral" ? "Set by Astral" : "Set before Astral") : t.origin === "astral" ? "On by Astral" : "Already on"}
            </span>
          )}
          {t.reset && <span className="rounded-full border border-amber/50 px-[0.5625rem] py-[0.1875rem] text-[0.75rem] text-amber">Changed back</span>}
          {t.requires !== "none" && !soon && (
            <span className="rounded-full border border-white/15 px-[0.5625rem] py-[0.1875rem] text-[0.75rem] text-mute">{t.requires === "restart" ? "Restart needed" : "Sign-out needed"}</span>
          )}
        </div>
        </div>
        <div className="mt-[0.1875rem] text-[0.8125rem] leading-snug text-mute">{t.sub}</div>
        {t.gain && !soon && <div className="mt-1 text-[0.8125rem] leading-snug text-[#8fe3b0]">{t.gain}</div>}
        {t.risk && !soon && <div className="mt-1 text-[0.8125rem] leading-snug text-amber">{t.risk}</div>}
        {t.unsupported_reason && <div className="mt-1.5 text-[0.7812rem] leading-snug text-amber">{t.unsupported_reason}</div>}
        {t.kind === "choice" && (
          <div role="radiogroup" aria-label={t.title} className="mt-2.5 inline-flex flex-wrap rounded-lg border border-white/10 bg-white/[.03] p-[0.1875rem]">
            {t.options.map((o) => {
              const sel = want === o.id;
              return (
                <button
                  key={o.id}
                  role="radio"
                  aria-checked={sel}
                  disabled={busy || soon}
                  onClick={() => onWant(o.id)}
                  className="rounded-md px-3 py-1 text-[0.7812rem] font-medium transition-colors"
                  style={{ background: sel ? "rgba(185,156,248,.2)" : "transparent", color: sel ? "#efe6ff" : "var(--color-mute)" }}
                >
                  {o.label}
                </button>
              );
            })}
          </div>
        )}
      </div>
      {t.kind === "toggle" && <Toggle on={want === true} label={t.title} disabled={busy || soon} onChange={onWant} />}
      {t.kind === "planned" && <Toggle on={false} label={t.title} disabled onChange={() => {}} />}
    </div>
  );
}

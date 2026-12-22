import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useMemo, useRef, useState } from "react";
import Icon, { FALLBACK_TWEAK_ICON, TWEAK_ICON } from "../components/Icon";
import Toggle from "../components/Toggle";
import type { Change, Listing, TweakInfo } from "../lib/types";

interface Props {
  listing: Listing;
  /** Counts up each time the dashboard asks to preselect the recommended tweaks. */
  recommend: number;
  showAdvanced: boolean;
  /** A tweak picked in the Ctrl+K search. */
  jump: { query: string; n: number };
  onJumped: () => void;
  onApply: (changes: Change[]) => Promise<void>;
}

type StateFilter = "all" | "on" | "off";

/** What the user wants this tweak to be: a boolean for toggles, an option id for choices. */
type Want = boolean | string;

export default function Tweaks({ listing, recommend, showAdvanced, onApply, jump, onJumped }: Props) {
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
      if (cat !== "All" && t.category !== cat) return false;
      if (state === "on" && !isOn(t)) return false;
      if (state === "off" && isOn(t)) return false;
      if (!q) return true;
      return [t.title, t.sub, t.category, ...t.tags].some((s) => s.toLowerCase().includes(q));
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tweaks, query, cat, state, showAdvanced, pending]);

  const groups = categories.map((c) => ({ name: c, items: visible.filter((t) => t.category === c) })).filter((g) => g.items.length > 0);
  const inCat = (c: string) => tweaks.filter((t) => (showAdvanced || !t.advanced) && (c === "All" || t.category === c)).length;
  const searching = query.trim() !== "";

  async function apply() {
    setBusy(true);
    try {
      await onApply(changes);
      setPending({});
    } finally {
      setBusy(false);
    }
  }

  const clearFilters = () => {
    setQuery("");
    setCat("All");
    setState("all");
  };

  return (
    <div className="flex min-h-full flex-col gap-4 px-8 pt-7 pb-28">
      <motion.header initial={{ opacity: 0, y: 16 }} animate={{ opacity: 1, y: 0 }} className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="font-display text-[32px] leading-[1.1] font-semibold">Tune Windows your way</h1>
        </div>
        <div className="flex items-center gap-2.5 rounded-full border border-white/10 bg-white/[.03] px-4 py-[9px] text-[13px] text-mute">
          <Icon name="check" size={16} color="var(--color-accent)" stroke={2} />
          {tweaks.length} tweaks, no duplicates
        </div>
      </motion.header>

      <div className="tweak-bar flex flex-col gap-2.5">
      <div className="flex flex-wrap items-center gap-3">
        <label className="flex min-w-[260px] flex-1 items-center gap-2.5 rounded-xl border border-white/10 bg-white/[.03] px-4 py-2.5 focus-within:border-[rgba(157,176,255,.6)]">
          <Icon name="info" size={17} color="var(--color-dim)" />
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
          {(["all", "on", "off"] as const).map((s) => (
            <button
              key={s}
              aria-pressed={state === s}
              onClick={() => setState(s)}
              className="rounded-lg px-3.5 py-1.5 text-[13px] font-medium capitalize transition-colors"
              style={{ background: state === s ? "rgba(157,176,255,.18)" : "transparent", color: state === s ? "#e3e8ff" : "var(--color-mute)" }}
            >
              {s}
            </button>
          ))}
        </div>
      </div>

      <div role="group" aria-label="Categories" className="flex flex-wrap gap-2.5">
        {["All", ...categories].map((c) => {
          const sel = cat === c;
          return (
            <button
              key={c}
              aria-pressed={sel}
              onClick={() => setCat(c)}
              className="flex items-center gap-2 rounded-full border px-3.5 py-1.5 text-[13px] font-medium transition-colors"
              style={{ background: sel ? "rgba(157,176,255,.16)" : "rgba(255,255,255,.03)", borderColor: sel ? "rgba(157,176,255,.5)" : "rgba(255,255,255,.1)", color: sel ? "#e3e8ff" : "var(--color-mute)" }}
            >
              {c}
              <span className="text-xs" style={{ color: sel ? "var(--color-accent)" : "var(--color-dim)" }}>{inCat(c)}</span>
            </button>
          );
        })}
      </div>

      </div>

      {groups.length === 0 ? (
        <div className="card flex flex-col items-center gap-3 !rounded-[22px] px-6 py-14 text-center">
          <Icon name="info" size={28} color="var(--color-dim)" />
          <div className="font-display text-lg font-semibold">{tweaks.length === 0 ? "No tweaks loaded" : "No tweaks match"}</div>
          <div className="max-w-sm text-sm text-mute">
            {tweaks.length === 0 ? "The tweak catalogue is empty or could not be read." : "Try another word, or clear the filters to see everything again."}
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
                <span className="font-display text-[17px] font-semibold">{g.name}</span>
                <span className="text-[12.5px] text-dim">{g.items.length} tweaks{onCount > 0 ? `, ${onCount} on` : ""}</span>
              </button>
              {open && (
                <div className="grid content-start gap-2.5" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(min(100%, 380px), 1fr))" }}>
                  {g.items.map((t) => (
                    <TweakCard key={t.id} t={t} want={want(t)} on={isOn(t)} busy={busy} onWant={(w) => setPending((p) => ({ ...p, [t.id]: w }))} />
                  ))}
                </div>
              )}
            </section>
          );
        })
      )}

      <div className="flex-1" />

      <AnimatePresence>
        {changes.length > 0 && (
          <motion.section
            initial={{ opacity: 0, y: 24 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 24 }}
            className="sticky bottom-0 z-10 flex flex-wrap items-center justify-between gap-4 rounded-[22px] border border-[rgba(157,176,255,.28)] bg-[rgba(14,15,22,.96)] px-6 py-5 backdrop-blur"
          >
            <div className="flex items-center gap-3.5">
              <div className="flex h-[42px] w-[42px] items-center justify-center rounded-xl bg-[rgba(157,176,255,.12)]">
                <Icon name="shieldCheck" color="var(--color-accent)" />
              </div>
              <div>
                <div className="font-display text-base font-semibold">{changes.length === 1 ? "1 change ready to apply" : `${changes.length} changes ready to apply`}</div>
                <div className="mt-[3px] text-[12.5px] text-mute">A restore point is created before anything changes.</div>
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

function TweakCard({ t, want, on, busy, onWant }: { t: TweakInfo; want: Want; on: boolean; busy: boolean; onWant: (w: Want) => void }) {
  const soon = !t.implemented;
  const lit = on && !soon;
  return (
    <div
      className="card flex min-w-0 items-center gap-3.5 !rounded-[14px] px-4 py-3"
      style={{ borderColor: lit ? "rgba(157,176,255,.28)" : undefined, opacity: soon ? 0.55 : 1, contentVisibility: "auto", containIntrinsicSize: "auto 82px" }}
    >
      <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[13px]" style={{ background: lit ? "rgba(157,176,255,.14)" : "rgba(255,255,255,.05)" }}>
        <svg width="21" height="21" viewBox="0 0 24 24" fill="none" stroke={lit ? "#9db0ff" : "#a0a4b3"} strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={TWEAK_ICON[t.id] ?? FALLBACK_TWEAK_ICON} /></svg>
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1">
          <div className="text-[15px] font-medium">{t.title}</div>
        <div className="flex flex-wrap items-center gap-1.5">
          {soon ? (
            <span className="rounded-full border border-white/20 px-[9px] py-[3px] text-[11px] text-mute">{t.unsupported_reason ? "Not on this PC" : "Coming soon"}</span>
          ) : (
            <span className="rounded-full border px-[9px] py-[3px] text-[11px]" style={{ borderColor: t.advanced ? "rgba(255,194,122,.4)" : "rgba(157,176,255,.35)", color: t.advanced ? "var(--color-amber)" : "var(--color-accent)" }}>
              {t.advanced ? "Advanced" : "Safe"}
            </span>
          )}
          {t.requires !== "none" && !soon && (
            <span className="rounded-full border border-white/15 px-[9px] py-[3px] text-[11px] text-mute">{t.requires === "restart" ? "Restart needed" : "Sign-out needed"}</span>
          )}
        </div>
        </div>
        <div className="mt-[3px] text-[13px] leading-snug text-mute">{t.sub}</div>
        {t.unsupported_reason && <div className="mt-1.5 text-[12.5px] leading-snug text-amber">{t.unsupported_reason}</div>}
        {t.kind === "choice" && (
          <div role="radiogroup" aria-label={t.title} className="mt-2.5 inline-flex flex-wrap rounded-lg border border-white/10 bg-white/[.03] p-[3px]">
            {t.options.map((o) => {
              const sel = want === o.id;
              return (
                <button
                  key={o.id}
                  role="radio"
                  aria-checked={sel}
                  disabled={busy || soon}
                  onClick={() => onWant(o.id)}
                  className="rounded-md px-3 py-1 text-[12.5px] font-medium transition-colors"
                  style={{ background: sel ? "rgba(157,176,255,.2)" : "transparent", color: sel ? "#e3e8ff" : "var(--color-mute)" }}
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

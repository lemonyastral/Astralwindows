import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useMemo, useState } from "react";
import Icon, { FALLBACK_TWEAK_ICON, TWEAK_ICON } from "../components/Icon";
import Toggle from "../components/Toggle";
import type { TweakInfo } from "../lib/types";

interface Props {
  tweaks: TweakInfo[];
  /** Counts up each time the dashboard asks to preselect the recommended tweaks. */
  recommend: number;
  onApply: (changes: { id: string; enabled: boolean }[]) => Promise<void>;
}

const CATEGORIES = ["All", "Privacy", "Performance", "Gaming", "Appearance", "Network"];

export default function Tweaks({ tweaks, recommend, onApply }: Props) {
  const [cat, setCat] = useState("All");
  const [pending, setPending] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (recommend === 0) return;
    const next: Record<string, boolean> = {};
    tweaks.filter((t) => t.implemented && !t.advanced && !t.applied).forEach((t) => (next[t.id] = true));
    setPending(next);
    setCat("All");
    // Only react to the button press, not to every list refresh.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [recommend]);

  const desired = (t: TweakInfo) => pending[t.id] ?? t.applied;
  const changes = useMemo(
    () => tweaks.filter((t) => t.implemented && desired(t) !== t.applied).map((t) => ({ id: t.id, enabled: desired(t) })),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [tweaks, pending],
  );
  const shown = tweaks.filter((t) => cat === "All" || t.category === cat);
  const count = (c: string) => (c === "All" ? tweaks.length : tweaks.filter((t) => t.category === c).length);

  async function apply() {
    setBusy(true);
    try {
      await onApply(changes);
      setPending({});
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex min-h-full flex-col gap-6 px-8 pt-7 pb-28">
      <motion.header initial={{ opacity: 0, y: 16 }} animate={{ opacity: 1, y: 0 }} className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="eyebrow">Windows Tweaks</div>
          <h1 className="mt-1.5 font-display text-[32px] leading-[1.1] font-semibold">Tune Windows your way</h1>
        </div>
        <div className="flex items-center gap-2.5 rounded-full border border-white/10 bg-white/[.03] px-4 py-[9px] text-[13px] text-mute">
          <Icon name="check" size={16} color="var(--color-accent)" stroke={2} />
          Built for every Windows 11 version
        </div>
      </motion.header>

      <div role="group" aria-label="Categories" className="flex flex-wrap gap-2.5">
        {CATEGORIES.map((c) => {
          const sel = cat === c;
          return (
            <button
              key={c}
              aria-pressed={sel}
              onClick={() => setCat(c)}
              className="flex items-center gap-2 rounded-full border px-4 py-2.5 text-[13.5px] font-medium transition-colors"
              style={{ background: sel ? "rgba(157,176,255,.16)" : "rgba(255,255,255,.03)", borderColor: sel ? "rgba(157,176,255,.5)" : "rgba(255,255,255,.1)", color: sel ? "#e3e8ff" : "var(--color-mute)" }}
            >
              {c}
              <span className="text-xs" style={{ color: sel ? "var(--color-accent)" : "var(--color-dim)" }}>{count(c)}</span>
            </button>
          );
        })}
      </div>

      <section className="grid content-start gap-4" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(min(100%, 420px), 1fr))" }}>
        {shown.map((t, i) => {
          const on = desired(t);
          const soon = !t.implemented;
          return (
            <motion.div
              key={t.id}
              layout
              initial={{ opacity: 0, y: 14 }}
              animate={{ opacity: soon ? 0.55 : 1, y: 0 }}
              transition={{ duration: 0.45, delay: Math.min(i, 8) * 0.04 }}
              className="card flex min-w-0 items-center gap-4 !rounded-[20px] px-5 py-[18px]"
              style={{ borderColor: on && !soon ? "rgba(157,176,255,.28)" : undefined }}
            >
              <div className="flex h-11 w-11 shrink-0 items-center justify-center rounded-[13px]" style={{ background: on && !soon ? "rgba(157,176,255,.14)" : "rgba(255,255,255,.05)" }}>
                <svg width="21" height="21" viewBox="0 0 24 24" fill="none" stroke={on && !soon ? "#9db0ff" : "#a0a4b3"} strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={TWEAK_ICON[t.id] ?? FALLBACK_TWEAK_ICON} /></svg>
              </div>
              <div className="min-w-0 flex-1">
                <div className="text-[15px] font-medium">{t.title}</div>
                <div className="mt-[3px] text-[13px] leading-snug text-mute">{t.sub}</div>
                <div className="mt-[9px] flex items-center gap-2.5">
                  {soon ? (
                    <span className="rounded-full border border-white/20 px-[9px] py-[3px] text-[11px] text-mute">Coming soon</span>
                  ) : (
                    <span className="rounded-full border px-[9px] py-[3px] text-[11px]" style={{ borderColor: t.advanced ? "rgba(255,194,122,.4)" : "rgba(157,176,255,.35)", color: t.advanced ? "var(--color-amber)" : "var(--color-accent)" }}>
                      {t.advanced ? "Advanced" : "Safe"}
                    </span>
                  )}
                  <span className="text-xs text-dim">{t.category}</span>
                </div>
              </div>
              <Toggle on={on && !soon} label={t.title} disabled={soon || busy} onChange={(v) => setPending((p) => ({ ...p, [t.id]: v }))} />
            </motion.div>
          );
        })}
      </section>

      <div className="flex-1" />

      <AnimatePresence>
        {changes.length > 0 && (
          <motion.section
            initial={{ opacity: 0, y: 24 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 24 }}
            className="sticky bottom-0 flex flex-wrap items-center justify-between gap-4 rounded-[22px] border border-[rgba(157,176,255,.28)] bg-[rgba(14,15,22,.96)] px-6 py-5 backdrop-blur"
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

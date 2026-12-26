/** The row of choices under a page's title. */
export default function Tabs<T extends string>({ label, tabs, tab, onTab }: { label: string; tabs: readonly (readonly [T, string])[]; tab: T; onTab: (t: T) => void }) {
  return (
    <div role="tablist" aria-label={label} className="flex w-fit max-w-full flex-wrap rounded-xl border border-white/10 bg-panel p-1">
      {tabs.map(([id, text]) => (
        <button key={id} role="tab" aria-selected={tab === id} onClick={() => onTab(id)} className="rounded-lg px-4 py-2 text-sm font-medium whitespace-nowrap transition-colors" style={{ background: tab === id ? "rgba(185,156,248,.18)" : "transparent", color: tab === id ? "#efe6ff" : "var(--color-mute)" }}>
          {text}
        </button>
      ))}
    </div>
  );
}

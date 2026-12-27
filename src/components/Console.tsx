import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import type { LogLevel, LogLine } from "../lib/types";
import Icon from "./Icon";

const LOOK: Record<LogLevel, { mark: string; color: string }> = {
  task: { mark: "»", color: "#efe6ff" },
  change: { mark: "~", color: "#d980f5" },
  command: { mark: ">", color: "#b99cf8" },
  info: { mark: "i", color: "var(--color-mute)" },
  ok: { mark: "✓", color: "#8fe3b0" },
  warn: { mark: "!", color: "var(--color-amber)" },
  error: { mark: "×", color: "#ff9c9c" },
};
const KEEP = 2000;
const time = (t: number) => new Date(t).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });

interface Props {
  open: boolean;
  onToggle: () => void;
}

/** Shows every change and command as it happens. A panel on the right, or a narrow strip when closed. */
export default function Console({ open, onToggle }: Props) {
  const [lines, setLines] = useState<LogLine[]>([]);
  const [problems, setProblems] = useState(false);
  const [copied, setCopied] = useState(false);
  const last = useRef(0);
  const list = useRef<HTMLDivElement>(null);
  const follow = useRef(true);

  useEffect(() => {
    let alive = true;
    let running = false;
    const tick = async () => {
      if (running) return;
      running = true;
      try {
        const next = await api.consoleLines(last.current);
        if (alive && next.length) {
          last.current = next[next.length - 1].id;
          setLines((l) => [...l, ...next].slice(-KEEP));
        }
      } catch {
        /* the next look catches up */
      } finally {
        running = false;
      }
    };
    void tick();
    const id = window.setInterval(tick, open ? 300 : 1000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [open]);

  const shown = problems ? lines.filter((l) => l.level === "warn" || l.level === "error") : lines;
  const newest = lines[lines.length - 1];

  useEffect(() => {
    if (open && follow.current) list.current?.scrollTo(0, list.current.scrollHeight);
  }, [open, shown.length]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(shown.map((l) => `${time(l.t)} ${LOOK[l.level].mark} ${l.text}`).join("\n"));
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      /* the text can still be selected by hand */
    }
  }

  if (!open) {
    return (
      <button aria-label="Open the console" aria-expanded={false} title="Console (Ctrl J)" onClick={onToggle} className="console-rail flex shrink-0 flex-col items-center gap-3 border-l border-white/[.09] bg-[#0a0612] pt-[calc(var(--bar)+.75rem)] pb-4 text-mute hover:text-white">
        <Icon name="chevron" size={15} className="rotate-180" />
        <span className="text-[0.7812rem] font-semibold [writing-mode:vertical-rl]">Console</span>
        {newest && <span aria-hidden="true" className="h-2 w-2 rounded-full" style={{ background: LOOK[newest.level].color }} />}
      </button>
    );
  }

  return (
    <section aria-label="Console" className="console flex shrink-0 flex-col border-l border-white/[.09] bg-[#0a0612] pt-[var(--bar)]">
      <div className="flex items-center gap-1 border-b border-white/[.07] py-3 pr-2 pl-4">
        <h2 className="flex-1 text-[0.875rem] font-semibold">Console</h2>
        <button aria-pressed={problems} onClick={() => setProblems((v) => !v)} className="rounded-lg px-2 py-1 text-[0.75rem]" style={{ color: problems ? "var(--color-amber)" : "var(--color-mute)", background: problems ? "rgba(255,194,122,.12)" : "transparent" }}>Problems</button>
        <button onClick={copy} className="rounded-lg px-2 py-1 text-[0.75rem] text-mute hover:text-white">{copied ? "Copied" : "Copy"}</button>
        <button onClick={() => { setLines([]); void api.consoleClear(); }} className="rounded-lg px-2 py-1 text-[0.75rem] text-mute hover:text-white">Clear</button>
        <button aria-label="Close the console" aria-expanded={true} title="Close (Ctrl J)" onClick={onToggle} className="rounded-lg p-1.5 text-mute hover:text-white"><Icon name="x" size={15} /></button>
      </div>
      <div
        ref={list}
        role="log"
        tabIndex={0}
        onScroll={(e) => { const el = e.currentTarget; follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24; }}
        className="console-text min-h-0 flex-1 overflow-y-auto px-4 py-3 select-text"
      >
        {shown.length === 0 && <div className="py-3 text-dim">{problems ? "No problems." : "Nothing has happened yet. Turn a tweak on and follow it here."}</div>}
        {shown.map((l) => <Row key={l.id} l={l} />)}
      </div>
    </section>
  );
}

function Row({ l }: { l: LogLine }) {
  const look = LOOK[l.level];
  if (l.level === "task") {
    return (
      <div className="mt-4 mb-1 border-t border-white/[.07] pt-3 first:mt-0 first:border-0">
        <div className="font-sans text-[0.8125rem] font-semibold break-words" style={{ color: look.color }}>{l.text}</div>
        <div className="text-[0.75rem] text-dim">{time(l.t)}</div>
      </div>
    );
  }
  // "place\name: old -> new" reads best as the name and its values, with the long place below.
  const change = l.level === "change" ? /^(.*)\\([^\\]+): (.*) -> (.*)$/s.exec(l.text) : null;
  return (
    <div className="flex gap-2 py-0.5" style={{ color: look.color }}>
      <span className="w-3 shrink-0 text-center" aria-hidden="true">{look.mark}</span>
      {change ? (
        <span className="min-w-0 [overflow-wrap:anywhere]">
          {change[2]}: {change[3]} {"->"} {change[4]}
          <span className="block text-dim">{change[1]}</span>
        </span>
      ) : (
        <span className="min-w-0 whitespace-pre-wrap [overflow-wrap:anywhere]">{l.text}</span>
      )}
    </div>
  );
}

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

/** Shows every change and command as it happens. Always one line at the bottom, more when opened. */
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

  return (
    <section aria-label="Console" className="flex shrink-0 flex-col border-t border-white/[.09] bg-[#0a0612]">
      <div className="flex items-center gap-2 px-4 py-1.5">
        <button aria-expanded={open} onClick={onToggle} className="flex min-w-0 flex-1 items-center gap-2.5 text-left text-[0.7812rem]">
          <span className="inline-block transition-transform" style={{ transform: open ? "rotate(90deg)" : "rotate(-90deg)" }}>
            <Icon name="chevron" size={14} color="var(--color-dim)" />
          </span>
          <span className="shrink-0 font-semibold">Console</span>
          {!open && newest && <span className="console-text min-w-0 flex-1 truncate" style={{ color: LOOK[newest.level].color }}>{newest.text}</span>}
        </button>
        {open ? (
          <>
            <button aria-pressed={problems} onClick={() => setProblems((v) => !v)} className="rounded-lg px-2.5 py-1 text-[0.75rem]" style={{ color: problems ? "var(--color-amber)" : "var(--color-mute)", background: problems ? "rgba(255,194,122,.12)" : "transparent" }}>Only problems</button>
            <button onClick={copy} className="rounded-lg px-2.5 py-1 text-[0.75rem] text-mute hover:text-white">{copied ? "Copied" : "Copy"}</button>
            <button onClick={() => { setLines([]); void api.consoleClear(); }} className="rounded-lg px-2.5 py-1 text-[0.75rem] text-mute hover:text-white">Clear</button>
          </>
        ) : (
          <kbd className="rounded-md border border-white/15 px-1.5 text-[0.75rem] text-dim">Ctrl J</kbd>
        )}
      </div>
      {open && (
        <div
          ref={list}
          role="log"
          tabIndex={0}
          onScroll={(e) => { const el = e.currentTarget; follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24; }}
          className="console-text h-[clamp(9rem,30vh,20rem)] overflow-y-auto px-4 pb-3 select-text"
        >
          {shown.length === 0 && <div className="py-3 text-dim">{problems ? "No problems." : "Nothing has happened yet. Turn a tweak on and follow it here."}</div>}
          {shown.map((l) => (
            <div key={l.id} className={`flex gap-3 ${l.level === "task" ? "mt-2 font-semibold" : ""}`} style={{ color: LOOK[l.level].color }}>
              <span className="shrink-0 font-normal text-dim">{time(l.t)}</span>
              <span className="w-3 shrink-0 text-center" aria-hidden="true">{LOOK[l.level].mark}</span>
              <span className="min-w-0 break-words whitespace-pre-wrap">{l.text}</span>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

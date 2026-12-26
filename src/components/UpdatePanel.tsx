import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { Update } from "../lib/types";
import Logo from "./Logo";

interface Props {
  open: boolean;
  update: Update | null;
  current: string;
  /** Only comes back with an error: Astral closes when the installer starts. */
  onInstall: () => Promise<void>;
  onClose: () => void;
}

const mb = (n: number) => (n / 1_048_576).toFixed(1);

/** GitHub's notes without its markup. Only headings, list rows and plain lines are used. */
function Notes({ text }: { text: string }) {
  const lines = text.split(/\r?\n/).map((l) => l.trim()).filter(Boolean).slice(0, 60);
  if (lines.length === 0) return <p className="text-mute">No notes were written for this version.</p>;
  return lines.map((l, i) => {
    const plain = l.replace(/^#+\s*|^[-*]\s+/, "").replace(/\*\*|`/g, "").replace(/\[([^\]]+)\]\([^)]+\)/g, "$1");
    if (/^#/.test(l)) return <h3 key={i} className="mt-3 font-semibold text-ink first:mt-0">{plain}</h3>;
    if (/^[-*]\s/.test(l)) return <div key={i} className="flex gap-2.5"><span aria-hidden="true" className="mt-[.5em] h-[.3125rem] w-[.3125rem] shrink-0 rounded-full bg-accent" />{plain}</div>;
    return <p key={i}>{plain}</p>;
  });
}

export default function UpdatePanel({ open, update, current, onInstall, onClose }: Props) {
  const [busy, setBusy] = useState(false);
  const [bytes, setBytes] = useState(0);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!busy) return;
    const id = window.setInterval(() => void api.updateProgress().then(setBytes).catch(() => {}), 150);
    return () => window.clearInterval(id);
  }, [busy]);

  useEffect(() => {
    if (!open || busy) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, busy, onClose]);

  async function install() {
    setError("");
    setBytes(0);
    setBusy(true);
    try {
      await onInstall();
    } catch (e) {
      setError((e as Error).message);
      setBusy(false);
    }
  }

  const part = update?.bytes ? Math.min(1, bytes / update.bytes) : 0;
  const done = part >= 1;

  return (
    <AnimatePresence>
      {open && update && (
        <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} onMouseDown={() => !busy && onClose()} className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-6 backdrop-blur-sm">
          <motion.div
            role="dialog"
            aria-modal="true"
            aria-label="New update"
            initial={{ y: 18, scale: 0.97 }}
            animate={{ y: 0, scale: 1 }}
            exit={{ y: 10, opacity: 0 }}
            onMouseDown={(e) => e.stopPropagation()}
            className="flex max-h-full w-[min(32rem,92vw)] flex-col overflow-hidden rounded-2xl border border-accent/30 bg-[#140f1f] shadow-[0_1.875rem_5.625rem_rgba(0,0,0,.7)]"
          >
            <div className="flex items-center gap-4 px-6 pt-6">
              <Logo size={54} />
              <div>
                <h2 className="font-display text-[1.375rem] font-bold">New update</h2>
                <div className="mt-0.5 text-[.8125rem] text-mute">Version {current} to <b className="text-ink">{update.version}</b>{update.bytes > 0 && <> · {mb(update.bytes)} MB from GitHub</>}</div>
              </div>
            </div>
            <div className="mx-6 mt-5 flex min-h-0 flex-col gap-1.5 overflow-y-auto rounded-xl border border-white/[.08] bg-black/20 px-4 py-3.5 text-[.8438rem] leading-relaxed text-mute">
              <Notes text={update.notes} />
            </div>
            <div className="flex flex-col gap-3 px-6 pt-5 pb-6">
              {busy ? (
                <div role="status">
                  <div className="mb-2 flex justify-between text-[.8125rem]">
                    <span>{done ? "Installing. Astral closes and opens again" : "Downloading"}</span>
                    <span className="tabular-nums text-mute">{mb(bytes)} of {mb(update.bytes)} MB</span>
                  </div>
                  <div className="h-2 overflow-hidden rounded-full bg-white/10">
                    <motion.div className="h-full rounded-full bg-[linear-gradient(90deg,#b99cf8,#d980f5,#f2c14e)]" animate={{ width: `${part * 100}%` }} transition={{ duration: 0.2 }} />
                  </div>
                </div>
              ) : (
                <>
                  {error && <p role="alert" className="text-[.8125rem] text-amber">{error}</p>}
                  <div className="flex gap-3">
                    <button autoFocus className="btn-primary flex-1 py-2.5" onClick={install}>{error ? "Try again" : "Update now"}</button>
                    <button className="btn px-6 py-2.5" onClick={onClose}>Later</button>
                  </div>
                  <p className="text-[.75rem] text-dim">Your tweaks, settings and undo history stay. The file is checked against GitHub's checksum before it is started.</p>
                </>
              )}
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

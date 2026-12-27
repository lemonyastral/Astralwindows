import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState, type ReactNode } from "react";
import { api, inTauri } from "../lib/api";

/** Takes the place of Windows' own grey title bar: move the window here, double-click to fill the screen. */
export default function WindowBar() {
  const [max, setMax] = useState(false);
  const [full, setFull] = useState(false);

  useEffect(() => {
    if (!inTauri) return;
    const w = getCurrentWindow();
    const look = () => {
      w.isMaximized().then(setMax).catch(() => {});
      w.isFullscreen().then(setFull).catch(() => {});
    };
    look();
    window.addEventListener("resize", look);
    return () => window.removeEventListener("resize", look);
  }, []);

  const act = (work: (w: ReturnType<typeof getCurrentWindow>) => Promise<void>) => () => {
    if (inTauri) void work(getCurrentWindow()).catch(() => {});
  };
  return (
    <div className="window-bar" data-tauri-drag-region={full ? undefined : ""}>
      <Press label="Minimize" onClick={act((w) => w.minimize())}><path d="M1 5.5h8" /></Press>
      <Press label={max || full ? "Restore" : "Maximize"} onClick={act((w) => (full ? api.toggleFullscreen() : w.toggleMaximize()))}>
        {max || full ? <path d="M3 3V1.5h5.5V7H7M1.5 3H7v5.5H1.5z" /> : <path d="M1.5 1.5h7v7h-7z" />}
      </Press>
      <Press label="Close window" close onClick={act((w) => w.close())}><path d="M1.5 1.5l7 7M8.5 1.5l-7 7" /></Press>
    </div>
  );
}

function Press({ label, close, onClick, children }: { label: string; close?: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button aria-label={label} title={label} tabIndex={-1} onClick={onClick} data-close={close ? "" : undefined}>
      <svg width=".6875rem" height=".6875rem" viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1" strokeLinejoin="round" strokeLinecap="round" aria-hidden="true">{children}</svg>
    </button>
  );
}

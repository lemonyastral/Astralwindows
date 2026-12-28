import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useRef, useState } from "react";
import { core, startCore } from "../lib/core3d";
import Icon from "./Icon";

export type Sequence = "start" | "stop" | "undo" | null;

interface Props {
  load: number | null;
  temp: number | null;
  game: boolean;
  still: boolean;
  sequence: Sequence;
  steps: string[];
  children: React.ReactNode;
}

const TITLE = { start: "Game Mode starting", stop: "Back to normal", undo: "Everything back as it was" };

/** The space behind the pages, with the 3D logo, and the full-window sequence for Game Mode and Undo. */
export default function Space({ load, temp, game, still, sequence, steps, children }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [flat, setFlat] = useState(false);

  useEffect(() => {
    try {
      return startCore(canvas.current!, box.current!);
    } catch {
      // No usable WebGL, for example in a virtual machine: the pages show the flat logo.
      core.failed = true;
      setFlat(true);
    }
  }, []);

  useEffect(() => {
    if (load !== null) core.load = load;
    if (temp !== null) core.temp = temp;
  }, [load, temp]);

  // Nothing is drawn while another program is in front, such as a game with Astral on a second screen.
  useEffect(() => {
    const check = () => {
      core.still = still || matchMedia("(prefers-reduced-motion: reduce)").matches;
      core.resting = sequence === null && !document.hasFocus();
      core.dirty();
    };
    check();
    window.addEventListener("focus", check);
    window.addEventListener("blur", check);
    return () => {
      window.removeEventListener("focus", check);
      window.removeEventListener("blur", check);
    };
  }, [still, sequence]);

  useEffect(() => {
    core.launch = sequence !== null;
    core.warp = sequence === "start" ? 1 : sequence ? 0.45 : 0;
    core.rest = game ? 0.55 : 0;
    core.energy = sequence ? 1 : core.rest;
    if (sequence) {
      core.spin += Math.PI * (sequence === "start" ? 6 : sequence === "stop" ? -2 : -6);
      core.pulse(0.6);
      const timers = steps.map((_, i) => window.setTimeout(() => core.pulse(0.45), 420 * (i + 1)));
      return () => {
        timers.forEach(window.clearTimeout);
        core.pulse(1.3);
      };
    }
    core.dirty();
    // Steps never change while a sequence plays.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sequence, game]);

  return (
    <div ref={box} className="relative min-h-0 min-w-0 flex-1 overflow-hidden" data-flat={flat ? "" : undefined}>
      <canvas ref={canvas} aria-hidden="true" className="absolute inset-0 h-full w-full" />
      <motion.div className="absolute inset-0" animate={sequence ? { opacity: 0, scale: 0.96 } : { opacity: 1, scale: 1, transitionEnd: { transform: "none" } }} transition={{ duration: 0.4 }} style={{ pointerEvents: sequence ? "none" : undefined }}>
        {children}
      </motion.div>
      <AnimatePresence>
        {sequence && (
          <motion.div role="status" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.3 }} className="absolute inset-0 grid content-end justify-items-center gap-4 bg-linear-to-t from-[rgba(8,5,14,.9)] from-10% to-transparent to-50% px-4 pb-[7%] text-center">
            <h1>{TITLE[sequence]}</h1>
            <ul className="grid gap-2 text-[.9375rem] text-mute">
              {steps.map((s, i) => (
                <motion.li key={s} initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: 0.42 * (i + 1) }} className="flex items-center justify-center gap-2">
                  <Icon name="check" size={16} color="var(--color-gold)" stroke={2.2} />
                  {s}
                </motion.li>
              ))}
            </ul>
          </motion.div>
        )}
      </AnimatePresence>
      {!still && <motion.div key={sequence ?? "none"} aria-hidden="true" className="pointer-events-none absolute inset-0 bg-[radial-gradient(circle,#fff,rgba(233,184,255,.4)_30%,transparent_65%)]" initial={{ opacity: 0 }} animate={{ opacity: sequence ? [0, 0, 0.7, 0] : 0 }} transition={{ duration: 2.5, times: [0, 0.72, 0.84, 1] }} />}
    </div>
  );
}

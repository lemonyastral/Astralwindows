import { useLayoutEffect, useRef } from "react";
import { core } from "../lib/core3d";
import Logo from "./Logo";

interface Props {
  title: React.ReactNode;
  sub?: React.ReactNode;
  /** A shorter stage, for pages where the list matters more than the logo. */
  low?: boolean;
  children?: React.ReactNode;
}

/** The top of a page: its title and main button, and the empty box the 3D logo flies to. */
export default function Stage({ title, sub, low, children }: Props) {
  const slot = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    core.target = slot.current;
    core.dirty();
  });
  return (
    <header className={`stage ${low ? "low" : ""}`}>
      <div className="flex flex-col items-start gap-3">
        <h1>{title}</h1>
        {sub && <p className="max-w-[44ch] text-[.9375rem] leading-relaxed text-balance text-mute">{sub}</p>}
        {children && <div className="mt-1 flex flex-wrap items-center gap-3">{children}</div>}
      </div>
      <div ref={slot} aria-hidden="true" className="stage-slot">
        <div className="flat-logo"><Logo size={low ? 150 : 230} /></div>
      </div>
    </header>
  );
}

import { useEffect, useRef } from "react";

/** A slow star field behind the app. While Game Mode is on it jumps to warp speed. */
export default function Starfield({ warp, still }: { warp: boolean; still: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const warping = useRef(warp);
  warping.current = warp;

  useEffect(() => {
    const el = canvas.current;
    const ctx = el?.getContext("2d");
    if (!el || !ctx) return;
    const calm = still || window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const spawn = () => ({ x: Math.random() * 2 - 1, y: Math.random() * 2 - 1, z: Math.random() * 0.9 + 0.1 });
    const stars = Array.from({ length: 220 }, spawn);
    let speed = 0.0004;
    let frame = 0;
    const draw = () => {
      const w = (el.width = el.clientWidth);
      const h = (el.height = el.clientHeight);
      speed += ((warping.current && !calm ? 0.007 : 0.0004) - speed) * 0.04;
      for (const s of stars) {
        const before = s.z;
        if (!calm) s.z -= speed;
        if (s.z <= 0.05) Object.assign(s, spawn(), { z: 1 });
        const at = (z: number) => [w / 2 + (s.x / z) * w * 0.3, h / 2 + (s.y / z) * h * 0.3] as const;
        const [x, y] = at(s.z);
        const [px, py] = at(Math.min(1, Math.max(before, s.z) + speed * 8));
        ctx.strokeStyle = `rgba(214,196,255,${Math.min(0.75, (1.1 - s.z) * 0.7)})`;
        ctx.lineWidth = s.z < 0.35 ? 1.6 : 1;
        ctx.lineCap = "round";
        ctx.beginPath();
        ctx.moveTo(calm ? x : px, calm ? y : py);
        ctx.lineTo(x + 0.6, y);
        ctx.stroke();
      }
      if (!calm) frame = requestAnimationFrame(draw);
    };
    draw();
    return () => cancelAnimationFrame(frame);
  }, [still]);

  return <canvas ref={canvas} aria-hidden="true" className="pointer-events-none absolute inset-0 h-full w-full" />;
}

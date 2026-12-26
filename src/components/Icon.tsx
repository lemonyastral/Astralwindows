const PATHS = {
  dashboard: "M4 13h6V4H4zM14 4h6v5h-6zM14 13h6v7h-6zM4 17h6v3H4z",
  sliders: "M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1M15 4v4M9 10v4M17 16v4",
  grid: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM17 14v6M14 17h6",
  gamepad: "M7 7h10a5 5 0 0 1 4.8 6.3l-.9 3.2a2.4 2.4 0 0 1-4.2.8L15 15H9l-1.7 2.3a2.4 2.4 0 0 1-4.2-.8l-.9-3.2A5 5 0 0 1 7 7zM8 10v3M6.500 11.500h3M15.500 10.500h.01M17.500 12.500h.01",
  trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6",
  power: "M12 3v9M6.3 6.8a8 8 0 1 0 11.4 0",
  wifi: "M2 9a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01",
  chart: "M3 3v18h18M7 15l4-5 3 3 5-7",
  cog: "M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7zM12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2",
  shield: "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z",
  shieldCheck: "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6zM9 12l2 2 4-4",
  bolt: "M13 2L4 14h7l-1 8 9-12h-7z",
  plus: "M12 5v14M5 12h14",
  check: "M5 12.5l4.5 4.5L19 7.5",
  chevron: "M9 6l6 6-6 6",
  cpu: "M7 7h10v10H7zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4",
  ram: "M3 8h18v8H3zM7 12v1M11 12v1M15 12v1M7 16v3M12 16v3M17 16v3",
  monitor: "M4 5h16v11H4zM8 20h8M12 16v4",
  x: "M6 6l12 12M18 6L6 18",
  search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l5 5",
  info: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v5M12 8h.01",
  alert: "M12 3l10 18H2zM12 10v5M12 18h.01",
  sparkle: "M12 3l1.8 4.6L18 9l-4.2 1.4L12 15l-1.8-4.6L6 9l4.2-1.4zM18 15l.8 2 2 .8-2 .8-.8 2-.8-2-2-.8 2-.8z",
  download: "M12 4v11M7.5 11l4.5 4.5 4.5-4.5M5 20h14",
  undo: "M9 7L4 12l5 5M4 12h11a5 5 0 0 1 0 10h-3",
} as const;

export type IconName = keyof typeof PATHS;

export default function Icon({ name, size = 20, color = "currentColor", stroke = 1.7, className = "" }: { name: IconName; size?: number; color?: string; stroke?: number; className?: string }) {
  return (
    <svg width={`${size / 16}rem`} height={`${size / 16}rem`} className={`shrink-0 ${className}`} viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth={stroke} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={PATHS[name]} />
    </svg>
  );
}

/** Icon per tweak id. Falls back to a slider icon. */
export const TWEAK_ICON: Record<string, string> = {
  telemetry: PATHS.shield,
  "advertising-id": PATHS.monitor,
  "recall-copilot": "M12 3l1.8 4.6L18 9l-4.2 1.4L12 15l-1.8-4.6L6 9l4.2-1.4zM18 15l.8 2 2 .8-2 .8-.8 2-.8-2-2-.8 2-.8z",
  "ultimate-power-plan": PATHS.bolt,
  "visual-effects": "M3 12s3.5-7 9-7 9 7 9 7-3.5 7-9 7-9-7-9-7zM12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z",
  "pause-services": "M4 6h16v5H4zM4 13h16v5H4zM7.5 8.5h.01M7.5 15.5h.01",
  "mouse-acceleration": "M12 3a6 6 0 0 1 6 6v6a6 6 0 0 1-12 0V9a6 6 0 0 1 6-6zM12 3v7",
  "game-priority": "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 2v5M12 17v5M2 12h5M17 12h5",
  "game-bar-capture": "M7 9h10a4 4 0 0 1 4 4v1a3 3 0 0 1-5.2 2L14 14h-4l-1.8 2A3 3 0 0 1 3 14v-1a4 4 0 0 1 4-4zM8 11v2M7 12h2M16 12h.01M18 13h.01",
  "taskbar-alignment":
   "M3 5h18v14H3zM3 15h18M7 17.5h.01M11 17.5h2",
  "network-latency": "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2",
  "telemetry-tasks": "M5 5h14v15H5zM5 10h14M9 3v4M15 3v4",
  hibernation: "M19 14a8 8 0 0 1-9-10 8.5 8.5 0 1 0 9 10z",
  "gpu-scheduling": PATHS.cpu,
  "windows-game-mode": PATHS.bolt,
  "power-throttling": "M3 17a9 9 0 1 1 18 0M12 17l5-6",
  "menu-delay": "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2",
};
export const FALLBACK_TWEAK_ICON = PATHS.sliders;

import type { AppInfo, Listing, OptionInfo, Requires, RestoreOutcome, Stats, TweakInfo } from "./types";

/** True inside the real Astral window. In a plain browser we serve demo data so the UI can be developed anywhere. */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : (e as Error)?.message ?? String(e));
  }
}

// ---------- demo data (browser only) ----------
// Only used when the interface runs in a plain browser. It mimics a large catalogue so the layout can be judged at scale.
const CATS = ["Privacy", "Performance", "Gaming", "Appearance", "Network"];
const base: [string, string, string, string, boolean, Requires, TweakInfo["kind"]][] = [
  ["telemetry", "Disable telemetry", "Limits diagnostic data sent to Microsoft", "Privacy", false, "none", "toggle"],
  ["advertising-id", "Remove advertising ID", "No personalised ads inside apps", "Privacy", false, "none", "toggle"],
  ["recall-copilot", "Disable Recall and Copilot", "No AI indexing running in the background", "Privacy", false, "signout", "toggle"],
  ["ultimate-power-plan", "Ultimate Performance power plan", "Keeps the CPU at full speed", "Performance", false, "none", "toggle"],
  ["visual-effects", "Reduce visual effects", "Snappier menus and windows", "Performance", false, "none", "planned"],
  ["pause-services", "Pause unused services", "Frees memory and CPU time", "Performance", true, "none", "planned"],
  ["menu-delay", "Menu open delay", "How long Windows waits before opening a menu", "Performance", false, "signout", "choice"],
  ["mouse-acceleration", "Disable mouse acceleration", "Raw, consistent aim", "Gaming", false, "signout", "toggle"],
  ["game-priority", "Prioritise game processes", "Gives your game more CPU time", "Gaming", false, "none", "planned"],
  ["game-bar-capture", "Turn off Xbox Game Bar capture", "Stops background game recording", "Gaming", true, "signout", "toggle"],
  ["taskbar-alignment", "Taskbar alignment", "Left-aligned or centered icons", "Appearance", false, "signout", "choice"],
  ["dns-servers", "Faster DNS servers", "Switches to Cloudflare 1.1.1.1", "Network", false, "none", "planned"],
  ["network-latency", "Lower network latency", "Turns off packet batching", "Network", true, "none", "planned"],
];
const choiceOptions: Record<string, { options: OptionInfo[]; baseline: string }> = {
  "menu-delay": { options: [{ id: "default", label: "Default" }, { id: "fast", label: "Fast" }, { id: "instant", label: "Instant" }], baseline: "default" },
  "taskbar-alignment": { options: [{ id: "center", label: "Center" }, { id: "left", label: "Left" }], baseline: "center" },
};
const mk = (id: string, title: string, sub: string, category: string, advanced: boolean, requires: Requires, kind: TweakInfo["kind"]): TweakInfo => {
  const c = choiceOptions[id];
  return {
    id, title, sub, category, advanced, requires, note: null, tags: [], kind,
    options: c?.options ?? [], selected: c?.baseline ?? null, baseline: c?.baseline ?? null,
    implemented: kind !== "planned", applied: false,
  };
};
const demoTweaks: TweakInfo[] = [
  ...base.map((b) => mk(...b)),
  ...Array.from({ length: 107 }, (_, i) => mk(`demo-${i}`, `Demo tweak ${i + 1}`, "Placeholder to test the layout with a long list", CATS[i % CATS.length], i % 7 === 0, i % 5 === 0 ? "restart" : "none", "toggle")),
];
let demoGame = false;
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const demoListing = (): Listing => ({ categories: CATS, tweaks: demoTweaks.map((t) => ({ ...t })) });

export const api = {
  async appInfo(): Promise<AppInfo> {
    if (inTauri) return call("app_info");
    return { version: "0.1.0", is_admin: true, os: "Windows 11 (demo data)", journal_path: "%APPDATA%\\AstralWindowsTool\\journal.json" };
  },
  async listTweaks(): Promise<Listing> {
    if (inTauri) return call("list_tweaks");
    return demoListing();
  },
  async setTweak(id: string, enabled: boolean): Promise<Listing> {
    if (inTauri) return call("set_tweak", { id, enabled });
    await wait(120);
    const t = demoTweaks.find((x) => x.id === id);
    if (t) t.applied = enabled;
    return demoListing();
  },
  async setChoice(id: string, option: string): Promise<Listing> {
    if (inTauri) return call("set_choice", { id, option });
    await wait(120);
    const t = demoTweaks.find((x) => x.id === id);
    if (t) {
      t.selected = option;
      t.applied = option !== t.baseline;
    }
    return demoListing();
  },
  async createRestorePoint(): Promise<RestoreOutcome> {
    if (inTauri) return call("create_restore_point");
    await wait(600);
    return { created: true, message: "Restore point created." };
  },
  async gameModeStatus(): Promise<boolean> {
    if (inTauri) return call("game_mode_status");
    return demoGame;
  },
  async gameMode(active: boolean): Promise<boolean> {
    if (inTauri) return call("game_mode", { active });
    await wait(400);
    demoGame = active;
    return demoGame;
  },
  async revertAll(): Promise<string[]> {
    if (inTauri) return call("revert_all");
    await wait(400);
    demoTweaks.forEach((t) => {
      t.applied = false;
      t.selected = t.baseline;
    });
    demoGame = false;
    return [];
  },
  async stats(): Promise<Stats> {
    if (inTauri) return call("system_stats");
    const j = (n: number) => n + (Math.random() - 0.5) * 6;
    return { cpu: Math.max(2, j(14)), mem_used_gb: 6.1, mem_total_gb: 16, latency_ms: Math.round(j(11)) };
  },
};

import type { AppInfo, RestoreOutcome, Stats, TweakInfo } from "./types";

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
const demoTweaks: TweakInfo[] = [
  ["telemetry", "Disable telemetry", "Limits diagnostic data sent to Microsoft", "Privacy", false, true],
  ["ads", "Remove advertising ID", "No personalised ads inside apps", "Privacy", false, true],
  ["recall", "Disable Recall and Copilot", "No AI indexing running in the background", "Privacy", false, true],
  ["power", "Ultimate Performance power plan", "Keeps the CPU at full speed", "Performance", false, true],
  ["visual", "Reduce visual effects", "Snappier menus and windows", "Performance", false, false],
  ["services", "Pause unused services", "Frees memory and CPU time", "Performance", true, false],
  ["mouse", "Disable mouse acceleration", "Raw, consistent aim", "Gaming", false, true],
  ["prio", "Prioritise game processes", "Gives your game more CPU time", "Gaming", false, false],
  ["gamebar", "Turn off Xbox Game Bar capture", "Stops background game recording", "Gaming", true, true],
  ["taskbar", "Classic taskbar layout", "Left-aligned icons, no widgets", "Appearance", false, false],
  ["dns", "Faster DNS servers", "Switches to Cloudflare 1.1.1.1", "Network", false, false],
  ["latency", "Lower network latency", "Turns off packet batching", "Network", true, false],
].map(([id, title, sub, category, advanced, implemented]) => ({
  id: id as string, title: title as string, sub: sub as string, category: category as string,
  advanced: advanced as boolean, note: null, implemented: implemented as boolean, applied: false,
}));
let demoGame = false;
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export const api = {
  async appInfo(): Promise<AppInfo> {
    if (inTauri) return call("app_info");
    return { version: "0.1.0", is_admin: true, os: "Windows 11 (demo data)" };
  },
  async listTweaks(): Promise<TweakInfo[]> {
    if (inTauri) return call("list_tweaks");
    return demoTweaks.map((t) => ({ ...t }));
  },
  async setTweak(id: string, enabled: boolean): Promise<TweakInfo[]> {
    if (inTauri) return call("set_tweak", { id, enabled });
    await wait(250);
    const t = demoTweaks.find((x) => x.id === id);
    if (t) t.applied = enabled;
    return demoTweaks.map((x) => ({ ...x }));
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
    demoTweaks.forEach((t) => (t.applied = false));
    demoGame = false;
    return [];
  },
  async stats(): Promise<Stats> {
    if (inTauri) return call("system_stats");
    const j = (n: number) => n + (Math.random() - 0.5) * 6;
    return { cpu: Math.max(2, j(14)), mem_used_gb: 6.1, mem_total_gb: 16, latency_ms: Math.round(j(11)) };
  },
};

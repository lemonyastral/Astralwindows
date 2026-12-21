import type { AppInfo, BenchResult, AppItem, NetworkInfo, RemoveReport, StartupItem, BackupInfo, CleanReport, HardwareInfo, JunkItem, Listing, LiveHardware, OptionInfo, RegCleanReport, RegIssue, Requires, RestoreOutcome, Stats, TweakInfo } from "./types";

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
    implemented: kind !== "planned", unsupported_reason: null, applied: false,
  };
};
const demoTweaks: TweakInfo[] = [
  ...base.map((b) => mk(...b)),
  ...Array.from({ length: 107 }, (_, i) => mk(`demo-${i}`, `Demo tweak ${i + 1}`, "Placeholder to test the layout with a long list", CATS[i % CATS.length], i % 7 === 0, i % 5 === 0 ? "restart" : "none", "toggle")),
];

// Sample data for the browser preview of the cleaner pages.
const demoJunk: JunkItem[] = [
  { id: "user-temp", title: "Your temporary files", sub: "Leftovers from apps and installers", group: "Windows", files: 1243, bytes: 1_840_000_000 },
  { id: "windows-temp", title: "Windows temporary files", sub: "System-wide temp folder", group: "Windows", files: 312, bytes: 210_000_000 },
  { id: "thumbnail-cache", title: "Thumbnail cache", sub: "Picture previews, rebuilt when needed", group: "Windows", files: 6, bytes: 96_000_000 },
  { id: "update-cache", title: "Windows Update downloads", sub: "Already installed update files", group: "Windows", files: 88, bytes: 3_200_000_000 },
  { id: "recycle-bin", title: "Recycle Bin", sub: "Deleted files waiting to be removed for good", group: "Windows", files: 41, bytes: 720_000_000 },
  { id: "shader-cache", title: "Graphics shader caches", sub: "DirectX, NVIDIA and AMD caches, rebuilt by your games", group: "Gaming", files: 904, bytes: 1_100_000_000 },
  { id: "chrome-cache", title: "Google Chrome cache", sub: "Cached pages and images. Passwords and history are kept", group: "Browsers", files: 5120, bytes: 940_000_000 },
  { id: "edge-cache", title: "Microsoft Edge cache", sub: "Cached pages and images. Passwords and history are kept", group: "Browsers", files: 0, bytes: 0 },
];
const demoIssues: RegIssue[] = [
  { id: "startup|HKCU|Run|OldUpdater", check: "startup", hive: "HKCU", key: "Software\\Microsoft\\Windows\\CurrentVersion\\Run", value: "OldUpdater", missing: "C:\\Program Files\\OldApp\\updater.exe" },
  { id: "app-paths|HKLM|gone.exe|", check: "app-paths", hive: "HKLM", key: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\gone.exe", value: null, missing: "C:\\Games\\Gone\\gone.exe" },
  { id: "uninstall|HKLM|Broken|", check: "uninstall", hive: "HKLM", key: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Broken", value: null, missing: "C:\\Program Files\\Broken\\unins000.exe" },
  { id: "mui-cache|HKCU|a|1", check: "mui-cache", hive: "HKCU", key: "MuiCache", value: "C:\\Old\\tool.exe.FriendlyAppName", missing: "C:\\Old\\tool.exe" },
  { id: "shared-dlls|HKLM|x|1", check: "shared-dlls", hive: "HKLM", key: "SharedDLLs", value: "C:\\Old\\helper.dll", missing: "C:\\Old\\helper.dll" },
];
let demoBackups: BackupInfo[] = [];
let demoStartup: StartupItem[] = [
  { id: "hkcu-run|Discord", name: "Discord", command: "C:\\Users\\you\\AppData\\Local\\Discord\\Update.exe --processStart Discord.exe", source: "Your account (Run)", enabled: true },
  { id: "hkcu-run|Spotify", name: "Spotify", command: "C:\\Users\\you\\AppData\\Roaming\\Spotify\\Spotify.exe --autostart", source: "Your account (Run)", enabled: true },
  { id: "hklm-run|SecurityHealth", name: "SecurityHealth", command: "C:\\Windows\\system32\\SecurityHealthSystray.exe", source: "All users (Run)", enabled: true },
  { id: "folder|Steam.lnk", name: "Steam", command: "C:\\Program Files (x86)\\Steam\\steam.exe -silent", source: "Startup folder", enabled: false },
];
const demoPresets: Record<string, string[]> = { auto: [], cloudflare: ["1.1.1.1", "1.0.0.1"], google: ["8.8.8.8", "8.8.4.4"], quad9: ["9.9.9.9", "149.112.112.112"] };
let demoDns = "auto";
const demoNet = (): NetworkInfo => ({ current: demoDns, adapters: [{ name: "Ethernet", guid: "{00000000-0000-0000-0000-000000000000}", servers: demoPresets[demoDns], automatic: demoDns === "auto" }] });
const demoApps: AppItem[] = [
  { id: "clipchamp", title: "Clipchamp", sub: "Video editor", group: "Microsoft apps", bytes: 210_000_000 },
  { id: "news", title: "Microsoft News", sub: "News feed", group: "Microsoft apps", bytes: 64_000_000 },
  { id: "solitaire", title: "Solitaire Collection", sub: "Card games with ads", group: "Microsoft apps", bytes: 180_000_000 },
  { id: "xbox-overlay", title: "Xbox Game Bar overlay", sub: "In-game overlay", group: "Gaming", bytes: 9_000_000 },
  { id: "tiktok", title: "TikTok", sub: "Preinstalled by some PC makers", group: "Preinstalled by PC makers", bytes: 90_000_000 },
];
let demoBench: BenchResult[] = [];
let demoAppsLeft = [...demoApps];
let demoTick = 0;
// One tweak that this "PC" cannot use, to show how the interface explains it.
demoTweaks[4] = { ...demoTweaks[4], kind: "toggle", implemented: false, unsupported_reason: "Needs Windows 11 24H2 (build 26100) or newer. This PC has Windows 11 23H2 (build 22631)." };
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
  async hardwareInfo(): Promise<HardwareInfo | null> {
    if (inTauri) return call("hardware_info");
    return { cpu: { name: "AMD Ryzen 7 5800X 8-Core Processor", cores: 8, threads: 16, max_mhz: 3801 }, ram: { kind: "DDR4", speed_mts: 3600, modules: 2 }, gpus: ["NVIDIA GeForce RTX 3070"] };
  },
  async liveHardware(): Promise<LiveHardware> {
    if (inTauri) return call("live_hardware");
    demoTick++;
    const w = (base: number, amp: number) => base + Math.sin(demoTick / 3) * amp + Math.random() * amp * 0.4;
    return {
      cpu_mhz: Math.round(w(4200, 250)),
      cpu_temp_c: Math.round(w(56, 4) * 10) / 10,
      gpus: [{ name: "NVIDIA GeForce RTX 3070", temp_c: Math.round(w(61, 3)), usage_pct: Math.round(w(34, 12)), core_mhz: Math.round(w(1905, 60)), mem_mhz: 7001, vram_used_mb: 2310, vram_total_mb: 8192 }],
    };
  },
  async scanJunk(): Promise<JunkItem[]> {
    if (inTauri) return call("scan_junk");
    await wait(900);
    return demoJunk.map((j) => ({ ...j }));
  },
  async cleanJunk(ids: string[]): Promise<CleanReport> {
    if (inTauri) return call("clean_junk", { ids });
    await wait(900);
    const hit = demoJunk.filter((j) => ids.includes(j.id));
    return { freed_bytes: hit.reduce((a, j) => a + j.bytes, 0), removed_files: hit.reduce((a, j) => a + j.files, 0), skipped_files: 3 };
  },
  async scanRegistry(): Promise<RegIssue[]> {
    if (inTauri) return call("scan_registry");
    await wait(900);
    return demoIssues.map((i) => ({ ...i }));
  },
  async cleanRegistry(ids: string[]): Promise<RegCleanReport> {
    if (inTauri) return call("clean_registry", { ids });
    await wait(700);
    demoBackups = [{ file: "registry-1700000000.json", created: Math.floor(Date.now() / 1000), items: ids.length }, ...demoBackups];
    return { removed: ids.length, backup_file: demoBackups[0].file };
  },
  async registryBackups(): Promise<BackupInfo[]> {
    if (inTauri) return call("registry_backups");
    return demoBackups;
  },
  async restoreRegistry(file: string): Promise<number> {
    if (inTauri) return call("restore_registry", { file });
    await wait(500);
    const n = demoBackups.find((b) => b.file === file)?.items ?? 0;
    demoBackups = demoBackups.filter((b) => b.file !== file);
    return n;
  },
  async startupList(): Promise<StartupItem[]> {
    if (inTauri) return call("startup_list");
    await wait(200);
    return demoStartup.map((i) => ({ ...i }));
  },
  async startupSet(id: string, enabled: boolean): Promise<StartupItem[]> {
    if (inTauri) return call("startup_set", { id, enabled });
    await wait(150);
    demoStartup = demoStartup.map((i) => (i.id === id ? { ...i, enabled } : i));
    return demoStartup.map((i) => ({ ...i }));
  },
  async networkInfo(): Promise<NetworkInfo> {
    if (inTauri) return call("network_info");
    await wait(200);
    return demoNet();
  },
  async dnsSet(preset: string): Promise<NetworkInfo> {
    if (inTauri) return call("dns_set", { preset });
    await wait(500);
    demoDns = preset;
    return demoNet();
  },
  async networkRepair(id: string): Promise<string> {
    if (inTauri) return call("network_repair", { id });
    await wait(600);
    return id === "reset-winsock" ? "Reset Winsock done. Restart your PC to finish." : "Done.";
  },
  async scanApps(): Promise<AppItem[]> {
    if (inTauri) return call("scan_apps");
    await wait(700);
    return demoAppsLeft.map((a) => ({ ...a }));
  },
  async removeApps(ids: string[]): Promise<RemoveReport> {
    if (inTauri) return call("remove_apps", { ids });
    await wait(900);
    demoAppsLeft = demoAppsLeft.filter((a) => !ids.includes(a.id));
    return { removed: ids, failed: [] };
  },
  async appStoreUrl(id: string): Promise<string> {
    if (inTauri) return call("app_store_url", { id });
    return `ms-windows-store://search/?query=${id}`;
  },
  async runBenchmark(label: string): Promise<BenchResult[]> {
    if (inTauri) return call("run_benchmark", { label });
    await wait(2500);
    const k = demoBench.length === 0 ? 1 : 1.12;
    const j = (v: number) => v * k * (0.97 + Math.random() * 0.06);
    demoBench = [{ taken: Math.floor(Date.now() / 1000), label, cpu_single: j(310), cpu_multi: j(2400), memory_mbs: j(9800), disk_write_mbs: j(780), disk_read_mbs: j(2600), latency_ms: demoBench.length === 0 ? 24 : 19 }, ...demoBench].slice(0, 20);
    return demoBench;
  },
  async benchmarkHistory(): Promise<BenchResult[]> {
    if (inTauri) return call("benchmark_history");
    return demoBench;
  },
  async clearBenchmarks(): Promise<void> {
    if (inTauri) return call("clear_benchmarks");
    demoBench = [];
  },
};

import type { BiosGuide, CardClock, GameServers, Hog, DelayReport, DriversFound, LagPart, StutterReport, CardPower, Display, Finding, LogLevel, LogLine, AppInfo, BenchResult, AppItem, NetworkInfo, RemoveReport, StartupItem, BackupInfo, CleanReport, HardwareInfo, JunkItem, Listing, LiveHardware, OptionInfo, RegCleanReport, RegIssue, Requires, RestoreOutcome, Stats, TweakInfo, Update, EdgeStatus, Leftover, NvidiaPage, Program, Feature, FpsRun, Job, Newer, OneDriveStatus, Overlays, Package, Busy, Game } from "./types";
import { version } from "../../package.json";
import catalogue from "../../src-tauri/core/catalogue/tweaks.json";
import nvidiaProfiles from "../../src-tauri/core/catalogue/nvidia_profiles.json";
import programList from "../../src-tauri/core/catalogue/programs.json";
import powerPlans from "../../src-tauri/core/catalogue/power_plans.json";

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
const CATS = catalogue.categories;
interface DemoOp { hive: string; key: string; name: string; value: Record<string, unknown>; default?: Record<string, unknown> }
interface CatalogueEntry { id: string; title: string; sub: string; category: string; kind: string; advanced?: boolean; requires?: string; note?: string; gain?: string; helps?: string; risk?: string; tags?: string[]; options?: { id: string; label: string; ops: DemoOp[] }[]; ops?: DemoOp[]; services?: { name: string; start: string; default: string }[] }
const ALREADY = ["gpu-scheduling", "file-extensions", "mouse-acceleration"];
const demoLog: LogLine[] = [];
const say = (level: LogLevel, text: string) => void demoLog.push({ id: (demoLog[demoLog.length - 1]?.id ?? 0) + 1, t: Date.now(), level, text });
say("info", "Preview in a browser. Nothing is changed on this PC.");
const valueOf = (v?: Record<string, unknown>) => (v ? JSON.stringify(Object.values(v)[0]) : "not set");
/** Writes what the real app would do, from the real catalogue. */
function sayTweak(id: string, on: boolean, option?: string) {
  const t = (catalogue.tweaks as unknown as CatalogueEntry[]).find((x) => x.id === id);
  if (!t) return;
  say("task", `${t.title}: ${option ?? (on ? "turn on" : "turn off")}`);
  const ops = t.ops ?? t.options?.find((o) => o.id === option)?.ops ?? [];
  ops.forEach((o) => say("change", `${o.hive}\\${o.key}\\${o.name || "(Default)"}: ${on ? `${valueOf(o.default)} -> ${valueOf(o.value)}` : `${valueOf(o.value)} -> ${valueOf(o.default)}`}`));
  t.services?.forEach((s) => say("command", `sc ${on ? "stop" : "start"} ${s.name}`));
  say("ok", "Done");
}
let demoDisplay: Display = { id: "demo", name: "Example monitor", width: 2560, height: 1440, hz: 60, max_hz: 165 };
let demoTrial = false;
let demoFindings: Finding[] = [
  { id: "input-buffer", title: "Mouse and keyboard buffer is too small", why: "It can drop mouse movement and key presses, and gives no lower delay.", details: ["MouseDataQueueSize is 30, normally 100"] },
];
// Opening the preview with ?update shows how an update looks. The text is an example.
const demoUpdate: Update | null = typeof location !== "undefined" && new URLSearchParams(location.search).has("update")
  ? { version: "9.9.9", notes: "Example of what an update looks like.\n\n- First thing that is new\n- Second thing that is new\n- A bug that is fixed", bytes: 5_400_000, published: "2026-12-26T10:00:00Z" }
  : null;
let demoBytes = 0;
// The real catalogue, so the preview always shows what the app really has.
const demoTweaks: TweakInfo[] = (catalogue.tweaks as unknown as CatalogueEntry[]).map((t) => {
  const baseline = t.options?.find((o) => o.ops.every((op) => JSON.stringify(op.value) === JSON.stringify(op.default)))?.id ?? (t.kind === "power" ? "own" : null);
  const options = t.kind === "power" ? [{ id: "own", label: "Your own" }, { id: "ultimate", label: "Ultimate Performance" }, ...powerPlans.plans.map((p) => ({ id: p.id, label: p.title }))] : t.options ?? [];
  return {
    id: t.id, title: t.title, sub: t.sub, category: t.category, advanced: !!t.advanced, requires: (t.requires ?? "none") as Requires, note: t.note ?? null, gain: t.gain ?? null, helps: (t.helps ?? null) as TweakInfo["helps"], risk: t.risk ?? null, tags: t.tags ?? [],
    kind: t.kind === "choice" || t.kind === "planned" ? t.kind : t.kind === "power" ? "choice" : "toggle",
    options: options.map(({ id, label }): OptionInfo => ({ id, label })), selected: baseline, baseline,
    implemented: t.kind !== "planned", unsupported_reason: null,
    // A few were on before Astral came, so the preview shows how that looks.
    applied: ALREADY.includes(t.id), origin: ALREADY.includes(t.id) ? "already" as const : null, reset: false,
  };
});

// Sample data for the browser preview of the cleaner pages.
const demoJunk: JunkItem[] = [
  { id: "user-temp", title: "Your temporary files", sub: "Leftovers from apps and installers", group: "Windows", files: 1243, bytes: 1_840_000_000 },
  { id: "windows-temp", title: "Windows temporary files", sub: "System-wide temp folder", group: "Windows", files: 312, bytes: 210_000_000 },
  { id: "thumbnail-cache", title: "Thumbnail cache", sub: "Picture previews, rebuilt when needed", group: "Windows", files: 6, bytes: 96_000_000 },
  { id: "update-cache", title: "Windows Update downloads", sub: "Already installed update files", group: "Windows", files: 88, bytes: 3_200_000_000 },
  { id: "recycle-bin", title: "Recycle Bin", sub: "Deleted files waiting to be removed for good", group: "Windows", files: 41, bytes: 720_000_000 },
  { id: "shader-cache", title: "Graphics shader caches", sub: "Only for graphics bugs. Games stutter until they have rebuilt it", group: "Gaming", files: 904, bytes: 1_100_000_000 },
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
  { id: "xbox-gaming-overlay", title: "Xbox Game Bar", sub: "Capture, overlay and voice over games", group: "Gaming", bytes: 9_000_000 },
  { id: "tiktok", title: "TikTok", sub: "Preinstalled by some PC makers", group: "Preinstalled by PC makers", bytes: 90_000_000 },
];
let demoBench: BenchResult[] = [];
let demoAppsLeft = [...demoApps];
let demoPrograms: Program[] = [
  { id: "m:7zip", name: "7-Zip 24.08 (x64)", publisher: "Igor Pavlov", version: "24.08", bytes: 5_900_000, locked: null },
  { id: "u:discord", name: "Discord", publisher: "Discord Inc.", version: "1.0.9175", bytes: 0, locked: null },
  { id: "w:webview", name: "Microsoft Edge WebView2 Runtime", publisher: "Microsoft Corporation", version: "143.0", bytes: 0, locked: "Astral and many other programs draw their windows with this." },
  { id: "m:obs", name: "OBS Studio", publisher: "OBS Project", version: "31.0", bytes: 412_000_000, locked: null },
];
let demoGone = "";
export const PACKAGES: Package[] = programList.map(({ id, title, sub, group }) => ({ id, title, sub, group, installed: false }));
let demoJob: Job | null = null;
// Opening the preview with ?fps shows how results look. The numbers are an example of the layout, not a measurement.
let demoFps: FpsRun[] = typeof location !== "undefined" && new URLSearchParams(location.search).has("fps")
  ? [1, 2].map((n) => ({ at: 1_782_000_000 - n * 900, game: "example.exe", stats: { frames: 6000, seconds: 60, average: 100, low1: 60, low01: 40, worst_ms: 25, curve: Array.from({ length: 60 }, (_, i) => 100 + 8 * Math.sin(i / 3)) } }))
  : [];
// Example of how the explanation looks, with ?fps. Not a measurement.
const demoReport: StutterReport = {
  usual_ms: 9.8, per_minute: 9, level: "some", limit: "cpu",
  hitches: [[7.2, 41], [14.1, 62], [21.3, 38], [28.2, 55], [35.1, 47], [42.3, 90], [49.2, 44], [56.1, 52], [57.9, 35]].map(([at, ms]) => ({ at, ms })),
  causes: [
    { id: "background", title: "example-backup.exe was working at the same time", seen: "It took up to 31% of the whole processor in 78% of the slow moments, and much less in between.", tip: "Close it while you play. The Games page shows what takes power right now." },
    { id: "rhythm", title: "Something happens every 7.0 seconds", seen: "8 of the 9 hitches follow the same beat.", tip: "Programs for lights, fans and monitoring often do this. Close them one at a time and measure again." },
  ],
  moments: Array.from({ length: 60 }, (_, i) => ({ at: i + 1, cpu: 48 + 6 * Math.sin(i), thread: 88, cpu_mhz: 5200, cpu_c: 71 + 3 * Math.sin(i / 6), gpu: 74, gpu_mhz: 2600, gpu_c: 64, gpu_hot_c: 77, vram: 0.61, free: 0.42, other: null })),
};
if (demoFps.length) demoFps[0].report = demoReport;
const demoDelay: DelayReport = {
  seconds: 30, events: 141_000, nobody: 0,
  drivers: [
    { file: "example.sys", what: "Example network driver", tip: "Update the network driver from the motherboard's maker. Also try a cable instead of Wi-Fi, or the other way round, to see if it goes away.", worst_us: 1420, average_us: 38, per_second: 210, long: 9, level: "bad" },
    { file: "nvlddmkm.sys", what: "NVIDIA's graphics driver", tip: "Install a newer graphics driver. If it began after an update, go back to the one before.", worst_us: 290, average_us: 12, per_second: 480, long: 0, level: "good" },
    { file: "ntoskrnl.exe", what: "Windows itself", tip: null, worst_us: 96, average_us: 2.1, per_second: 3900, long: 0, level: "good" },
    { file: "storport.sys", what: "Windows' disk part", tip: "Update the chipset driver, and check the drive's health and its own firmware.", worst_us: 61, average_us: 4, per_second: 130, long: 0, level: "good" },
  ],
};
// Example versions, so the preview shows every state.
const demoDrivers: DriversFound = {
  board: "Example board maker EXAMPLE B650",
  items: [
    { id: "1", group: "Graphics card", title: "GeForce Game Ready Driver", part: "NVIDIA GeForce RTX 3070", maker: "NVIDIA", installed: "100.10", installed_date: "2026-08-04", newest: "100.20", released: "2026-12-01", state: "new", page: "https://www.nvidia.com/en-us/drivers/", file: "https://us.download.nvidia.com/", note: null },
    { id: "2", group: "Chipset", title: "AMD Chipset Drivers", part: "AMD Ryzen 7 5800X 8-Core Processor", maker: "AMD", installed: "1.2.3.4", installed_date: null, newest: "1.2.3.4", released: "2026-12-03", state: "ok", page: "https://www.amd.com/en/support/downloads/drivers.html", file: null, note: null },
    { id: "3", group: "Motherboard", title: "Realtek Ethernet Drivers", part: "Realtek Gaming 2.5GbE Family Controller", maker: "MSI", installed: "1125.1.1.2024", installed_date: "2024-09-03", newest: "10.1.1.1", released: "2025-12-10", state: "compare", page: "https://www.msi.com/support/mb", file: "https://download.msi.com/", note: "The maker counts its versions in another way than Windows does, so go by the dates." },
    { id: "4", group: "Motherboard", title: "Sound, network and Bluetooth", part: "EXAMPLE B650", maker: "ASUS", installed: null, installed_date: null, newest: null, released: null, state: "page", page: "https://www.asus.com/support/", file: null, note: "Astral cannot read this maker's list by itself. Open the page and take the newest sound and network drivers." },
  ],
};
let demoOneDrive = true;
let demoBusy: Busy[] = [
  { name: "chrome.exe", cpu: 6.4, bytes: 2_900_000_000, waits: true },
  { name: "Discord.exe", cpu: 1.8, bytes: 620_000_000, waits: false },
  { name: "wallpaper64.exe", cpu: 3.1, bytes: 310_000_000, waits: true },
];
let demoPower = false;
let demoClock: CardClock["saved"] = null;
const demoBios: BiosGuide = {
  board: "Example Z790 Gaming", version: "1.80", date: "2024-10-01", microcode: "0x12B", keys: "Press Del when the PC starts, then F7 for all settings. F10 saves.", page: "https://www.msi.com/",
  steps: [
    { id: "microcode", title: "Update the BIOS: your processor needs Intel's fix", state: "do", text: "It runs microcode 0x12B, and Intel asks for 0x12F or newer. Older ones can give this processor too much voltage, which wears it out until games crash. Nothing in Windows can fix it.", path: null, warning: "Use the exact file for your board, and never turn the PC off while it updates." },
    { id: "memory", title: "Turn on XMP", state: "do", text: "Your memory is sold as 6400 MT/s but runs at 4800.", path: "OC, Extreme Memory Profile (XMP)", warning: "If the PC crashes or does not start, turn the profile off again." },
    { id: "power", title: "Use Intel's own power limits", state: "look", text: "Some boards come with higher limits than Intel's, which give heat but hardly any FPS.", path: "OC, CPU Cooler Tuning or Performance Preset: Intel Default Settings", warning: null },
    { id: "timings", title: "Tighter memory timings", state: "free", text: "tREFI gives the most: the memory pauses less often. Change one value at a time.", path: "OC, Advanced DRAM Configuration", warning: "Only for those who like to tinker. Wrong values can damage files without any warning." },
    { id: "bar", title: "Resizable BAR is on", state: "ok", text: "The processor sees all of the graphics card's memory at once.", path: null, warning: null },
  ],
};
let demoGames: Game[] = [
  { id: "cs2", title: "Counter-Strike 2", on: false, changes: [{ name: "Global shadow quality", now: "3", low: "0", cpu: true }, { name: "Particle detail", now: "2", low: "0", cpu: true }, { name: "Shader detail", now: "1", low: "0", cpu: false }], most: [] },
  { id: "fn", title: "Fortnite", on: false, changes: [{ name: "View distance", now: "3", low: "1", cpu: true }, { name: "Shadows", now: "3", low: "0", cpu: true }, { name: "Post-processing", now: "3", low: "0", cpu: false }], most: [{ name: "Render scale: 70%", now: "100.000000", low: "70.000000", cpu: false }, { name: "FPS limit: none", now: "144.000000", low: "0.000000", cpu: false }] },
  { id: "mr", title: "Marvel Rivals", on: false, changes: [{ name: "Indirect light", now: "3", low: "0", cpu: false }, { name: "Effects", now: "3", low: "0", cpu: true }], most: [{ name: "Render scale: 70%", now: "100.000000", low: "70.000000", cpu: false }] },
];
let demoFeatures: Feature[] = [
  { id: "NetFx3", title: ".NET Framework 3.5", sub: "Some older games and programs need it", on: false, pending: false, only_off: false },
  { id: "Containers-DisposableClientVM", title: "Windows Sandbox", sub: "Opens files you do not trust in a throwaway Windows", on: false, pending: false, only_off: false },
  { id: "Microsoft-Hyper-V-All", title: "Hyper-V", sub: "Runs virtual computers", on: false, pending: false, only_off: false },
  { id: "Printing-PrintToPDFServices-Features", title: "Microsoft Print to PDF", sub: "Saves any document as a PDF from the print window", on: true, pending: false, only_off: false },
  { id: "SMB1Protocol", title: "SMB 1 file sharing", sub: "Old and unsafe. Only very old network drives need it, so it can only be turned off here", on: true, pending: false, only_off: true },
];
const demoRun = (title: string, step: string, done: string, then?: () => void) => {
  const id = (demoJob?.id ?? 0) + 1;
  demoJob = { id, title, step, percent: 0, running: true, can_stop: true, done: null, error: null };
  const timer = setInterval(() => {
    if (!demoJob?.running) return clearInterval(timer);
    demoJob = { ...demoJob, percent: Math.min(100, (demoJob.percent ?? 0) + 12) };
    if (demoJob.percent! >= 100) {
      then?.();
      demoJob = { ...demoJob, running: false, percent: null, done };
    }
  }, 400);
};
let demoEdge = true;
let demoNvidia: string[] = [];
let demoTick = 0;
let demoGame = false;
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const demoListing = (): Listing => ({ categories: CATS, tweaks: demoTweaks.map((t) => ({ ...t })) });

export const api = {
  async toggleFullscreen(): Promise<void> {
    if (inTauri) return call("toggle_fullscreen");
    await (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen());
  },
  async appInfo(): Promise<AppInfo> {
    if (inTauri) return call("app_info");
    return { version, is_admin: true, os: "Windows 11 (demo data)", journal_path: "%APPDATA%\\AstralWindowsTool\\journal.json", other_user: null, notice: null };
  },
  async listTweaks(): Promise<Listing> {
    if (inTauri) return call("list_tweaks");
    return demoListing();
  },
  async setTweak(id: string, enabled: boolean): Promise<Listing> {
    if (inTauri) return call("set_tweak", { id, enabled });
    await wait(120);
    const t = demoTweaks.find((x) => x.id === id);
    if (t) {
      t.applied = enabled;
      t.origin = enabled ? "astral" : null;
      t.reset = false;
    }
    sayTweak(id, enabled);
    return demoListing();
  },
  async setChoice(id: string, option: string): Promise<Listing> {
    if (inTauri) return call("set_choice", { id, option });
    await wait(120);
    const t = demoTweaks.find((x) => x.id === id);
    if (t) {
      t.selected = option;
      t.applied = option !== t.baseline;
      t.origin = t.applied ? "astral" : null;
    }
    sayTweak(id, true, option);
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
  async gameMode(active: boolean, power: boolean, services: boolean, background: boolean): Promise<boolean> {
    if (inTauri) return call("game_mode", { active, power, services, background });
    await wait(400);
    demoGame = active;
    return demoGame;
  },
  async revertAll(): Promise<string[]> {
    if (inTauri) return call("revert_all");
    await wait(400);
    say("task", "Undo everything");
    say("ok", "Done");
    demoTweaks.forEach((t) => {
      if (t.origin === "already") return;
      t.applied = false;
      t.origin = null;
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
    // ?checks shows what Home says on a PC with these problems.
    if (new URLSearchParams(location.search).has("checks"))
      return { cpu: { name: "AMD Ryzen 9 7950X3D 16-Core Processor", cores: 16, threads: 32, max_mhz: 4200 }, ram: { kind: "DDR5", speed_mts: 4800, rated_mts: 6000, rated_cl: 30, modules: 2 }, gpus: ["NVIDIA GeForce RTX 4070"], memory_integrity: true, two_die_x3d: true, slow_windows: true, small_bar: "NVIDIA GeForce RTX 4070" };
    return { cpu: { name: "AMD Ryzen 7 5800X 8-Core Processor", cores: 8, threads: 16, max_mhz: 3801 }, ram: { kind: "DDR4", speed_mts: 3600, rated_mts: 3600, rated_cl: 16, modules: 2 }, gpus: ["NVIDIA GeForce RTX 3070"], memory_integrity: true, two_die_x3d: false, slow_windows: false, small_bar: null };
  },
  async liveHardware(): Promise<LiveHardware> {
    if (inTauri) return call("live_hardware");
    demoTick++;
    // ?nosensors shows a PC without a program that shares temperatures.
    const bare = new URLSearchParams(location.search).has("nosensors");
    const w = (base: number, amp: number) => base + Math.sin(demoTick / 3) * amp + Math.random() * amp * 0.4;
    return {
      cpu_mhz: Math.round(w(4200, 250)),
      cpu_temp_c: bare ? null : Math.round(w(56, 4) * 10) / 10,
      // ?intel shows a processor that tells every core.
      cpu_parts: bare ? [] : new URLSearchParams(location.search).has("intel") ? [...Array.from({ length: 8 }, (_, i) => ({ name: `P-core ${i + 1}`, temp_c: Math.round(w(54, 5)) })), ...Array.from({ length: 12 }, (_, i) => ({ name: `E-core ${i + 1}`, temp_c: Math.round(w(47, 3)) }))] : [{ name: "Core chip", temp_c: Math.round(w(54, 4)) }],
      cpu_watts: bare ? null : Math.round(w(74, 14)),
      ram_temp_c: bare ? null : Math.round(w(42, 1)),
      ram_timings: bare ? null : "16-19-19-39",
      source: null,
      driver: bare ? "missing" : "ready",
      gpus: [{ name: "NVIDIA GeForce RTX 3070", temp_c: Math.round(w(61, 3)), usage_pct: Math.round(w(34, 12)), core_mhz: Math.round(w(1905, 60)), mem_mhz: 7001, vram_used_mb: Math.round(w(2310, 120)), vram_total_mb: 8192, power_w: Math.round(w(118, 25)), fan_pct: Math.round(w(42, 4)), fan_rpm: null, hot_c: Math.round(w(73, 4)), vram_temp_c: Math.round(w(70, 2)) }],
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
  async busyPrograms(): Promise<Busy[]> {
    if (inTauri) return call("busy_programs");
    await wait(600);
    return demoBusy;
  },
  /** Whether the program is gone. */
  async closeProgram(name: string): Promise<boolean> {
    if (inTauri) return call("close_program", { name });
    demoBusy = demoBusy.filter((b) => b.name !== name);
    return true;
  },
  async gamesList(): Promise<Game[]> {
    if (inTauri) return call("games_list");
    return demoGames;
  },
  async gameLower(id: string, on: boolean, most = false): Promise<void> {
    if (inTauri) return call("game_lower", { id, on, most });
    demoGames = demoGames.map((g) => (g.id === id ? { ...g, on, most: on && !most ? g.most : [] } : g));
  },
  /** When the graphics driver has crashed during the last three days, oldest first. */
  async graphicsCrashes(): Promise<number[]> {
    if (inTauri) return call("graphics_crashes");
    return new URLSearchParams(location.search).has("crash") ? [Date.now() - 3_600_000] : [];
  },
  async gpuPower(): Promise<CardPower> {
    if (inTauri) return call("gpu_power");
    return { on: demoPower, cards: [{ index: 0, name: "Example GeForce RTX", now: demoPower ? 220 : 200, normal: 200, max: 220 }] };
  },
  async gpuPowerSet(on: boolean): Promise<void> {
    if (inTauri) return call("gpu_power_set", { on });
    demoPower = on;
  },
  async gpuClock(): Promise<CardClock> {
    if (inTauri) return call("gpu_clock");
    return { cards: [{ index: 0, name: "Example GeForce RTX", now: demoClock?.boost ?? { core: 0, memory: 0 }, most: { core: 200, memory: 1200 } }], saved: demoClock };
  },
  /** Until the next restart, or until it is kept. Zero for both is normal. */
  async gpuClockTry(index: number, core: number, memory: number): Promise<void> {
    if (inTauri) return call("gpu_clock_try", { index, core, memory });
    demoClock = core || memory ? { index: 0, boost: { core, memory }, kept: false, at: 0 } : null;
  },
  async gpuClockKeep(): Promise<void> {
    if (inTauri) return call("gpu_clock_keep");
    if (demoClock) demoClock = { ...demoClock, kept: true };
  },
  async gameServers(): Promise<GameServers> {
    if (inTauri) return call("game_servers");
    await wait(1200);
    const p = (name: string, usual_ms: number) => ({ name, ping: { usual_ms, worst_ms: usual_ms + 3, jitter_ms: 1, sent: 6, lost: 0 } });
    return { cs2: [p("Stockholm - Kista (Sweden)", 4), p("Datapacket Helsinki (Finland)", 11), p("Warsaw (Poland)", 21), p("Frankfurt (Germany)", 26), p("Amsterdam (Netherlands)", 28), p("London (England)", 34), p("Vienna (Austria)", 36), p("Madrid (Spain)", 52)], cities: [p("Stockholm", 5), p("Frankfurt", 27), p("Paris", 33), p("London", 35), p("Dublin", 44), p("Madrid", 54), p("Bahrain", 118)], note: null };
  },
  async hogsList(): Promise<Hog[]> {
    if (inTauri) return call("hogs_list");
    return [
      { title: "Corsair iCUE", running: true, why: "Talks to fans, lights and sensors all the time", tip: "Save the lights in the devices themselves, and close iCUE while you play.", exes: ["iCUE.exe"] },
      { title: "Wallpaper Engine", running: false, why: "Draws the background with the graphics card", tip: "Settings, Performance: set Other application fullscreen and maximized to Stop.", exes: [] },
    ];
  },
  async biosGuide(): Promise<BiosGuide> {
    if (inTauri) return call("bios_guide");
    await wait(600);
    return demoBios;
  },
  /** Restarts the PC straight into the BIOS. */
  async biosRestart(): Promise<void> {
    if (inTauri) return call("bios_restart");
    throw new Error("The preview does not restart anything.");
  },
  async freeMemory(): Promise<{ before: number; after: number; programs: number }> {
    if (inTauri) return call("free_memory");
    return { before: 5_200_000_000, after: 7_100_000_000, programs: 3 };
  },
  async jobStatus(): Promise<Job | null> {
    if (inTauri) return call("job_status");
    return demoJob;
  },
  async jobStop(): Promise<void> {
    if (inTauri) return call("job_stop");
    if (demoJob) demoJob = { ...demoJob, running: false, error: "Stopped." };
  },
  /** What the registry says is installed. Comes at once. */
  async programsPresent(): Promise<Package[]> {
    if (inTauri) return call("programs_present");
    return PACKAGES.map((p) => ({ ...p, installed: ["Valve.Steam", "Discord.Discord"].includes(p.id) }));
  },
  async sensorsInstall(): Promise<void> {
    if (inTauri) return call("sensors_install");
    demoRun("Turn on temperatures", "Sensor driver (1 of 1)", "Temperatures are on.");
  },
  async wingetList(): Promise<Package[]> {
    if (inTauri) return call("winget_list");
    await wait(700);
    return PACKAGES.map((p) => ({ ...p, installed: ["Valve.Steam", "Discord.Discord"].includes(p.id) }));
  },
  async wingetUpdates(): Promise<Newer[]> {
    if (inTauri) return call("winget_updates");
    await wait(900);
    return [{ id: "7zip.7zip", name: "7-Zip 24.08 (x64)", version: "24.08", available: "26.06" }, { id: "VideoLAN.VLC", name: "VLC media player", version: "3.0.20", available: "3.0.23" }];
  },
  async wingetRun(ids: string[], upgrade: boolean): Promise<void> {
    if (inTauri) return call("winget_run", { ids, upgrade });
    demoRun(upgrade ? "Update programs" : "Install programs", "Example program (1 of 1)", `${ids.length} ${ids.length === 1 ? "program" : "programs"} ${upgrade ? "updated" : "installed"}.`);
  },
  async windowsRepair(what: "files" | "update"): Promise<void> {
    if (inTauri) return call("windows_repair", { what });
    demoRun(what === "files" ? "Repair Windows files" : "Reset Windows Update", "Checking every Windows file (2 of 2)", "No damaged Windows files were found.");
  },
  async featuresList(): Promise<Feature[]> {
    if (inTauri) return call("features_list");
    await wait(500);
    return demoFeatures.map((f) => ({ ...f }));
  },
  async featureSet(id: string, on: boolean): Promise<void> {
    if (inTauri) return call("feature_set", { id, on });
    demoRun(`Turn ${on ? "on" : "off"} ${demoFeatures.find((f) => f.id === id)?.title}`, "Windows may need to download it", "Ready. Restart the PC to finish.", () => (demoFeatures = demoFeatures.map((f) => (f.id === id ? { ...f, on, pending: true } : f))));
  },
  async oneDriveStatus(): Promise<OneDriveStatus> {
    if (inTauri) return call("onedrive_status");
    return { installed: demoOneDrive, folder: "C:\\Users\\you\\OneDrive", moved: demoOneDrive ? ["Desktop", "Documents"] : [] };
  },
  async oneDriveRemove(): Promise<void> {
    if (inTauri) return call("onedrive_remove");
    demoRun("Uninstall OneDrive", "", "OneDrive is uninstalled. Your own files are still there.", () => (demoOneDrive = false));
  },
  async oneDriveBack(): Promise<void> {
    if (inTauri) return call("onedrive_back");
    demoRun("Install OneDrive", "OneDrive (1 of 1)", "1 program installed.", () => (demoOneDrive = true));
  },
  /** Gives where the file was saved. */
  async saveChoices(text: string): Promise<string> {
    if (inTauri) return call("save_choices", { text });
    return "Downloads\\Astral choices.json";
  },
  async fpsHistory(): Promise<FpsRun[]> {
    if (inTauri) return call("fps_history");
    return demoFps;
  },
  async fpsMeasure(waitFor: number, seconds: number, save = true): Promise<FpsRun[]> {
    if (inTauri) return call("fps_measure", { wait: waitFor, seconds, save });
    if (!demoFps.length || save) throw new Error("The preview cannot measure a game.");
    await wait(1500);
    const j = () => 0.99 + Math.random() * 0.02;
    return [{ ...demoFps[0], stats: { ...demoFps[0].stats, average: 100 * j(), low1: 60 * j() } }];
  },
  async driverDelay(seconds: number): Promise<DelayReport> {
    if (inTauri) return call("driver_delay", { seconds });
    await wait(1500);
    return demoDelay;
  },
  async lagPart(part: "idle" | "down" | "up", seconds: number): Promise<LagPart> {
    if (inTauri) return call("lag_part", { part, seconds });
    await wait(1200);
    const p = (usual_ms: number, worst_ms: number) => ({ usual_ms, worst_ms, jitter_ms: 2, sent: 60, lost: 0 });
    return part === "idle" ? { internet: p(9, 12), router: p(1, 2), mbps: null } : part === "down" ? { internet: p(74, 130), router: p(1, 3), mbps: 240 } : { internet: p(31, 52), router: p(1, 2), mbps: 110 };
  },
  async driversLook(): Promise<DriversFound> {
    if (inTauri) return call("drivers_look");
    await wait(900);
    return demoDrivers;
  },
  /** Opens a driver maker's page or file in the browser. */
  async openMaker(url: string): Promise<void> {
    if (inTauri) return call("open_maker", { url });
    window.open(url, "_blank", "noopener");
  },
  async fpsStop(): Promise<void> {
    if (inTauri) return call("fps_stop");
  },
  async fpsClear(): Promise<void> {
    if (inTauri) return call("fps_clear");
    demoFps = [];
  },
  async overlayList(): Promise<Overlays> {
    if (inTauri) return call("overlay_list");
    return { running: [{ title: "Discord", how: "Discord: User Settings, Game Overlay" }, { title: "Steam", how: "Steam: Settings, In Game, Steam Overlay" }], vulkan: ["SteamOverlayVulkanLayer64"] };
  },
  async listPrograms(): Promise<Program[]> {
    if (inTauri) return call("list_programs");
    return demoPrograms.map((p) => ({ ...p }));
  },
  async uninstallProgram(id: string): Promise<void> {
    if (inTauri) return call("uninstall_program", { id });
    demoGone = demoPrograms.find((p) => p.id === id)?.name ?? "";
    setTimeout(() => (demoPrograms = demoPrograms.filter((p) => p.id !== id)), 2500);
  },
  async programInstalled(id: string): Promise<boolean> {
    if (inTauri) return call("program_installed", { id });
    return demoPrograms.some((p) => p.id === id);
  },
  async programLeftovers(): Promise<Leftover[]> {
    if (inTauri) return call("program_leftovers");
    return demoGone === "OBS Studio" ? [{ path: "C:\\Program Files\\OBS Studio", bytes: 1_200_000, personal: false }, { path: "C:\\Users\\you\\AppData\\Roaming\\OBS Studio", bytes: 48_000_000, personal: true }] : [];
  },
  async deleteLeftovers(paths: string[]): Promise<string[]> {
    if (inTauri) return call("delete_leftovers", { paths });
    return [];
  },
  async edgeStatus(): Promise<EdgeStatus> {
    if (inTauri) return call("edge_status");
    return { installed: demoEdge, version: demoEdge ? "143.0.3650.80" : "", bytes: demoEdge ? 1_640_000_000 : 0, other_browsers: ["Firefox"] };
  },
  async edgeRemove(withData: boolean): Promise<string[]> {
    if (inTauri) return call("edge_remove", { withData });
    await wait(2500);
    demoEdge = false;
    return [];
  },
  async edgeBack(): Promise<void> {
    if (inTauri) return call("edge_back");
    demoEdge = true;
  },
  async nvidiaPage(): Promise<NvidiaPage> {
    if (inTauri) return call("nvidia_page");
    return { problem: null, items: nvidiaProfiles.profiles.map((p) => ({ id: p.id, title: p.title, by: p.by, on: demoNvidia.includes(p.id), settings: (p.settings as [number, number, string][]).map(([id, v, name]) => ({ name: name || `Setting 0x${id.toString(16).toUpperCase().padStart(8, "0")}`, value: v > 0xffff ? `0x${v.toString(16).toUpperCase().padStart(8, "0")}` : String(v) })) })) };
  },
  /** Gives how many settings the driver did not take. */
  async nvidiaSet(id: string, on: boolean): Promise<number> {
    if (inTauri) return call("nvidia_set", { id, on });
    demoNvidia = on ? [...demoNvidia, id] : demoNvidia.filter((x) => x !== id);
    return 0;
  },
  async nvidiaImport(bytes: number[]): Promise<[string[], number]> {
    if (inTauri) return call("nvidia_import", { bytes });
    throw new Error("The preview cannot read profile files.");
  },
  async appStoreUrl(id: string): Promise<string> {
    if (inTauri) return call("app_store_url", { id });
    return `ms-windows-store://search/?query=${id}`;
  },
  async runBenchmark(label: string): Promise<BenchResult[]> {
    if (inTauri) return call("run_benchmark", { label });
    await wait(6000);
    // Only noise between runs: the preview must never suggest a gain.
    const j = (v: number) => v * (0.99 + Math.random() * 0.02);
    demoBench = [{ taken: Math.floor(Date.now() / 1000), label, cpu_single: j(310), cpu_multi: j(2400), memory_mbs: j(9800), disk_write_mbs: j(780), disk_read_mbs: j(2600), latency_ms: 21 }, ...demoBench].slice(0, 20);
    return demoBench;
  },
  async benchmarkHistory(): Promise<BenchResult[]> {
    if (inTauri) return call("benchmark_history");
    return demoBench;
  },
  async consoleLines(after: number): Promise<LogLine[]> {
    if (inTauri) return call("console_lines", { after });
    return demoLog.filter((l) => l.id > after);
  },
  async consoleClear(): Promise<void> {
    if (inTauri) return call("console_clear");
  },
  async displays(): Promise<Display[]> {
    if (inTauri) return call("displays");
    return [{ ...demoDisplay, hz: demoTrial ? demoDisplay.max_hz : demoDisplay.hz }];
  },
  /** Uses the fastest refresh rate until `displayKeep` or `displayReset`. */
  async displayTry(id: string): Promise<void> {
    if (inTauri) return call("display_try", { id });
    demoTrial = true;
  },
  async displayKeep(id: string): Promise<void> {
    if (inTauri) return call("display_keep", { id });
    demoDisplay = { ...demoDisplay, hz: demoDisplay.max_hz };
  },
  async displayReset(id: string): Promise<void> {
    if (inTauri) return call("display_reset", { id });
    demoTrial = false;
  },
  async repairScan(): Promise<Finding[]> {
    if (inTauri) return call("repair_scan");
    return demoFindings;
  },
  async repairFix(ids: string[]): Promise<Finding[]> {
    if (inTauri) return call("repair_fix", { ids });
    await wait(400);
    say("task", "Repair settings");
    say("change", "HKLM\\SYSTEM\\CurrentControlSet\\Services\\mouclass\\Parameters\\MouseDataQueueSize: 30 -> 100");
    say("ok", "Done");
    demoFindings = demoFindings.filter((f) => !ids.includes(f.id));
    return demoFindings;
  },
  /** A newer Astral on GitHub, or null when this is the newest. */
  async updateCheck(): Promise<Update | null> {
    if (inTauri) return call("update_check");
    await wait(500);
    return demoUpdate;
  },
  /** Bytes downloaded so far. */
  async updateProgress(): Promise<number> {
    if (inTauri) return call("update_progress");
    return demoBytes;
  },
  /** Downloads and starts the installer. Astral then closes, so this normally never answers. */
  async updateInstall(): Promise<void> {
    if (inTauri) return call("update_install");
    for (demoBytes = 0; demoBytes < demoUpdate!.bytes; demoBytes += 90_000) await wait(50);
    demoBytes = demoUpdate!.bytes;
    await wait(1500);
    throw new Error("This is a preview in a browser. Nothing was installed.");
  },
  async clearBenchmarks(): Promise<void> {
    if (inTauri) return call("clear_benchmarks");
    demoBench = [];
  },
};

export type Requires = "none" | "signout" | "restart";

export interface OptionInfo {
  id: string;
  label: string;
}

export interface TweakInfo {
  id: string;
  title: string;
  sub: string;
  category: string;
  advanced: boolean;
  requires: Requires;
  note: string | null;
  /** What tests found in games. Only on the few tweaks a player can notice. */
  gain: string | null;
  /** What it takes load off in games. */
  helps: "cpu" | "ram" | "gpu" | null;
  /** What can go wrong. The user has to accept it before the tweak is turned on. */
  risk: string | null;
  tags: string[];
  kind: "toggle" | "choice" | "planned";
  options: OptionInfo[];
  /** Choices: the option that matches Windows right now. */
  selected: string | null;
  /** Choices: the option that equals the Windows default. */
  baseline: string | null;
  implemented: boolean;
  /** Why a tweak that exists cannot be used on this PC, for example a Windows version limit. */
  unsupported_reason: string | null;
  /** On for toggles; for choices, set to something other than the default. */
  applied: boolean;
  /** Who turned it on: Astral, or it was already on before Astral touched it. */
  origin: "astral" | "already" | null;
  /** Astral turned it on, but Windows or another program has changed it back. */
  reset: boolean;
}

export type LogLevel = "task" | "change" | "command" | "info" | "ok" | "warn" | "error";

/** One line in the console. */
export interface LogLine {
  id: number;
  t: number;
  level: LogLevel;
  text: string;
}

/** A harmful setting something else left on this PC. */
export interface Finding {
  id: string;
  title: string;
  why: string;
  details: string[];
}

export interface Listing {
  categories: string[];
  tweaks: TweakInfo[];
}

export interface RestoreOutcome {
  created: boolean;
  message: string;
}

export interface AppInfo {
  version: string;
  is_admin: boolean;
  os: string;
  journal_path: string;
  /** Who is signed in, when Astral runs as another account. */
  other_user: string | null;
  /** Something the user has to know at the start. */
  notice: string | null;
}

export interface Stats {
  cpu: number;
  mem_used_gb: number;
  mem_total_gb: number;
  latency_ms: number | null;
}

export interface Settings {
  restorePointFirst: boolean;
  showAdvanced: boolean;
  reduceMotion: boolean;
  gamePowerPlan: boolean;
  gamePauseServices: boolean;
  gameBackground: boolean;
  consoleOpen: boolean;
  /** Ask GitHub for a newer Astral at start and every six hours. */
  lookForUpdates: boolean;
}

export interface Update {
  version: string;
  notes: string;
  bytes: number;
  published: string;
}

/** One change the user queued on the Tweaks page. */
export type Change = { id: string; enabled: boolean } | { id: string; option: string };

export interface GpuReading {
  name: string;
  temp_c: number | null;
  usage_pct: number | null;
  core_mhz: number | null;
  mem_mhz: number | null;
  vram_used_mb: number | null;
  vram_total_mb: number | null;
  power_w: number | null;
  fan_pct: number | null;
  fan_rpm: number | null;
  /** The hottest point on the chip. */
  hot_c: number | null;
  vram_temp_c: number | null;
}

/** One temperature inside the processor: a core, or a chip with cores on a Ryzen. */
export interface CorePart {
  name: string;
  temp_c: number;
}

export interface LiveHardware {
  cpu_mhz: number | null;
  cpu_temp_c: number | null;
  cpu_parts: CorePart[];
  cpu_watts: number | null;
  ram_temp_c: number | null;
  /** For example "30-38-38-96". */
  ram_timings: string | null;
  /** The program that shares what Windows does not know, such as HWiNFO. */
  source: string | null;
  /** The driver that reads temperatures. "silent" is there but does not answer. */
  driver: "missing" | "old" | "silent" | "ready";
  gpus: GpuReading[];
}

export interface HardwareInfo {
  cpu: { name: string; cores: number; threads: number; max_mhz: number };
  ram: { kind: string; speed_mts: number | null; rated_mts: number | null; rated_cl: number | null; modules: number };
  gpus: string[];
  /** Whether Memory Integrity runs right now. */
  memory_integrity: boolean | null;
  /** A Ryzen 9 X3D where only one of two chips has the extra cache. */
  two_die_x3d: boolean;
  /** A Ryzen that misses a Windows update which made it faster in games. */
  slow_windows: boolean;
  /** An NVIDIA card that runs without Resizable BAR although it could use it. */
  small_bar: string | null;
}

export interface Display {
  id: string;
  name: string;
  width: number;
  height: number;
  hz: number;
  /** The highest refresh rate at this resolution. */
  max_hz: number;
}

export interface JunkItem {
  id: string;
  title: string;
  sub: string;
  group: string;
  files: number;
  bytes: number;
}

export interface CleanReport {
  freed_bytes: number;
  removed_files: number;
  skipped_files: number;
}

export interface RegIssue {
  id: string;
  check: string;
  hive: "HKLM" | "HKCU";
  key: string;
  value: string | null;
  missing: string;
}

export interface RegCleanReport {
  removed: number;
  backup_file: string | null;
}

export interface BackupInfo {
  file: string;
  created: number;
  items: number;
}

export interface StartupItem {
  id: string;
  name: string;
  command: string;
  source: string;
  enabled: boolean;
}

export interface Adapter {
  name: string;
  guid: string;
  servers: string[];
  automatic: boolean;
}

export interface NetworkInfo {
  adapters: Adapter[];
  current: string;
}

export interface AppItem {
  id: string;
  title: string;
  sub: string;
  group: string;
  bytes: number;
}

export interface RemoveReport {
  removed: string[];
  failed: string[];
}

export interface BenchResult {
  taken: number;
  label: string;
  cpu_single: number;
  cpu_multi: number;
  memory_mbs: number;
  disk_write_mbs: number;
  disk_read_mbs: number;
  latency_ms: number | null;
}

export interface Program {
  id: string;
  name: string;
  publisher: string;
  version: string;
  bytes: number;
  /** Why it cannot be uninstalled here. */
  locked: string | null;
}

export interface Leftover {
  path: string;
  bytes: number;
  /** Can hold saves or settings. */
  personal: boolean;
}

export interface EdgeStatus {
  installed: boolean;
  version: string;
  bytes: number;
  other_browsers: string[];
}

export interface NvidiaPage {
  /** Why profiles cannot be used on this PC. */
  problem: string | null;
  items: { id: string; title: string; by: string; on: boolean; settings: { name: string; value: string }[] }[];
}

/** A long piece of work in the background. */
export interface Job {
  id: number;
  title: string;
  step: string;
  percent: number | null;
  running: boolean;
  can_stop: boolean;
  done: string | null;
  error: string | null;
}

export interface Package {
  id: string;
  title: string;
  sub: string;
  group: string;
  installed: boolean;
}

export interface Newer {
  id: string;
  name: string;
  version: string;
  available: string;
}

export interface Feature {
  id: string;
  title: string;
  sub: string;
  on: boolean;
  pending: boolean;
  only_off: boolean;
}

export interface OneDriveStatus {
  installed: boolean;
  folder: string | null;
  /** Desktop, Documents or Pictures that live in the OneDrive folder. */
  moved: string[];
}

export interface FpsRun {
  at: number;
  game: string;
  stats: { frames: number; seconds: number; average: number; low1: number; low01: number; worst_ms: number; curve: number[] };
  /** Why it stuttered. Runs from older versions have none. */
  report?: StutterReport | null;
}

/** How the PC was doing, about once a second. */
export interface Moment {
  at: number;
  cpu: number;
  thread: number;
  cpu_mhz: number | null;
  cpu_c: number | null;
  gpu: number | null;
  gpu_mhz: number | null;
  gpu_c: number | null;
  gpu_hot_c: number | null;
  vram: number | null;
  free: number;
  other: [string, number] | null;
}

export interface StutterReport {
  usual_ms: number;
  hitches: { at: number; ms: number }[];
  per_minute: number;
  level: "smooth" | "some" | "many";
  causes: { id: string; title: string; seen: string; tip: string }[];
  limit: "gpu" | "cpu" | "unknown";
  moments: Moment[];
}

export interface DelayReport {
  seconds: number;
  events: number;
  nobody: number;
  drivers: { file: string; what: string; tip: string | null; worst_us: number; average_us: number; per_second: number; long: number; level: "good" | "high" | "bad" }[];
}

export interface Pings {
  usual_ms: number;
  worst_ms: number;
  jitter_ms: number;
  sent: number;
  lost: number;
}
export interface LagPart {
  internet: Pings;
  router: Pings | null;
  mbps: number | null;
}

export interface DriverItem {
  id: string;
  group: string;
  title: string;
  part: string;
  maker: string;
  installed: string | null;
  installed_date: string | null;
  newest: string | null;
  released: string | null;
  state: "new" | "ok" | "compare" | "page" | "missing";
  page: string;
  file: string | null;
  note: string | null;
}
export interface DriversFound {
  board: string;
  items: DriverItem[];
}

/** What Game Mode does for one game. */
export interface GameProfile {
  id: string;
  title: string;
  power: boolean;
  services: boolean;
  background: boolean;
  /** Take back unused memory first. */
  memory: boolean;
  /** Programs to close first. */
  close: string[];
}

export interface Overlays {
  running: { title: string; how: string }[];
  vulkan: string[];
}

export interface Busy {
  name: string;
  /** Percent of the whole processor. */
  cpu: number;
  bytes: number;
  waits: boolean;
}

export interface CardPower {
  on: boolean;
  cards: { index: number; name: string; now: number; normal: number; max: number }[];
}

export interface Game {
  id: string;
  title: string;
  on: boolean;
  changes: { name: string; now: string; low: string; cpu: boolean }[];
  /** Only when the player asks for the most FPS: a softer picture and no limit. */
  most: { name: string; now: string; low: string; cpu: boolean }[];
}

export interface Boost {
  core: number;
  memory: number;
}
export interface CardClock {
  cards: { index: number; name: string; now: Boost; most: Boost }[];
  saved: { index: number; boost: Boost; kept: boolean; at: number } | null;
}

export interface ServerPlace {
  name: string;
  ping: Pings;
}
export interface GameServers {
  cs2: ServerPlace[];
  cities: ServerPlace[];
  note: string | null;
}

export interface Hog {
  title: string;
  running: boolean;
  why: string;
  tip: string;
  exes: string[];
}

export interface BiosStep {
  id: string;
  title: string;
  state: "ok" | "do" | "look" | "free";
  text: string;
  path: string | null;
  warning: string | null;
}
export interface BiosGuide {
  board: string;
  version: string;
  date: string;
  microcode: string | null;
  keys: string;
  steps: BiosStep[];
  page: string | null;
}

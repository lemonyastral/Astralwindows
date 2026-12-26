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
}

export interface LiveHardware {
  cpu_mhz: number | null;
  cpu_temp_c: number | null;
  gpus: GpuReading[];
}

export interface HardwareInfo {
  cpu: { name: string; cores: number; threads: number; max_mhz: number };
  ram: { kind: string; speed_mts: number | null; rated_mts: number | null; modules: number };
  gpus: string[];
  /** Whether Memory Integrity runs right now. */
  memory_integrity: boolean | null;
  /** A Ryzen 9 X3D where only one of two chips has the extra cache. */
  two_die_x3d: boolean;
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

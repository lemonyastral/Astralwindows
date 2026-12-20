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
  /** On for toggles; for choices, set to something other than the default. */
  applied: boolean;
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
}

/** One change the user queued on the Tweaks page. */
export type Change = { id: string; enabled: boolean } | { id: string; option: string };

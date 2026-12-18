export interface TweakInfo {
  id: string;
  title: string;
  sub: string;
  category: string;
  advanced: boolean;
  note: string | null;
  implemented: boolean;
  applied: boolean;
}

export interface RestoreOutcome {
  created: boolean;
  message: string;
}

export interface AppInfo {
  version: string;
  is_admin: boolean;
  os: string;
}

export interface Stats {
  cpu: number;
  mem_used_gb: number;
  mem_total_gb: number;
  latency_ms: number | null;
}

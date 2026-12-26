import type { Settings } from "./types";

const KEY = "astral.settings";
export const DEFAULT_SETTINGS: Settings = { restorePointFirst: true, showAdvanced: true, reduceMotion: false, gamePowerPlan: true, gamePauseServices: true, gameBackground: true, consoleOpen: false, lookForUpdates: true };

export function loadSettings(): Settings {
  try {
    const raw = localStorage.getItem(KEY);
    return raw ? { ...DEFAULT_SETTINGS, ...(JSON.parse(raw) as Partial<Settings>) } : DEFAULT_SETTINGS;
  } catch {
    return DEFAULT_SETTINGS;
  }
}

export function saveSettings(s: Settings) {
  try {
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {
    /* storage can be unavailable; settings then last for this session only */
  }
}

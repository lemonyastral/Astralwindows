import type { GameProfile } from "./types";

const KEY = "astral.profiles";

/** Anything odd in the store is left out, so a damaged entry never stops the page. */
export function loadProfiles(): GameProfile[] {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    if (!Array.isArray(raw)) return [];
    return raw.filter((p): p is GameProfile => !!p && typeof p.id === "string" && typeof p.title === "string").map((p) => ({ id: p.id, title: p.title, power: !!p.power, services: !!p.services, background: !!p.background, memory: !!p.memory, close: Array.isArray(p.close) ? p.close.filter((c) => typeof c === "string") : [] }));
  } catch {
    return [];
  }
}

export function saveProfiles(list: GameProfile[]) {
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
  } catch {
    /* storage can be unavailable; profiles then last for this session only */
  }
}

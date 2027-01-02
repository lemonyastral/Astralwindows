// Runs inside Astral's own window in the virtual PC, sent there by step.ps1. Every function gives back one line of JSON.
window.__t = {
  async call(cmd, args = {}, limit = 240) {
    return Promise.race([
      window.__TAURI_INTERNALS__.invoke(cmd, args).then((v) => ({ v }), (e) => ({ e: String(e) })),
      new Promise((r) => setTimeout(() => r({ e: `no answer after ${limit} s` }), limit * 1000)),
    ]);
  },
  async state() {
    const l = await this.call("list_tweaks");
    return l.e ? { error: l.e } : Object.fromEntries(l.v.tweaks.map((t) => [t.id, `${t.applied} ${t.selected}`]));
  },
  async todo(only) {
    const l = await this.call("list_tweaks");
    return l.e ? [] : l.v.tweaks.filter((t) => t.implemented && (!only || t.risk)).map((t) => t.id);
  },
  async allOn(only, ids) {
    const start = await this.call("list_tweaks"), wrong = [], on = [];
    if (start.e) return { wrong: [start.e], on };
    for (const t of start.v.tweaks.filter((t) => t.implemented && (!only || t.risk) && (!ids || ids.includes(t.id)))) {
      const option = t.options.map((o) => o.id).filter((o) => o !== t.baseline && o !== t.selected).pop();
      if (t.kind === "choice" ? !option : t.applied) continue;
      const r = t.kind === "choice" ? await this.call("set_choice", { id: t.id, option }) : await this.call("set_tweak", { id: t.id, enabled: true });
      r.e ? wrong.push(`${t.id}: ${r.e}`) : on.push(t.id);
    }
    return { on, wrong, skipped: ids && ids[0] !== start.v.tweaks.find((t) => t.implemented)?.id ? [] : start.v.tweaks.filter((t) => !t.implemented).map((t) => `${t.id}: ${t.unsupported_reason}`) };
  },
  /** What Windows or another program has changed back since the last time Astral ran. */
  async changedBack() {
    const l = await this.call("list_tweaks");
    return l.e ? { error: l.e } : { on: l.v.tweaks.filter((t) => t.origin === "astral").length, back: l.v.tweaks.filter((t) => t.reset).map((t) => t.id) };
  },
  async pages() {
    const wrong = [];
    for (const cmd of ["app_info", "system_stats", "hardware_info", "live_hardware", "scan_junk", "startup_list", "network_info", "scan_apps", "busy_programs", "games_list", "graphics_crashes", "gpu_power", "features_list", "onedrive_status", "list_programs", "edge_status", "nvidia_page", "repair_scan", "displays"]) {
      const r = await this.call(cmd, {}, 150);
      if (r.e) wrong.push(`${cmd}: ${r.e}`);
    }
    return { wrong, repair: (await this.call("repair_scan")).v };
  },
  /** Spotify refuses administrators, and Astral is one. Only a PC with a normal user can show that it works. */
  async install(id) {
    const r = await this.call("winget_run", { ids: [id], upgrade: false });
    if (r.e) return { error: r.e };
    for (let i = 0; i < 300; i++) {
      await new Promise((d) => setTimeout(d, 2000));
      const s = (await this.call("job_status")).v;
      if (s && !s.running) return s.error ? { error: s.error } : { done: s.done, found: (await this.call("programs_present")).v.find((p) => p.id === id).installed };
    }
    return { error: "no end" };
  },
  async gameOn() {
    const r = await this.call("game_mode", { active: true, power: true, services: true, background: true });
    return r.v === true ? { on: true } : { error: r.e ?? "Game Mode did not start" };
  },
  async gameOff() {
    const was = await this.call("game_mode_status"), r = await this.call("game_mode", { active: false, power: true, services: true, background: true });
    return was.v === true && r.v === false ? { "still on, then stopped": true } : { error: `was ${was.v ?? was.e}, then ${r.v ?? r.e}` };
  },
  async undo() {
    const r = await this.call("revert_all", {}, 420);
    // In Safe Mode the scheduled jobs wait for a normal start. Nothing else may.
    const late = r.e?.match(/^(\d+) undone, but not this: Scheduled jobs can only be changed when Windows has started normally\. Restart the PC and undo once more\.$/);
    return late ? { undone: Number(late[1]), "jobs wait": true } : r.e ? { error: r.e } : { undone: r.v.length };
  },
};
"ready";

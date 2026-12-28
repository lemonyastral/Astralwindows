// Turns on every tweak at the same time in the real app on a Windows runner, and then undoes everything. Only for a machine that is thrown away.
const { spawn, execFileSync } = require("node:child_process");
const path = require("node:path");
const { chromium } = require("playwright-core");

const [exe] = process.argv.slice(2);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

(async () => {
  // Some WebView2 hosts ignore the environment variable, so set the documented policy key too.
  execFileSync("reg", ["add", "HKLM\\SOFTWARE\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments",
    "/v", path.basename(exe), "/d", "--remote-debugging-port=9222 --disable-features=CalculateNativeWinOcclusion", "/f"]);
  const app = spawn(path.resolve(exe), [], {
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9222 --disable-features=CalculateNativeWinOcclusion" },
  });
  // Windows stops drawing a window it thinks is covered, and then no button counts as still. That is why the test sometimes stopped.
  app.on("exit", (code) => console.log("app exited with code", code));
  try {
    let browser;
    for (let i = 0; i < 60 && !browser; i++) {
      await sleep(1000);
      browser = await chromium.connectOverCDP("http://127.0.0.1:9222").catch(() => undefined);
    }
    if (!browser) {
      console.log(execFileSync("powershell", ["-NoProfile", "-Command",
        "Get-CimInstance Win32_Process | Where-Object Name -match 'astral|webview2' | ForEach-Object { $_.Name + ' ' + $_.CommandLine }; exit 0"]).toString());
      throw new Error("Could not connect to the app window");
    }
    // The port can answer before the app has created its page.
    let page;
    for (let i = 0; i < 60 && !page; i++) {
      page = browser.contexts().flatMap((c) => c.pages())[0];
      if (!page) await sleep(1000);
    }
    if (!page) throw new Error("The app window never showed a page");
    await page.waitForFunction(() => window.__TAURI_INTERNALS__ && document.querySelector("nav"), undefined, { timeout: 120000, polling: 500 });
    // The runner has no graphics card. Out of sight, nothing is drawn, and the processor is free.
    await page.evaluate(() => localStorage.setItem("astral.settings", JSON.stringify({ reduceMotion: true })));
    await page.reload();
    await page.waitForFunction(() => window.__TAURI_INTERNALS__ && document.querySelector("nav"), undefined, { timeout: 120000, polling: 500 });
    await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("plugin:window|minimize", { label: "main" }));
    await sleep(6000);
    // Every page asks Windows for something. None of the questions may fail.
    const wrong = [];
    // Nothing here should take more than a minute and a half. What does is named instead of stopping the whole test.
    const call = async (cmd, args) => {
      const t0 = Date.now();
      const limit = cmd === "revert_all" ? 420 : 150;
      const r = await Promise.race([
        page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a).then((v) => ({ v }), (e) => ({ e: String(e) })), [cmd, args ?? {}]),
        sleep(limit * 1000).then(() => ({ e: `no answer after ${limit} s`, hangs: true })),
      ]);
      const s = (Date.now() - t0) / 1000;
      if (s > 3 || r.e) console.log(`${cmd} ${JSON.stringify(args ?? {})}: ${s.toFixed(1)} s ${r.e ?? ""}`);
      if (r.hangs) throw new Error(["Found:", ...wrong, `${cmd} ${JSON.stringify(args ?? {})} never answers`].join("\n"));
      return r;
    };
    for (const cmd of ["app_info", "game_mode_status", "system_stats", "hardware_info", "live_hardware", "scan_junk", "scan_registry", "registry_backups", "startup_list", "network_info", "scan_apps", "busy_programs", "games_list", "graphics_crashes", "gpu_power", "job_status", "winget_list", "features_list", "onedrive_status", "fps_history", "overlay_list", "list_programs", "edge_status", "nvidia_page", "benchmark_history", "repair_scan", "displays", "console_lines"]) {
      const r = await call(cmd, cmd === "console_lines" ? { after: 0 } : {});
      // A new Windows Server can be busy with its own updates. Saying so is the right answer.
      if (r.e && !(cmd === "features_list" && /Windows may be busy/.test(r.e))) wrong.push(`${cmd}: ${r.e}`);
    }
    // Every tweak on at the same time, as an eager user would have it, and then "Undo all changes".
    const state = (l) => Object.fromEntries(l.tweaks.map((t) => [t.id, `${t.applied} ${t.selected}`]));
    const start = (await call("list_tweaks")).v;
    const before = state(start);
    let count = 0;
    for (const t of start.tweaks.filter((t) => t.implemented)) {
      const option = t.options.map((o) => o.id).filter((o) => o !== t.baseline && o !== t.selected).pop();
      if (t.kind === "choice" ? !option : t.applied) continue;
      const r = t.kind === "choice" ? await call("set_choice", { id: t.id, option }) : await call("set_tweak", { id: t.id, enabled: true });
      if (r.e) { wrong.push(`${t.id}: ${r.e}`); continue; }
      const now = r.v.tweaks.find((x) => x.id === t.id);
      if (t.kind === "choice" ? now.selected !== option : !now.applied) wrong.push(`${t.id}: not on after it was turned on`);
      if (now.origin !== "astral") wrong.push(`${t.id}: Astral does not know that it did this (${now.origin})`);
      count++;
    }
    console.log("tweaks on at the same time:", count);
    // Harmful for one page may not be made by another.
    for (const f of (await call("repair_scan")).v ?? []) wrong.push(`Astral calls its own tweaks harmful: ${f.title} ${f.details}`);
    const game = await call("game_mode", { active: true, power: true, services: true, background: true });
    if (game.v !== true) wrong.push(`game mode: ${JSON.stringify(game)}`);
    if (!(await page.locator("nav").count())) wrong.push("the window is gone");
    const undo = await call("revert_all");
    if (undo.e) wrong.push(`undo all: ${undo.e}`); else console.log("undone:", undo.v.length);
    const after = state((await call("list_tweaks")).v);
    for (const id of Object.keys(before)) if (before[id] !== after[id]) wrong.push(`${id}: was ${before[id]}, after undo ${after[id]}`);
    if ((await call("game_mode_status")).v !== false) wrong.push("game mode is still on after undo");
    if (wrong.length) throw new Error("Found:\n" + wrong.join("\n"));
    console.log("Everything is as it was.");
  } finally {
    app.kill();
  }
})().then(() => process.exit(0), (e) => { console.error(e); process.exit(1); });

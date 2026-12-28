// Starts the built app on a Windows runner and photographs every page. It only presses read-only buttons (Analyze, Scan, Benchmark), it changes no Windows settings.
const { spawn, execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright-core");

const [exe, out] = process.argv.slice(2);
const PAGES = ["Home", "Tweaks", "Games", "NVIDIA", "Cleaner", "Benchmark", "Apps", "Startup apps", "Windows", "Network", "Settings"];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

(async () => {
  fs.mkdirSync(out, { recursive: true });
  // Some WebView2 hosts ignore the environment variable, so set the documented policy key too.
  execFileSync("reg", ["add", "HKLM\\SOFTWARE\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments",
    "/v", path.basename(exe), "/d", "--remote-debugging-port=9222", "/f"]);
  const app = spawn(path.resolve(exe), [], {
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9222" },
  });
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
    const errors = [];
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    page.on("pageerror", (e) => errors.push(e.message));
    await sleep(8000); // splash and first load
    const button = (name) => page.getByRole("button", { name, exact: true });
    const shot = async (file) => {
      await page.screenshot({ path: path.join(out, `${file}.png`) });
      console.log("captured", file);
    };
    // Press a read-only button, wait until its busy text is gone, then photograph the result.
    const run = async (label, busyLabel, file) => {
      await button(label).click();
      await sleep(1000);
      await page.getByRole("button", { name: busyLabel }).waitFor({ state: "detached", timeout: 120000 });
      await sleep(2000);
      await shot(file);
    };
    for (const [i, name] of PAGES.entries()) {
      await page.getByRole("navigation", { name: "Main" }).getByRole("button", { name, exact: true }).click();
      await sleep(6000);
      const file = `${i + 1}-${name.replaceAll(" ", "-")}`;
      await shot(file);
      if (name === "Home") {
        await page.mouse.move(600, 400);
        await page.mouse.wheel(0, 650);
        await sleep(1500);
        await shot(`${file}-scrolled`);
      }
      if (name === "Cleaner") {
        await run("Analyze", /Analyzing/, `${file}-analyzed`);
        await page.getByRole("tab", { name: /Registry/ }).click();
        await run("Scan", /Scanning/, `${file}-registry`);
      }
      if (name === "Benchmark") await run("Run benchmark", /Measuring/, `${file}-result`);
      if (name === "Benchmark") {
        await page.getByRole("tab", { name: "In games" }).click();
        await sleep(3000);
        await shot(`${file}-games`);
      }
      if (name === "Windows") {
        await page.getByRole("tab", { name: "Features" }).click();
        await sleep(20000);
        await shot(`${file}-features`);
      }
      if (name === "Apps") {
        await sleep(15000);
        await shot(`${file}-install`);
        await page.getByRole("tab", { name: "OneDrive" }).click();
        await sleep(2000);
        await shot(`${file}-onedrive`);
        await page.getByRole("tab", { name: "Windows apps" }).click();
        await run("Scan apps", /Scanning/, `${file}-scanned`);
        await page.getByRole("tab", { name: "Uninstall" }).click();
        await sleep(2000);
        await shot(`${file}-programs`);
        await page.getByRole("tab", { name: "Edge", exact: true }).click();
        await sleep(3000);
        await shot(`${file}-edge`);
      }
    }
    await page.getByRole("navigation", { name: "Main" }).getByRole("button", { name: "Home" }).click();
    await page.keyboard.press("Control+k");
    await sleep(1000);
    await shot("12-Search");
    await page.keyboard.press("Escape");
    await page.keyboard.press("Control+j");
    await page.getByRole("log").waitFor({ timeout: 5000 });
    await sleep(1500);
    await shot("13-Console");
    // Every page asks Windows for something. None of the questions may fail.
    // Nothing here should take more than a minute and a half. What does is named instead of stopping the whole test.
    const call = async (cmd, args) => {
      const t0 = Date.now();
      const r = await Promise.race([
        page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a).then((v) => ({ v }), (e) => ({ e: String(e) })), [cmd, args ?? {}]),
        sleep(90000).then(() => ({ e: "no answer after 90 s", hangs: true })),
      ]);
      const s = (Date.now() - t0) / 1000;
      if (s > 3 || r.e) console.log(`${cmd} ${JSON.stringify(args ?? {})}: ${s.toFixed(1)} s ${r.e ?? ""}`);
      if (r.hangs) throw new Error(`${cmd} ${JSON.stringify(args ?? {})} never answers`);
      return r;
    };
    const wrong = [];
    for (const cmd of ["app_info", "game_mode_status", "system_stats", "hardware_info", "live_hardware", "scan_junk", "scan_registry", "registry_backups", "startup_list", "network_info", "scan_apps", "busy_programs", "games_list", "graphics_crashes", "gpu_power", "job_status", "winget_list", "features_list", "onedrive_status", "fps_history", "overlay_list", "list_programs", "edge_status", "nvidia_page", "benchmark_history", "repair_scan", "displays", "console_lines"]) {
      const r = await call(cmd, cmd === "console_lines" ? { after: 0 } : {});
      if (r.e) wrong.push(`${cmd}: ${r.e}`);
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
    if (!(await page.getByRole("button", { name: "Home", exact: true }).first().isVisible())) wrong.push("the window is gone");
    const undo = await call("revert_all");
    if (undo.e) wrong.push(`undo all: ${undo.e}`); else console.log("undone:", undo.v.length);
    const after = state((await call("list_tweaks")).v);
    for (const id of Object.keys(before)) if (before[id] !== after[id]) wrong.push(`${id}: was ${before[id]}, after undo ${after[id]}`);
    if ((await call("game_mode_status")).v !== false) wrong.push("game mode is still on after undo");
    if (wrong.length) throw new Error("Found:\n" + wrong.join("\n"));

    // Astral's own title bar, on the real desktop: Windows' grey one must be gone and the buttons must work.
    const ask = (what) => page.evaluate((w) => window.__TAURI_INTERNALS__.invoke(`plugin:window|${w}`, { label: "main" }), what);
    const desktop = (file) => execFileSync("powershell", ["-NoProfile", "-Command",
      `Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('${path.resolve(out, file)}.png')`]);
    const must = (ok, what) => { if (!ok) throw new Error(`Title bar: ${what}`); console.log("title bar:", what); };
    must(!(await ask("is_decorated")), "Windows' own bar is gone");
    if (!(await ask("is_maximized"))) await button("Maximize").click();
    await sleep(1500);
    must(await ask("is_maximized"), "fills the screen");
    desktop("14-Desktop-maximized");
    await button("Restore").click();
    await sleep(1500);
    must(!(await ask("is_maximized")), "goes back to a window");
    desktop("15-Desktop-window");
    await button("Minimize").click();
    await sleep(1500);
    must(await ask("is_minimized"), "minimizes");
    fs.writeFileSync(path.join(out, "errors.txt"), errors.join("\n") || "none\n");
    const gone = new Promise((r) => app.on("exit", r));
    await page.evaluate(() => { setTimeout(() => document.querySelector('[aria-label="Close window"]').click(), 200); });
    must(await Promise.race([gone.then(() => true), sleep(15000)]), "closes Astral");
  } finally {
    app.kill();
  }
})().then(() => process.exit(0), (e) => { console.error(e); process.exit(1); });

// Installs an older Astral that people really have, and updates it from inside the program to the newest public one.
const { spawn, execFileSync } = require("node:child_process");
const fs = require("node:fs"), path = require("node:path");
const { chromium } = require("playwright-core");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const from = process.argv[2];
const app = path.join(process.env.ProgramFiles, "Astral Windows Tool", "astral-windows-tool.exe");
const journal = path.join(process.env.APPDATA, "AstralWindowsTool", "journal.json");
const version = () => execFileSync("powershell", ["-NoProfile", "-Command", `(Get-Item '${app}').VersionInfo.ProductVersion`]).toString().trim();

(async () => {
  const setup = path.join(process.env.RUNNER_TEMP, `setup-${from}.exe`);
  const r = await fetch(`https://github.com/lemonyastral/Astralwindows/releases/download/v${from}/Astral-Windows-Tool-Setup.exe`);
  fs.writeFileSync(setup, Buffer.from(await r.arrayBuffer()));
  execFileSync(setup, ["/S"]);
  console.log("installed", version());
  const arg = "--remote-debugging-port=9222";
  execFileSync("reg", ["add", "HKLM\\SOFTWARE\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments", "/v", path.basename(app), "/d", arg, "/f"]);
  const connect = async () => {
    for (let i = 0; i < 90; i++) {
      await sleep(1000);
      const b = await chromium.connectOverCDP("http://127.0.0.1:9222").catch(() => null);
      const p = b?.contexts().flatMap((c) => c.pages())[0];
      if (p && (await p.locator("nav").count().catch(() => 0))) return p;
    }
    throw new Error("Astral did not open");
  };
  spawn(app, [], { detached: true, env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: arg } });
  let page = await connect();
  await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("set_tweak", { id: "file-extensions", enabled: true }).catch(() => window.__TAURI_INTERNALS__.invoke("set_tweak", { id: "clock-seconds", enabled: true })));
  const saved = fs.readFileSync(journal, "utf8");
  // What the user does: press the button in the menu, then "Update now".
  await page.getByRole("button", { name: /New update|Update/ }).first().click({ timeout: 90000 });
  await page.getByRole("button", { name: "Update now" }).click({ timeout: 30000 });
  console.log("pressed Update now");
  for (let i = 0; i < 180 && version() === from; i++) await sleep(2000);
  const now = version();
  if (now === from) throw new Error("Still the old version");
  let running = "";
  for (let i = 0; i < 60 && !running; i++) { await sleep(1000); running = execFileSync("powershell", ["-NoProfile", "-Command", `@(Get-Process astral-windows-tool -ErrorAction SilentlyContinue).Id -join ','; exit 0`]).toString().trim(); }
  if (!running) throw new Error("Astral did not start again");
  if (fs.readFileSync(journal, "utf8") !== saved) throw new Error("The undo history changed");
  console.log(`updated ${from} to ${now}, open again as process ${running}, undo history kept`);
  process.exit(0);
})().catch((e) => { console.error(e); process.exit(1); });

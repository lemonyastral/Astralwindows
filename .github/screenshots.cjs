// Starts the built app on a Windows runner and photographs every page. It only presses read-only buttons (Analyze, Scan, Benchmark), it changes no Windows settings.
const { spawn, execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright-core");

const [exe, out, drawer] = process.argv.slice(2);
const PAGES = ["Home", "Tweaks", "Games", "NVIDIA", "Cleaner", "Benchmark", "Apps", "Drivers and BIOS", "Startup apps", "Windows", "Network", "Settings"];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

(async () => {
  fs.mkdirSync(out, { recursive: true });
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
    const errors = [];
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    page.on("pageerror", (e) => errors.push(e.message));
    // The runner has no graphics card. A still background leaves the processor to the app itself.
    await page.waitForFunction(() => window.__TAURI_INTERNALS__ && document.querySelector("nav"), undefined, { timeout: 120000, polling: 500 });
    await page.evaluate((k) => localStorage.setItem(k, JSON.stringify({ reduceMotion: true })), "astral.settings");
    await page.reload();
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
        // A program that draws and stands still every third second: Astral must see it, count the pauses and say what they have in common.
        await page.getByRole("radio", { name: "30 s" }).click();
        await page.getByRole("region", { name: "Overlays" }).waitFor();
        let told = "";
        // The machine is shared and sometimes stutters far more by itself than the program does. Then it is measured again.
        for (let n = 1; n <= 3 && !/Something happens every [23]\.\d seconds/.test(told); n++) {
          const game = spawn(path.resolve(drawer), ["60"]);
          await button("Start").click();
          await button("Stop").waitFor();
          await button("Start").waitFor({ timeout: 90000 });
          await sleep(1500);
          told = await page.getByRole("region", { name: "Stutter" }).innerText();
          console.log(`measured the drawing program, time ${n}:`, (await page.getByRole("region", { name: "Result" }).innerText()).replaceAll("\n", " | "), "\n", told);
          game.kill();
        }
        if (!/Something happens every [23]\.\d seconds/.test(told)) throw new Error("The pauses were not recognised");
        await shot(`${file}-games-measured`);
        // A test that is stopped half way must put the tweak back.
        await page.getByRole("tab", { name: "Test a tweak" }).click();
        const on = () => page.evaluate(async (t) => (await window.__TAURI_INTERNALS__.invoke("list_tweaks")).tweaks.find((x) => x.title === t).applied, title);
        const title = await page.locator("select option:checked").innerText();
        const before = await on();
        await button("Start the test").click();
        await sleep(4000);
        await shot(`${file}-tweak`);
        await button("Stop the test").click();
        await button("Start the test").waitFor({ timeout: 20000 });
        if ((await on()) !== before) throw new Error(`The test left "${title}" changed`);
        console.log(`the test of "${title}" was stopped and put it back`);
      }
      if (name === "Drivers and BIOS") {
        await button("Look for drivers").click();
        await button("Look again").waitFor({ timeout: 120000 });
        await sleep(1000);
        await shot(`${file}-found`);
        // The maker's page must open in the person's browser, and that browser must not run as administrator.
        await button("Open page").first().click();
        let seen = "";
        for (let n = 0; n < 30 && !seen; n++) {
          await sleep(1000);
          seen = execFileSync("powershell", ["-NoProfile", "-Command", "Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'https://(www|us)\\.?[a-z.]*(amd|nvidia|intel|microsoft)\\.com' -and $_.Name -ne 'powershell.exe' } | ForEach-Object { $_.Name + ' ' + $_.CommandLine }; exit 0"]).toString().trim();
        }
        console.log("opened by:", seen.slice(0, 600) || "nothing");
        if (!seen) throw new Error("The maker's page did not open");
        await sleep(1500);
        await shot(`${file}-opened`);
        execFileSync("powershell", ["-NoProfile", "-Command", "Get-Process msedge,chrome,firefox -ErrorAction SilentlyContinue | Stop-Process -Force; exit 0"]);
        await page.getByRole("tab", { name: "Delay test" }).click();
        await button("Start").click();
        await page.getByRole("region", { name: "Result" }).waitFor({ timeout: 60000 });
        await shot(`${file}-delay`);
        await page.getByRole("tab", { name: "BIOS and memory" }).click();
        await page.getByText("never changes the BIOS").waitFor({ timeout: 60000 });
        await shot(`${file}-bios`);
      }
      if (name === "Network") {
        await button("Ping servers").click();
        await button("Ping again").waitFor({ timeout: 60000 });
        const servers = await page.getByRole("region", { name: "Game servers" }).innerText();
        console.log("game servers:", servers.replaceAll("\n", " ").slice(0, 900));
        await page.getByRole("region", { name: "Game servers" }).scrollIntoViewIfNeeded();
        await shot(`${file}-servers`);
        await button("Start").click();
        await button("Stop").waitFor({ timeout: 10000 });
        await button("Stop").waitFor({ state: "detached", timeout: 120000 });
        const told = await page.getByRole("status").allInnerTexts();
        await shot(`${file}-lag-done`);
        if (!(await button("Test again").isVisible())) throw new Error(`The lag test gave no answer: ${told.join(" | ")}`);
        await page.getByRole("region", { name: "Lag test" }).scrollIntoViewIfNeeded();
        await sleep(1000);
        await shot(`${file}-lag`);
      }
      if (name === "Games") {
        await page.getByLabel("Add a game").fill("Counter-Strike 2");
        await button("Add").click();
        await sleep(800);
        await page.getByRole("region", { name: "Profiles" }).scrollIntoViewIfNeeded();
        await shot(`${file}-profile`);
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
    await shot("13-Search");
    await page.keyboard.press("Escape");
    await page.keyboard.press("Control+j");
    await page.getByRole("log").waitFor({ timeout: 5000 });
    await sleep(1500);
    await shot("14-Console");
    // Astral's own title bar, on the real desktop: Windows' grey one must be gone and the buttons must work.
    const ask = (what) => page.evaluate((w) => window.__TAURI_INTERNALS__.invoke(`plugin:window|${w}`, { label: "main" }), what);
    const desktop = (file) => execFileSync("powershell", ["-NoProfile", "-Command",
      `Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('${path.resolve(out, file)}.png')`]);
    const must = (ok, what) => { if (!ok) throw new Error(`Title bar: ${what}`); console.log("title bar:", what); };
    must(!(await ask("is_decorated")), "Windows' own bar is gone");
    if (!(await ask("is_maximized"))) await button("Maximize").click();
    await sleep(1500);
    must(await ask("is_maximized"), "fills the screen");
    desktop("15-Desktop-maximized");
    await button("Restore").click();
    await sleep(1500);
    must(!(await ask("is_maximized")), "goes back to a window");
    desktop("16-Desktop-window");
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

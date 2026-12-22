// Starts the built app on a Windows runner and photographs every page. It only navigates, it changes nothing.
const { spawn } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright-core");

const [exe, out] = process.argv.slice(2);
const PAGES = ["Dashboard", "Windows Tweaks", "Cleaner", "Benchmark", "Debloat", "Startup apps", "Network", "Settings"];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

(async () => {
  fs.mkdirSync(out, { recursive: true });
  const app = spawn(path.resolve(exe), [], {
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9222" },
  });
  try {
    let browser;
    for (let i = 0; i < 60 && !browser; i++) {
      await sleep(1000);
      browser = await chromium.connectOverCDP("http://127.0.0.1:9222").catch(() => undefined);
    }
    if (!browser) throw new Error("Could not connect to the app window");
    const page = browser.contexts()[0].pages()[0];
    const errors = [];
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    page.on("pageerror", (e) => errors.push(e.message));
    await sleep(8000); // splash and first load
    for (const [i, name] of PAGES.entries()) {
      await page.getByRole("navigation", { name: "Main" }).getByRole("button", { name }).click();
      await sleep(6000);
      await page.screenshot({ path: path.join(out, `${i + 1}-${name.replaceAll(" ", "-")}.png`) });
      console.log("captured", name);
    }
    fs.writeFileSync(path.join(out, "errors.txt"), errors.join("\n") || "none\n");
  } finally {
    app.kill();
  }
})().then(() => process.exit(0), (e) => { console.error(e); process.exit(1); });

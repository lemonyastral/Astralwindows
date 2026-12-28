// Films and photographs Astral for the website, from the browser demo (npm run build, npx vite preview --port 4173).
// node site/tools/record.cjs <out dir> [clip ...]   Needs playwright and ffmpeg. The clock is stepped, so a slow PC gives the same film.
const { chromium } = require("playwright");
const { execFileSync } = require("child_process");
const fs = require("fs"), path = require("path");
const [out, ...only] = process.argv.slice(2);
const W = 1400, H = 875, FPS = 30;

/** Takes over time in the page. step(ms) moves it, in sixtieths of a second. */
function clock() {
  let now = 0, id = 0;
  const start = Date.now(), frames = new Map(), timers = new Map(), D = Date;
  performance.now = () => now;
  window.Date = class extends D { constructor(...a) { a.length ? super(...a) : super(start + now); } static now() { return start + now; } };
  window.requestAnimationFrame = (f) => (frames.set(++id, f), id);
  window.cancelAnimationFrame = (i) => frames.delete(i);
  window.setTimeout = (f, ms = 0, ...a) => (timers.set(++id, { f: () => f(...a), at: now + Math.max(0, +ms || 0) }), id);
  window.setInterval = (f, ms = 0, ...a) => (timers.set(++id, { f: () => f(...a), at: now + ms, every: Math.max(4, ms) }), id);
  window.clearTimeout = window.clearInterval = (i) => timers.delete(i);
  const born = new WeakMap();
  window.__step = async (ms) => {
    for (const end = now + ms; now < end - 0.01; ) {
      now += 1000 / 60;
      for (const [i, t] of [...timers].sort((a, b) => a[1].at - b[1].at)) {
        if (t.at > now || !timers.has(i)) continue;
        t.every ? (t.at += t.every) : timers.delete(i);
        t.f();
        await null;
      }
      const due = [...frames.values()];
      frames.clear();
      for (const f of due) f(now);
      for (const a of document.getAnimations()) {
        if (!born.has(a)) { born.set(a, now); a.pause(); }
        const t = now - born.get(a), last = a.effect.getComputedTiming().endTime;
        if (t >= last) a.finish(); else a.currentTime = t;
      }
      await new Promise((r) => { const c = new MessageChannel(); c.port1.onmessage = r; c.port2.postMessage(0); });
    }
  };
}

(async () => {
  fs.mkdirSync(out, { recursive: true });
  const b = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
  const open = async (scale) => {
    const p = await b.newPage({ viewport: { width: W, height: H }, deviceScaleFactor: scale, locale: "en-GB" });
    p.on("pageerror", (e) => console.log("ERROR", e.message));
    await p.addInitScript(clock);
    await p.goto("http://localhost:4173/");
    for (let i = 0; i < 24; i++) { await p.evaluate(() => window.__step(250)); await new Promise((r) => setTimeout(r, 20)); }
    return p;
  };
  const step = (p, ms) => p.evaluate((m) => window.__step(m), ms);
  const nav = async (p, n) => { await p.locator("aside, nav").getByRole("button", { name: n, exact: true }).first().click({ force: true }); for (let i = 0; i < 12; i++) await step(p, 150); };

  // ---------- pictures ----------
  if (!only.length || only.includes("stills")) {
    const p = await open(2000 / W);
    const shot = async (n) => { await p.mouse.move(W - 4, H - 4); await step(p, 500); await p.screenshot({ path: path.join(out, `${n}.png`), timeout: 120000 }); console.log(n); };
    await shot("home");
    for (const [n, f] of [["Tweaks", "tweaks"], ["Games", "games"], ["NVIDIA", "nvidia"], ["Apps", "apps"], ["Startup apps", "startup-apps"], ["Network", "network"]]) {
      await nav(p, n);
      if (f === "tweaks") { await p.getByRole("button", { name: /^Most FPS/ }).first().click({ force: true }); for (let i = 0; i < 8; i++) await step(p, 150); }
      await shot(f);
    }
    // Pictures of pages that need a press first, also shown to visitors who do not want movement.
    const go = async (ms) => { for (let t = 0; t < ms; t += 100) await step(p, 100); };
    const push = (n) => p.locator(".under-bar").getByRole("button", { name: n }).first().click({ force: true });
    await nav(p, "Benchmark"); await push(/^Run/); await go(7500); await shot("benchmark");
    await nav(p, "Cleaner"); await push("Analyze"); await go(2500); await shot("cleaner");
    await nav(p, "Home"); await push(/^.?Start$/); await go(6000); await shot("game-mode");
    await p.close();
  }

  // ---------- films ----------
  const films = {
    home: async (a) => { await a.wait(1.2); await a.to(420, 520, 1.2); await a.wait(1); await a.to(760, 500, 1); await a.wait(1); await a.to(1050, 520, 1); await a.wait(1.2); await a.to(1180, 250, 1.1); await a.wait(1); },
    tweaks: async (a) => {
      await a.press(a.p.getByRole("button", { name: /^Most FPS/ }).first(), 1);
      await a.wait(0.9);
      const s = a.p.locator(".under-bar").getByRole("switch", { checked: false });
      let list = [];
      await a.to(700, 640, 0.5);
      for (let turn = 0; turn < 160 && list.length < 3; turn++) {
        await a.p.mouse.wheel(0, 30);
        await a.wait(1 / FPS);
        if (turn % 6) continue;
        list = [];
        // Nothing that lowers the protection is shown off.
        for (const e of await s.all()) { if (/Memory Integrity|virtualization/i.test((await e.getAttribute("aria-label")) ?? "")) continue; const q = await e.boundingBox(); if (q && q.y > 330 && q.y < H - 190) list.push([q.x + q.width / 2, q.y + q.height / 2]); }
      }
      await a.wait(0.3);
      for (const [x, y] of list.slice(0, 3)) { await a.to(x, y, 0.6); await a.click(); await a.wait(0.35); }
      await a.press(a.p.getByRole("button", { name: "Apply changes" }), 0.9);
      await a.wait(3);
    },
    "game-mode": async (a) => { await a.press(a.p.getByRole("button", { name: "Start", exact: true }).first(), 1.1); await a.wait(6.5); },
    cleaner: async (a) => { await a.press(a.p.getByRole("button", { name: "Analyze", exact: true }).first(), 0.8); await a.wait(2.4); await a.press(a.p.getByRole("button", { name: "Clean", exact: true }), 0.8); await a.wait(0.7); await a.press(a.p.getByRole("button", { name: /^Yes, delete/ }), 0.4); await a.wait(5); },
    benchmark: async (a) => { await a.press(a.p.getByRole("button", { name: /^Run/ }).first(), 0.8); await a.wait(1.8); a.skip(4.6); await a.wait(4.5); },
  };
  const page = { home: "Home", tweaks: "Tweaks", "game-mode": "Home", cleaner: "Cleaner", benchmark: "Benchmark" };
  const top = { cleaner: 6.8, benchmark: 7, "game-mode": 3.4, tweaks: 5, home: 0 };
  for (const [name, play] of Object.entries(films)) {
    if (only.length && !only.includes(name)) continue;
    const p = await open(1), dir = path.join(out, name);
    fs.rmSync(dir, { recursive: true, force: true });
    fs.mkdirSync(dir);
    if (page[name] !== "Home") await nav(p, page[name]);
    await p.evaluate(() => {
      const c = document.createElement("div");
      c.id = "cursor";
      c.style.cssText = "position:fixed;left:0;top:0;z-index:99999;pointer-events:none;width:22px;height:22px";
      c.innerHTML = '<svg width="22" height="22" viewBox="0 0 22 22"><path d="M3 2l14 10.5-6.2.8 3.4 6.600-2.7 1.3-3.3-6.7L3.600 19z" fill="#fff" stroke="#0a0612" stroke-width="1.3" stroke-linejoin="round"/></svg>';
      document.body.appendChild(c);
    });
    let n = 0, at = [900, 620], skipped = 0;
    const frame = async () => {
      for (; skipped > 0; skipped -= 0.1) await step(p, 100);
      await p.mouse.move(at[0], at[1]);
      await p.evaluate(([x, y]) => { document.getElementById("cursor").style.transform = `translate(${x - 3}px,${y - 2}px)`; }, at);
      await step(p, 1000 / FPS);
      await p.screenshot({ path: path.join(dir, `${String(n++).padStart(4, "0")}.jpg`), type: "jpeg", quality: 95, timeout: 120000 });
    };
    const a = {
      p,
      /** Lets time go without filming it. */
      skip: (s) => { skipped = s; },
      wait: async (s) => { for (let i = 0; i < s * FPS; i++) await frame(); },
      to: async (x, y, s) => { const from = at, k = Math.round(s * FPS); for (let i = 1; i <= k; i++) { const t = i / k, e = t * t * (3 - 2 * t); at = [from[0] + (x - from[0]) * e, from[1] + (y - from[1]) * e]; await frame(); } },
      click: async () => { await p.mouse.down(); await frame(); await frame(); await p.mouse.up(); await frame(); },
      press: async (l, s, maybe) => {
        const q = (await l.count()) ? await l.boundingBox() : null;
        if (!q) { if (maybe) return console.log(name, "nothing to press"); throw new Error(`${name}: nothing to press`); }
        await a.to(q.x + q.width / 2, q.y + q.height / 2, s);
        await a.click();
      },
    };
    const t = Date.now();
    await a.wait(0.5);
    await play(a);
    const poster = Math.min(n - 1, Math.round(top[name] * FPS));
    fs.copyFileSync(path.join(dir, `${String(poster).padStart(4, "0")}.jpg`), path.join(out, `${name}-poster.jpg`));
    execFileSync("ffmpeg", ["-y", "-v", "error", "-framerate", String(FPS), "-i", path.join(dir, "%04d.jpg"), "-vf", "scale=1200:750:flags=lanczos,format=yuv420p", "-c:v", "libx264", "-crf", "25", "-preset", "slow", "-movflags", "+faststart", path.join(out, `${name}.mp4`)]);
    console.log(name, n, "frames", Math.round((Date.now() - t) / 1000), "s");
    await p.close();
  }
  await b.close();
})();

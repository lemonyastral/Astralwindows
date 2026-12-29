(() => {
  "use strict";
  const $ = (q, r = document) => r.querySelector(q), $$ = (q, r = document) => [...r.querySelectorAll(q)];
  const REPO = "lemonyastral/Astralwindows";
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const store = { get: (k) => { try { return localStorage.getItem(k); } catch { return null; } }, set: (k, v) => { try { localStorage.setItem(k, v); } catch { /* private mode */ } } };

  // ---------- language: Swedish is in the page, English sits next to it in data-en ----------
  let lang = store.get("astral.lang") || ((navigator.language || "sv").toLowerCase().startsWith("sv") ? "sv" : "en");
  const onLang = [];
  const both = $$("[data-en]").map((el) => ({ el, sv: el.innerHTML, en: el.dataset.en }));
  const title = { sv: document.title, en: document.title.includes("villkor") ? "Astral: privacy and terms" : "Astral: Windows, stripped down for games" };
  const L = (sv, en) => (lang === "sv" ? sv : en);
  function setLang(l) {
    lang = l;
    document.documentElement.lang = l;
    document.title = title[l];
    both.forEach((b) => (b.el.innerHTML = b[l]));
    $$("[data-lang]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.lang === l)));
    onLang.forEach((f) => f());
  }
  $$("[data-lang]").forEach((b) => b.addEventListener("click", () => (store.set("astral.lang", b.dataset.lang), setLang(b.dataset.lang))));

  const bar = $("header");
  const film = $("#film");
  const solid = () => bar.classList.toggle("solid", film ? scrollY > film.offsetHeight - innerHeight * 1.1 : scrollY > 20);
  addEventListener("scroll", solid, { passive: true });

  if (film) {
    startFilm();
    startProgram();
    startLab();
    startRelease();
  }
  setLang(lang);
  solid();

  // ---------- the film ----------
  function startFilm() {
    const COUNT = 241, EDGE = 0.36;
    const canvas = $("canvas", film), ctx = canvas.getContext("2d", { alpha: false });
    // [fade in from, full from, full until, gone at], in parts of the film
    const WHEN = [[-1, -1, 0.08, 0.13], [0.16, 0.2, 0.26, 0.29], [0.31, 0.35, 0.51, 0.55], [0.56, 0.59, 0.66, 0.69], [0.7, 0.74, 0.82, 0.85], [0.86, 0.885, 0.925, 0.94], [0.955, 0.98, 2, 3]];
    const caps = $$(".cap", film), hint = $(".hint", film), shown = caps.map(() => "");
    const ease = (x) => x * x * (3 - 2 * x), clamp = (x) => Math.min(1, Math.max(0, x));
    let want = 0, at = -1, drawn = -1, dirty = true, running = false, last = 0, speed = 0, room = 1, wide = true;

    // ----- the files. Standing phones get their own set: sharper, and without the empty left part (EDGE). -----
    let small, files, order;
    const kind = () => innerHeight > innerWidth && innerWidth < 600;
    async function load(i, mine) {
      const src = `film/${small ? "s/" : ""}${String(i).padStart(4, "0")}.webp`;
      let got = null;
      try {
        if (location.protocol === "file:") {
          // Opened straight from a folder, fetch is not allowed: use ordinary pictures then.
          got = new Image();
          got.src = src;
          await got.decode();
        } else {
          const r = await fetch(src);
          got = r.ok ? await r.blob() : null;
        }
      } catch { got = null; /* a missing picture only makes the film a little less smooth */ }
      if (got && mine === files) { mine[i] = got; if (drawn < 0) wake(); else decode(); }
    }
    async function begin() {
      small = kind();
      const mine = (files = new Array(COUNT));
      for (const b of ready.values()) b.close();
      ready.clear();
      drawn = -1;
      await load(0, mine);
      // Coarse first, so that scrolling works at once, then every picture in between.
      const seen = new Set([0]);
      order = [];
      for (const step of [48, 24, 12, 6, 3, 1]) for (let i = 0; i < COUNT; i += step) if (!seen.has(i)) seen.add(i), order.push(i);
      const todo = order;
      await Promise.all(Array.from({ length: 6 }, async () => { for (let i; mine === files && (i = todo.shift()) !== undefined; ) await load(i, mine); }));
    }

    // ----- unpacking, in helpers beside the page so that scrolling never waits for it -----
    const ready = new Map(), making = new Set(), HOLD = 12, AHEAD = 14, BEHIND = 6;
    const lanes = Math.min(4, Math.max(2, (navigator.hardwareConcurrency || 4) - 1));
    const helpers = [], calls = new Map();
    let turn = 0;
    try {
      const code = URL.createObjectURL(new Blob(["onmessage=async(e)=>{let b=null;try{b=await createImageBitmap(e.data.f)}catch{}postMessage({n:e.data.n,b},b?[b]:[])}"], { type: "text/javascript" }));
      for (let k = 0; k < lanes; k++) {
        const w = new Worker(code);
        w.onmessage = (e) => { const c = calls.get(e.data.n); calls.delete(e.data.n); if (c) c(e.data.b); };
        // Helpers can be forbidden where the page is shown. Then the page does it itself.
        w.onerror = () => { helpers.length = 0; for (const c of calls.values()) c(null); calls.clear(); };
        helpers.push(w);
      }
    } catch { helpers.length = 0; }
    const unpack = (f) => (helpers.length && f instanceof Blob
      ? new Promise((done) => { const n = ++turn; calls.set(n, done); helpers[n % helpers.length].postMessage({ n, f }); }).then((b) => b || createImageBitmap(f))
      : createImageBitmap(f));

    /** The most useful picture that is not unpacked yet: first along the way we scroll, then a thin row through the whole film. */
    function next() {
      const from = Math.round(at < 0 ? 0 : at), way = speed < 0 ? -1 : 1, step = Math.max(1, Math.min(6, Math.round(Math.abs(speed))));
      const free = (i) => i >= 0 && i < COUNT && files[i] && !ready.has(i) && !making.has(i);
      for (let k = 0; k <= AHEAD; k++) if (free(from + way * k * step)) return from + way * k * step;
      for (let k = 1; k <= BEHIND; k++) if (free(from - way * k)) return from - way * k;
      for (let i = 0; i < COUNT; i += HOLD) if (free(i)) return i;
      return -1;
    }
    function decode() {
      while (making.size < lanes) {
        const i = next();
        if (i < 0) return;
        const mine = files;
        making.add(i);
        unpack(mine[i]).then((b) => {
          making.delete(i);
          if (mine !== files) return b.close();
          ready.set(i, b);
          // Only wake the page when this picture is better than the one it shows.
          if (drawn < 0 || Math.abs(i - at) < Math.abs(drawn - at)) wake();
          decode();
        }, () => { making.delete(i); mine[i] = undefined; });
      }
    }
    function tidy() {
      const far = (AHEAD + 2) * Math.max(1, Math.min(6, Math.round(Math.abs(speed))));
      for (const [i, b] of ready) if (i % HOLD && i !== drawn && Math.abs(i - at) > far) { b.close(); ready.delete(i); }
    }

    // ----- drawing -----
    function size() {
      room = Math.max(1, film.offsetHeight - innerHeight);
      wide = innerWidth > innerHeight || innerWidth > 960;
      // More dots than the film has would cost time and show nothing.
      const cw = canvas.clientWidth, ch = canvas.clientHeight, r = Math.min(devicePixelRatio || 1, 2, Math.max(1, (wide ? 1920 : 1100) / cw));
      const w = Math.round(cw * r), h = Math.round(ch * r);
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      if (w < h) film.style.setProperty("--cut", `${(Math.min(h * 0.6, w * 1.75 * 0.5625) / h) * 100}%`);
      dirty = true;
    }
    // The same move to the right as in the film itself (memory and Game Mode chapters).
    const side = (q) => { const st = (a, b) => ease(clamp((q - a) / (b - a))); return 0.3 * st(0.53, 0.585) * (1 - st(0.665, 0.71)) + 0.18 * st(0.835, 0.88) * (1 - st(0.93, 0.965)); };
    function draw(im, i) {
      const W = canvas.width, H = canvas.height, left = small ? EDGE : 0;
      let w, h, x, y = 0;
      if (W < H) {
        // Standing screen: the computer is at two thirds of the picture, so bring it to the middle.
        h = Math.min(H * 0.6, W * 1.75 * 0.5625); w = h / 0.5625;
        x = W / 2 - w * Math.min(0.672 + side(i / (COUNT - 1)) / 2, 1 - W / 2 / w);
        ctx.fillStyle = "#030209";
        ctx.fillRect(0, h - 1, W, H);
      } else {
        w = Math.max(W, H / 0.5625); h = w * 0.5625; x = (W - w) * 0.62; y = (H - h) / 2;
        if (left) ctx.fillRect(0, 0, W, H);
      }
      ctx.drawImage(im, x + w * left, y, w * (1 - left), h);
    }
    function words(q) {
      caps.forEach((c, i) => {
        const [a, b, d, e] = WHEN[i];
        const inn = ease(clamp((q - a) / (b - a || 1))), out = ease(clamp((q - d) / (e - d))), o = (inn * (1 - out)).toFixed(3);
        const move = calm.matches ? 0 : ((1 - inn) * 2.5 - out * 2.5).toFixed(2), now = `${o} ${move} ${wide}`;
        if (now === shown[i]) return;
        shown[i] = now;
        c.style.opacity = o;
        c.style.visibility = o < 0.02 ? "hidden" : "visible";
        c.style.transform = `translate3d(0,calc(${wide ? "-50%" : "0%"} + ${move}rem),0)`;
      });
      hint.style.opacity = q > 0.015 ? 0 : 1;
    }
    function tick(t) {
      const dt = Math.min(0.05, Math.max(0.004, (t - last) / 1000)), goal = want * (COUNT - 1), was = at;
      last = t;
      at = at < 0 || calm.matches ? goal : at + (goal - at) * (1 - Math.exp(-dt * 10));
      if (Math.abs(goal - at) < 0.05) at = goal;
      speed = was < 0 ? 0 : speed * 0.7 + (at - was) * 0.3;
      let best = -1, gap = 1e9;
      for (const i of ready.keys()) { const g = Math.abs(i - at); if (g < gap) { gap = g; best = i; } }
      if (best >= 0 && (best !== drawn || dirty)) { draw(ready.get(best), best); drawn = best; dirty = false; }
      words(at / (COUNT - 1));
      tidy();
      decode();
      if (at !== goal) requestAnimationFrame(tick);
      else running = false;
    }
    function wake() { if (!running) { running = true; last = performance.now() - 16; requestAnimationFrame(tick); } }
    function scroll() {
      const q = clamp(scrollY / room);
      if (q !== want) { want = q; wake(); }
    }
    addEventListener("scroll", scroll, { passive: true });
    addEventListener("resize", () => { size(); scroll(); wake(); if (kind() !== small) begin(); });
    size();
    scroll();
    words(want);
    begin();
  }

  // ---------- pictures and films of the program ----------
  function startProgram() {
    const box = $("#screen"), tabs = $$("[role=tab]");
    let seen = false;
    function show(tab, focus) {
      tabs.forEach((x) => { const on = x === tab; x.setAttribute("aria-selected", String(on)); x.tabIndex = on ? 0 : -1; });
      if (focus) tab.focus();
      const m = tab.dataset.m, film = tab.dataset.v === "1" && !calm.matches;
      let el = $(`[data-s="${m}"]`, box);
      if (!el) {
        el = document.createElement(film ? "video" : "img");
        el.dataset.s = m;
        if (film) { el.muted = el.loop = el.playsInline = true; el.poster = `media/${m}-poster.webp`; el.src = `media/${m}.mp4`; }
        else { el.src = `media/${m}.webp`; el.alt = `Astral: ${$("b", tab).textContent}`; }
        box.append(el);
        void el.offsetWidth;
      }
      [...box.children].forEach((c) => { const on = c === el; c.classList.toggle("on", on); if (c.pause && !on) c.pause(); });
      if (el.play && seen) { el.currentTime = 0; el.play().catch(() => {}); }
    }
    tabs.forEach((x, i) => {
      x.addEventListener("click", () => show(x));
      x.addEventListener("keydown", (e) => {
        const d = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
        if (d) { e.preventDefault(); show(tabs[(i + d + tabs.length) % tabs.length], true); }
      });
    });
    new IntersectionObserver(([e]) => {
      if (e.isIntersecting && !box.children.length) show(tabs[0]);
      seen = e.isIntersecting;
      const v = $("video.on", box);
      if (v) seen ? v.play().catch(() => {}) : v.pause();
    }, { rootMargin: "200px" }).observe(box);
  }

  // ---------- every tweak and the console ----------
  function startLab() {
    const all = window.TWEAKS || [], on = new Set(), rows = $(".rows"), log = $(".log"), tools = $(".tools"), undo = $("[data-undo]");
    const cats = ["Gaming", "Performance", "Privacy", "Appearance", "Network", "Experimental"];
    let cat = "Gaming", q = "";
    const line = (cls, text) => { const p = document.createElement("p"); p.className = cls; p.textContent = text; log.append(p); while (log.children.length > 300) log.firstChild.remove(); log.scrollTop = log.scrollHeight; };
    const back = (l) => l.replace(/: (.*) -> (.*)$/, (_, a, b) => `: ${b} -> ${a}`).replace(/: off$/, ": on").replace(/ off$/, " on").replace("Ultimate Performance", "your own plan again");
    function set(t, value) {
      value ? on.add(t) : on.delete(t);
      line("h", `${t.t}: turn ${value ? "on" : "off"}`);
      t.l.forEach((l) => line("c", value ? l : back(l)));
      line("o", "Done");
      undo.disabled = !on.size;
    }
    function draw() {
      const w = q.toLowerCase().split(/\s+/).filter(Boolean);
      const list = all.filter((t) => (w.length ? w.every((x) => `${t.t} ${t.s} ${t.c}`.toLowerCase().includes(x)) : t.c === cat));
      rows.replaceChildren(...list.map((t) => {
        const b = document.createElement("button");
        b.className = "row";
        b.setAttribute("role", "switch");
        b.setAttribute("aria-checked", String(on.has(t)));
        const d = document.createElement("div"), n = document.createElement("b"), s = document.createElement("small"), k = document.createElement("span");
        n.textContent = t.t; s.textContent = t.s; k.className = "sw";
        d.append(n, s);
        if (t.r) { const r = document.createElement("small"); r.className = "risk"; r.textContent = t.r; d.append(r); }
        b.append(d, k);
        b.addEventListener("click", () => { set(t, !on.has(t)); b.setAttribute("aria-checked", String(on.has(t))); });
        return b;
      }));
      if (!list.length) { const p = document.createElement("p"); p.className = "row"; p.textContent = L("Inget matchar. Prova ett annat ord.", "Nothing matches. Try another word."); rows.append(p); }
      rows.scrollTop = 0;
      $$("button", tools).forEach((b) => b.setAttribute("aria-pressed", String(!q && b.dataset.c === cat)));
    }
    cats.forEach((c) => {
      const b = document.createElement("button");
      b.dataset.c = c;
      b.textContent = `${c} ${all.filter((t) => t.c === c).length}`;
      b.addEventListener("click", () => { cat = c; q = input.value = ""; draw(); });
      tools.append(b);
    });
    const input = document.createElement("input");
    input.type = "search";
    input.addEventListener("input", () => { q = input.value.trim(); draw(); });
    tools.append(input);
    undo.addEventListener("click", () => { [...on].reverse().forEach((t) => set(t, false)); draw(); });
    line("i", "Preview on the website. Nothing is changed on this PC.");
    line("i", "The values before the arrow are Windows' own.");
    onLang.push(() => { input.placeholder = L("Sök bland alla", "Search all of them"); input.setAttribute("aria-label", input.placeholder); draw(); });
  }

  // ---------- the newest version, straight from GitHub ----------
  function startRelease() {
    let rel; // undefined: not known, null: nothing released yet
    const facts = $(".facts"), news = $("[data-news]"), newsText = news.innerHTML;
    const day = (iso) => new Date(iso).toLocaleDateString(lang === "sv" ? "sv-SE" : "en-GB", { day: "numeric", month: "long", year: "numeric" });
    function show() {
      if (rel === undefined) return;
      const file = rel && rel.assets.find((a) => a.name === "Astral-Windows-Tool-Setup.exe");
      if (!file) {
        $$("[data-get]").forEach((a) => { a.href = "#hamta"; if (a.closest("#hamta")) a.hidden = true; });
        $("[data-meta]").textContent = L("Första versionen släpps snart · Windows 11", "The first version is coming soon · Windows 11");
        $("[data-gettitle]").textContent = L("Snart här", "Coming soon");
        $("[data-getlead]").textContent = L("Den första versionen är inte släppt än. Så fort den är det går den att hämta här.", "The first version is not out yet. As soon as it is, you can download it here.");
        $(".news").hidden = true;
        return;
      }
      const version = rel.tag_name.replace(/^v/, ""), mb = (file.size / 1048576).toLocaleString(lang === "sv" ? "sv-SE" : "en-GB", { maximumFractionDigits: 1 });
      // The site can carry the program itself (tools/pack.py). GitHub takes over as soon as there is a newer one.
      if (document.documentElement.dataset.own !== version) $$("[data-get]").forEach((a) => { a.href = file.browser_download_url; a.removeAttribute("download"); });
      $("[data-meta]").textContent = `Version ${version} · ${mb} MB · Windows 11`;
      const rows = [["Version", `${version} beta`], [L("Släppt", "Released"), day(rel.published_at)], [L("Storlek", "Size"), `${mb} MB`]];
      if ((file.digest || "").startsWith("sha256:")) rows.push(["SHA-256", file.digest.slice(7)]);
      facts.replaceChildren(...rows.flatMap(([k, v]) => {
        const a = document.createElement("dt"), b = document.createElement("dd");
        a.textContent = k;
        if (k === "SHA-256") { const c = document.createElement("code"); c.textContent = v; b.append(c); } else b.textContent = v;
        return [a, b];
      }));
      facts.hidden = false;
      // Only plain text and list rows are taken from GitHub, never its markup.
      const lines = (rel.body || "").split(/\r?\n/).map((l) => l.trim()).filter(Boolean).slice(0, 24);
      if (lines.length) {
        news.replaceChildren();
        let ul = null;
        lines.forEach((l) => {
          const item = /^[-*]\s/.test(l), el = document.createElement(item ? "li" : "p");
          el.textContent = l.replace(/^[-*#]+\s*/, "").replace(/\*\*|`/g, "");
          if (item) { if (!ul) news.append((ul = document.createElement("ul"))); ul.append(el); } else { ul = null; news.append(el); }
        });
        const more = document.createElement("p");
        more.innerHTML = `<a href="https://github.com/${REPO}/releases">${L("Alla versioner på GitHub", "Every version on GitHub")}</a>`;
        news.append(more);
      } else news.innerHTML = newsText;
    }
    onLang.push(show);
    (async () => {
      try {
        const saved = JSON.parse(sessionStorage.getItem("astral.release") || "null");
        if (saved && Date.now() - saved.t < 6e5) rel = saved.r;
      } catch { /* ask again */ }
      if (rel === undefined) {
        try {
          const r = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, { headers: { Accept: "application/vnd.github+json" } });
          if (r.status === 404) rel = null;
          else if (r.ok) { const j = await r.json(); rel = { tag_name: j.tag_name, published_at: j.published_at, body: j.body, assets: j.assets.map(({ name, size, digest, browser_download_url }) => ({ name, size, digest, browser_download_url })) }; }
          if (rel !== undefined) try { sessionStorage.setItem("astral.release", JSON.stringify({ t: Date.now(), r: rel })); } catch { /* fine */ }
        } catch { /* the button already points to GitHub's own link to the newest file */ }
      }
      show();
    })();
  }
})();

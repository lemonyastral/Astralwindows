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
    const COUNT = 121, KEEP = 9;
    const canvas = $("canvas", film), ctx = canvas.getContext("2d", { alpha: false });
    const small = Math.min(innerWidth, innerHeight) < 600 || (navigator.connection && navigator.connection.saveData);
    const src = (i) => `film/${small ? "s/" : ""}${String(i).padStart(4, "0")}.webp`;
    const blobs = new Array(COUNT), ready = new Map(), making = new Set();
    // [fade in from, full from, full until, gone at], in parts of the film
    const WHEN = [[-1, -1, 0.08, 0.13], [0.16, 0.2, 0.26, 0.29], [0.31, 0.35, 0.51, 0.55], [0.56, 0.59, 0.66, 0.69], [0.7, 0.74, 0.82, 0.85], [0.86, 0.885, 0.925, 0.94], [0.955, 0.98, 2, 3]];
    const caps = $$(".cap", film), hint = $(".hint", film);
    let want = 0, at = -1, drawn = null, dirty = true, running = false, last = 0;

    async function load(i) {
      if (blobs[i]) return;
      try {
        const r = await fetch(src(i));
        if (r.ok) blobs[i] = await r.blob();
      } catch { /* a missing picture only makes the film a little less smooth */ }
      dirty = true;
      wake();
    }
    // Opened straight from a folder, fetch is not allowed: use ordinary pictures then.
    function loadPlain(i) {
      return new Promise((done) => {
        const im = new Image();
        im.onload = () => (ready.set(i, im), (blobs[i] = "img"), (dirty = true), wake(), done());
        im.onerror = done;
        im.src = src(i);
      });
    }
    // Coarse first, so that scrolling works at once, then every picture in between.
    (async () => {
      const get = location.protocol === "file:" ? loadPlain : load;
      await get(0);
      const order = [];
      for (const step of [16, 8, 4, 2, 1]) for (let i = 0; i < COUNT; i += step) if (!order.includes(i)) order.push(i);
      const next = async () => { for (let i; (i = order.shift()) !== undefined; ) await get(i); };
      await Promise.all(Array.from({ length: 6 }, next));
    })();

    function picture(f) {
      let best = -1;
      for (let d = 0; d < COUNT && best < 0; d++) best = blobs[f - d] ? f - d : blobs[f + d] ? f + d : -1;
      if (best < 0) return null;
      for (let i = Math.max(0, best - 3); i <= Math.min(COUNT - 1, best + 3); i++) {
        if (blobs[i] instanceof Blob && !ready.has(i) && !making.has(i)) {
          making.add(i);
          createImageBitmap(blobs[i]).then((b) => { ready.set(i, b); making.delete(i); dirty = true; wake(); }, () => making.delete(i));
        }
      }
      for (const [i, b] of ready) if (Math.abs(i - best) > KEEP && b.close) { b.close(); ready.delete(i); }
      let near = null, gap = 1e9;
      for (const [i, b] of ready) if (Math.abs(i - f) < gap) { gap = Math.abs(i - f); near = b; }
      return near;
    }

    function size() {
      const r = Math.min(devicePixelRatio || 1, 2), w = Math.round(canvas.clientWidth * r), h = Math.round(canvas.clientHeight * r);
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; dirty = true; }
    }
    function draw(im) {
      const W = canvas.width, H = canvas.height, a = im.width / im.height;
      ctx.fillStyle = "#030209";
      ctx.fillRect(0, 0, W, H);
      ctx.imageSmoothingQuality = "high";
      if (W < H) {
        // Standing screen: the computer is at two thirds of the picture, so bring it to the middle.
        const h = Math.min(H * 0.6, (W * 1.75) / a), w = h * a;
        const mid = Math.min(0.672 + side(at / (COUNT - 1)) / 2, 1 - W / 2 / w);
        ctx.drawImage(im, W / 2 - w * mid, 0, w, h);
        canvas.parentElement.style.setProperty("--cut", `${(h / H) * 100}%`);
      } else {
        const k = Math.max(W / im.width, H / im.height), w = im.width * k, h = im.height * k;
        ctx.drawImage(im, (W - w) * 0.62, (H - h) * 0.5, w, h);
      }
    }
    // The same move to the right as in the film itself (memory and Game Mode chapters).
    const side = (q) => { const st = (a, b) => ease(clamp((q - a) / (b - a))); return 0.3 * st(0.53, 0.585) * (1 - st(0.665, 0.71)) + 0.18 * st(0.835, 0.88) * (1 - st(0.93, 0.965)); };
    const ease = (x) => x * x * (3 - 2 * x), clamp = (x) => Math.min(1, Math.max(0, x));
    function words(q) {
      const up = innerWidth > innerHeight || innerWidth > 960;
      caps.forEach((c, i) => {
        const [a, b, d, e] = WHEN[i];
        const inn = ease(clamp((q - a) / (b - a || 1))), out = ease(clamp((q - d) / (e - d))), o = inn * (1 - out);
        c.style.opacity = o;
        c.style.visibility = o < 0.02 ? "hidden" : "visible";
        c.style.transform = `translateY(calc(${up ? "-50%" : "0%"} + ${calm.matches ? 0 : ((1 - inn) * 2.5 - out * 2.5).toFixed(2)}rem))`;
      });
      hint.style.opacity = q > 0.015 ? 0 : 1;
    }
    function tick(t) {
      const dt = Math.min(0.05, (t - last) / 1000 || 0.016);
      last = t;
      size();
      const goal = want * (COUNT - 1);
      at = at < 0 || calm.matches ? goal : at + (goal - at) * (1 - Math.exp(-dt * 11));
      if (Math.abs(goal - at) < 0.02) at = goal;
      const im = picture(Math.round(at));
      if (im && (im !== drawn || dirty)) { draw(im); drawn = im; }
      dirty = false;
      words(at / (COUNT - 1));
      if (at !== goal || making.size) requestAnimationFrame(tick);
      else running = false;
    }
    function wake() { if (!running) { running = true; last = performance.now(); requestAnimationFrame(tick); } }
    function scroll() {
      const r = film.getBoundingClientRect();
      const q = clamp(-r.top / Math.max(1, r.height - innerHeight));
      if (q !== want) { want = q; wake(); }
    }
    addEventListener("scroll", scroll, { passive: true });
    addEventListener("resize", () => { dirty = true; scroll(); wake(); });
    scroll();
    wake();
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
    const cats = ["Gaming", "Performance", "Privacy", "Appearance", "Network"];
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
        d.append(n, s); b.append(d, k);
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
      $$("[data-get]").forEach((a) => (a.href = file.browser_download_url));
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

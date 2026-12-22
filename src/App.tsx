import { AnimatePresence, motion } from "framer-motion";
import { useCallback, useEffect, useRef, useState } from "react";
import { Burst, Launch } from "./components/Effects";
import CommandPalette, { type Command } from "./components/CommandPalette";
import Icon from "./components/Icon";
import Starfield from "./components/Starfield";
import Sidebar, { type Page } from "./components/Sidebar";
import Splash from "./components/Splash";
import { api } from "./lib/api";
import { loadSettings, saveSettings } from "./lib/settings";
import type { AppInfo, Change, HardwareInfo, Listing, LiveHardware, Settings, Stats } from "./lib/types";
import Benchmark from "./pages/Benchmark";
import Dashboard, { type Activity } from "./pages/Dashboard";
import Cleaner from "./pages/Cleaner";
import Debloat from "./pages/Debloat";
import Network from "./pages/Network";
import SettingsPage from "./pages/SettingsPage";
import Startup from "./pages/Startup";
import Tweaks from "./pages/Tweaks";

interface Notice {
  kind: "ok" | "error" | "info";
  text: string;
}

const HISTORY = 30;
const push = (arr: number[], v: number) => [...arr, v].slice(-HISTORY);

function loadActivity(): Activity[] {
  try {
    const raw = localStorage.getItem("astral.activity");
    return raw ? (JSON.parse(raw) as Activity[]) : [];
  } catch {
    return [];
  }
}

export default function App() {
  const [ready, setReady] = useState(false);
  const [splashDone, setSplashDone] = useState(false);
  const [splashMsg, setSplashMsg] = useState("Starting up");
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [listing, setListing] = useState<Listing>({ categories: [], tweaks: [] });
  const [settings, setSettings] = useState<Settings>(loadSettings);
  const tweaks = listing.tweaks;
  const [game, setGame] = useState(false);
  const [page, setPage] = useState<Page>("dashboard");
  const [recommend, setRecommend] = useState(0);
  const [stats, setStats] = useState<Stats | null>(null);
  const [history, setHistory] = useState({ cpu: [] as number[], mem: [] as number[], lat: [] as number[], gpu: [] as number[] });
  const [live, setLive] = useState<LiveHardware | null>(null);
  const [hw, setHw] = useState<HardwareInfo | null>(null);
  const [activity, setActivity] = useState<Activity[]>(loadActivity);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [palette, setPalette] = useState(false);
  const [jump, setJump] = useState({ query: "", n: 0 });
  const [launch, setLaunch] = useState<"start" | "stop" | null>(null);
  const [burst, setBurst] = useState(0);
  const restoreDone = useRef(false);
  const noticeTimer = useRef<number>();

  const say = useCallback((n: Notice) => {
    setNotice(n);
    window.clearTimeout(noticeTimer.current);
    noticeTimer.current = window.setTimeout(() => setNotice(null), n.kind === "error" ? 9000 : 5000);
  }, []);

  const log = useCallback((text: string) => {
    setActivity((prev) => {
      const next = [{ t: Date.now(), text }, ...prev].slice(0, 20);
      try {
        localStorage.setItem("astral.activity", JSON.stringify(next));
      } catch {
        /* storage can be unavailable; the log then lasts for this session only */
      }
      return next;
    });
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalette((v) => !v);
      }
    };
    const onMove = (e: PointerEvent) => {
      const card = (e.target as Element).closest?.<HTMLElement>(".card");
      if (!card) return;
      const r = card.getBoundingClientRect();
      card.style.setProperty("--mx", `${e.clientX - r.left}px`);
      card.style.setProperty("--my", `${e.clientY - r.top}px`);
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("pointermove", onMove);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("pointermove", onMove);
    };
  }, []);

  // Startup: load everything once, keep the splash for at least 1.8 seconds.
  useEffect(() => {
    let alive = true;
    const minimum = new Promise((r) => setTimeout(r, 1800));
    (async () => {
      try {
        setSplashMsg("Checking your system");
        const [i, t, g] = await Promise.all([api.appInfo(), api.listTweaks(), api.gameModeStatus()]);
        if (!alive) return;
        setInfo(i);
        setListing(t);
        setGame(g);
        setSplashMsg("Ready");
      } catch (e) {
        if (!alive) return;
        setInfo({ version: "0.1.0", is_admin: false, os: "Windows", journal_path: "" });
        say({ kind: "error", text: (e as Error).message });
      }
      await minimum;
      if (!alive) return;
      setReady(true);
      setSplashDone(true);
    })();
    return () => {
      alive = false;
    };
  }, [say]);

  // Live numbers every 2 seconds.
  useEffect(() => {
    if (!ready) return;
    let alive = true;
    let running = false;
    const tick = async () => {
      if (running) return;
      running = true;
      try {
        const s = await api.stats();
        if (!alive) return;
        setStats(s);
        setHistory((h) => ({ ...h, cpu: push(h.cpu, s.cpu), mem: push(h.mem, s.mem_used_gb), lat: push(h.lat, s.latency_ms ?? 0) }));
      } catch {
        /* a missed reading is not worth an error */
      } finally {
        running = false;
      }
    };
    tick();
    const id = window.setInterval(tick, 2000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [ready]);

  // Hardware: facts once, then temperatures, GPU load and speeds every 4 seconds.
  useEffect(() => {
    if (!ready) return;
    let alive = true;
    let running = false;
    api.hardwareInfo().then((h) => alive && setHw(h)).catch(() => {});
    const tick = async () => {
      if (running) return;
      running = true;
      try {
        const l = await api.liveHardware();
        if (!alive) return;
        setLive(l);
        setHistory((h) => ({ ...h, gpu: push(h.gpu, l.gpus[0]?.usage_pct ?? 0) }));
      } catch {
        /* a missed reading is not worth an error */
      } finally {
        running = false;
      }
    };
    tick();
    const id = window.setInterval(tick, 4000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [ready]);

  async function createRestorePoint() {
    try {
      const r = await api.createRestorePoint();
      restoreDone.current = true;
      log(r.created ? "Restore point created" : "Restore point skipped by Windows");
      say({ kind: r.created ? "ok" : "info", text: r.message });
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    }
  }

  async function applyChanges(changes: Change[]) {
    if (changes.length === 0) return;
    if (settings.restorePointFirst && !restoreDone.current) {
      try {
        const r = await api.createRestorePoint();
        restoreDone.current = true;
        log(r.created ? "Restore point created" : "Restore point skipped by Windows");
        if (!r.created) say({ kind: "info", text: r.message });
      } catch (e) {
        // Astral's own journal still makes every change reversible, so carry on and say so.
        say({ kind: "info", text: `${(e as Error).message} Continuing: every change can still be undone from Astral.` });
      }
    }
    const failed: string[] = [];
    const notes = new Set<string>();
    let done = 0;
    for (const c of changes) {
      const t = tweaks.find((x) => x.id === c.id);
      const name = t?.title ?? c.id;
      try {
        if ("option" in c) {
          setListing(await api.setChoice(c.id, c.option));
          log(`${name}: ${t?.options.find((o) => o.id === c.option)?.label ?? c.option}`);
          if (c.option !== t?.baseline && t?.note) notes.add(t.note);
        } else {
          setListing(await api.setTweak(c.id, c.enabled));
          log(`${name} ${c.enabled ? "turned on" : "turned off"}`);
          if (c.enabled && t?.note) notes.add(t.note);
        }
        done++;
      } catch (e) {
        failed.push(`${name}: ${(e as Error).message}`);
      }
    }
    if (failed.length) say({ kind: "error", text: failed.join(" ") });
    else setBurst((n) => n + 1);
    if (!failed.length) say({ kind: "ok", text: `${done} ${done === 1 ? "change" : "changes"} applied.${notes.size ? " " + [...notes].join(" ") : ""}` });
  }

  function changeSettings(s: Settings) {
    setSettings(s);
    saveSettings(s);
  }

  async function setGameMode(active: boolean) {
    setLaunch(active ? "start" : "stop");
    // The sequence gets time to play even when Windows answers at once.
    const shown = new Promise((r) => setTimeout(r, settings.reduceMotion ? 0 : 1900));
    try {
      const now = await api.gameMode(active, settings.gamePowerPlan, settings.gamePauseServices);
      setGame(now);
      setListing(await api.listTweaks());
      log(now ? "Game Mode started" : "Game Mode stopped, settings restored");
      await shown;
      if (now) setBurst((n) => n + 1);
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setLaunch(null);
    }
  }

  const launchSteps =
    launch === "stop"
      ? ["Bringing back your power plan", "Starting paused services again"]
      : ["Remembering how Windows looks now", ...(settings.gamePowerPlan ? ["Performance power plan"] : []), ...(settings.gamePauseServices ? ["Pausing background services"] : [])];

  async function undoAll() {
    try {
      const undone = await api.revertAll();
      setGame(false);
      setListing(await api.listTweaks());
      log("Everything undone");
      setBurst((n) => n + 1);
      say({ kind: "ok", text: undone.length ? `Undid ${undone.length} ${undone.length === 1 ? "change" : "changes"}. Windows is back to how it was.` : "Nothing to undo. Windows is already as Astral found it." });
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    }
  }

  const recommended = () => {
    setRecommend((n) => n + 1);
    setPage("tweaks");
  };

  const commands: Command[] = [
    { id: "game", label: game ? "Stop Game Mode" : "Start Game Mode", hint: "Action", icon: "bolt", run: () => void setGameMode(!game) },
    { id: "restore", label: "Create restore point", hint: "Action", icon: "shieldCheck", run: () => void createRestorePoint() },
    ...([["dashboard", "Dashboard", "dashboard"], ["tweaks", "Windows Tweaks", "sliders"], ["cleaner", "Cleaner", "sparkle"], ["benchmark", "Benchmark", "chart"], ["debloat", "Debloat", "trash"], ["startup", "Startup apps", "power"], ["network", "Network", "wifi"], ["settings", "Settings", "cog"]] as const).map(
      ([id, label, icon]) => ({ id, label, icon, hint: "Page", run: () => setPage(id) }),
    ),
    ...tweaks.filter((t) => settings.showAdvanced || !t.advanced).map((t) => ({ id: `t-${t.id}`, label: t.title, hint: `Tweak in ${t.category}`, icon: "sliders" as const, run: () => { setJump((j) => ({ query: t.title, n: j.n + 1 })); setPage("tweaks"); } })),
  ];

  return (
    <div className="relative flex h-full flex-col overflow-clip bg-void" data-motion={settings.reduceMotion ? "reduced" : undefined}>
      <div className="nebula" aria-hidden="true" />
      <Starfield warp={game || launch === "start"} still={settings.reduceMotion} />
      <Launch state={launch} steps={launchSteps} />
      {!settings.reduceMotion && <Burst n={burst} />}
      <CommandPalette open={palette} onClose={() => setPalette(false)} commands={commands} />

      {info && (
        <div className="relative flex min-h-0 w-full flex-1 flex-col">
          <Sidebar onSearch={() => setPalette(true)} page={page} onNavigate={setPage} onUndoAll={undoAll} />
          <main className="min-h-0 w-full flex-1 overflow-y-auto">
            <AnimatePresence mode="wait">
              <motion.div key={page} initial={{ opacity: 0, y: 22, scale: 0.985, filter: "blur(8px)" }} animate={{ opacity: 1, y: 0, scale: 1, filter: "blur(0px)", transitionEnd: { filter: "none", transform: "none" } }} exit={{ opacity: 0, scale: 1.01, filter: "blur(6px)" }} transition={{ duration: 0.26 }} className="mx-auto min-h-full w-full max-w-[1240px]">
                {page === "dashboard" && (
                  <Dashboard info={info} tweaks={tweaks} game={game} onGame={setGameMode} stats={stats} history={history} live={live} hw={hw} onRestorePoint={createRestorePoint} activity={activity} onNavigate={setPage} onRecommended={recommended} />
                )}
                {page === "tweaks" && <Tweaks jump={jump} onJumped={() => setJump({ query: "", n: 0 })} listing={listing} recommend={recommend} showAdvanced={settings.showAdvanced} onApply={applyChanges} />}
                {page === "cleaner" && <Cleaner say={say} log={log} />}
                {page === "debloat" && <Debloat say={say} log={log} />}
                {page === "startup" && <Startup say={say} log={log} />}
                {page === "network" && <Network say={say} log={log} />}
                {page === "settings" && <SettingsPage info={info} settings={settings} onChange={changeSettings} />}
                {page === "benchmark" && <Benchmark say={say} log={log} />}
              </motion.div>
            </AnimatePresence>
          </main>
        </div>
      )}

      <AnimatePresence>
        {notice && (
          <motion.div
            key={notice.text}
            role="status"
            initial={{ opacity: 0, y: 20, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 12 }}
            className="fixed right-6 bottom-6 z-40 flex max-w-[460px] items-start gap-3 rounded-2xl border bg-[rgba(14,15,22,.97)] px-[18px] py-4 text-[13.5px] leading-relaxed shadow-2xl"
            style={{ borderColor: notice.kind === "error" ? "rgba(255,194,122,.5)" : "rgba(185,156,248,.35)" }}
          >
            <span className="mt-0.5 shrink-0">
              <Icon name={notice.kind === "error" ? "alert" : notice.kind === "ok" ? "shieldCheck" : "info"} size={18} color={notice.kind === "error" ? "var(--color-amber)" : "var(--color-accent)"} />
            </span>
            <span className="flex-1">{notice.text}</span>
            <button aria-label="Dismiss" className="shrink-0 text-dim hover:text-white" onClick={() => setNotice(null)}>
              <Icon name="x" size={16} />
            </button>
          </motion.div>
        )}
      </AnimatePresence>

      <AnimatePresence>{!splashDone && <Splash message={splashMsg} />}</AnimatePresence>
    </div>
  );
}

import { AnimatePresence, motion } from "framer-motion";
import { useCallback, useEffect, useRef, useState } from "react";
import Space, { type Sequence } from "./components/Space";
import { centerOf, core, corePoint, spark } from "./lib/core3d";
import Console from "./components/Console";
import CommandPalette, { type Command } from "./components/CommandPalette";
import Icon from "./components/Icon";
import Sidebar, { type Page } from "./components/Sidebar";
import Splash from "./components/Splash";
import UpdatePanel from "./components/UpdatePanel";
import { api } from "./lib/api";
import { loadSettings, saveSettings } from "./lib/settings";
import type { GameProfile, Finding, Job, AppInfo, Change, HardwareInfo, Listing, LiveHardware, Settings, Stats, TweakInfo, Update } from "./lib/types";
import Benchmark from "./pages/Benchmark";
import Dashboard, { type Activity } from "./pages/Dashboard";
import Cleaner from "./pages/Cleaner";
import Apps from "./pages/Apps";
import Windows from "./pages/Windows";
import JobCard from "./components/JobCard";
import Games from "./pages/Games";
import Drivers from "./pages/Drivers";
import { prepare } from "./components/Profiles";
import Nvidia from "./pages/Nvidia";
import Network from "./pages/Network";
import SettingsPage from "./pages/SettingsPage";
import Startup from "./pages/Startup";
import RiskDialog from "./components/RiskDialog";
import WindowBar from "./components/WindowBar";
import Tweaks from "./pages/Tweaks";
import type { Part } from "./components/HardwareDetail";
import { add, sample, type Sample } from "./lib/samples";

interface Notice {
  kind: "ok" | "error" | "info";
  text: string;
}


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
  const [samples, setSamples] = useState<Sample[]>([]);
  const [part, setPart] = useState<Part | null>(null);
  const [live, setLive] = useState<LiveHardware | null>(null);
  const [hw, setHw] = useState<HardwareInfo | null>(null);
  const [activity, setActivity] = useState<Activity[]>(loadActivity);
  const [findings, setFindings] = useState<Finding[]>([]);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [palette, setPalette] = useState(false);
  const [update, setUpdate] = useState<Update | null>(null);
  const [updateOpen, setUpdateOpen] = useState(false);
  const [jump, setJump] = useState({ query: "", n: 0 });
  const [launch, setLaunch] = useState<Sequence>(null);
  const [launching, setLaunching] = useState<GameProfile | null>(null);
  const scroller = useRef<HTMLElement>(null);
  const restoreDone = useRef(false);
  const toggleConsole = useRef(() => {});
  /** Changes run one batch at a time. "Undo all" stops the batch that is running, and waits for it. */
  const [risky, setRisky] = useState<{ tweaks: TweakInfo[]; answer?: (yes: boolean) => void }>({ tweaks: [] });
  const queue = useRef<Promise<void>>(Promise.resolve());
  const cancelled = useRef(false);

  // Every page starts at the top. The old page fades out first (0.24 s).
  useEffect(() => {
    const id = window.setTimeout(() => scroller.current?.scrollTo(0, 0), 240);
    return () => window.clearTimeout(id);
  }, [page]);

  const noticeTimer = useRef<number>();

  const say = useCallback((n: Notice) => {
    setNotice(n);
    if (n.kind === "ok") core.pulse(0.8);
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
      if (e.key === "F11") {
        e.preventDefault();
        void api.toggleFullscreen();
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalette((v) => !v);
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "j") {
        e.preventDefault();
        toggleConsole.current();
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
    const onDown = (e: PointerEvent) => {
      if (!(e.target as Element).closest?.("button:not(:disabled)") || document.querySelector('[data-motion="reduced"]') || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
      const ring = document.createElement("span");
      ring.className = "ripple";
      ring.style.left = `${e.clientX}px`;
      ring.style.top = `${e.clientY}px`;
      document.body.appendChild(ring);
      // Not on "animationend": with animations off in Windows it never comes, and the rings stayed on the screen.
      window.setTimeout(() => ring.remove(), 550);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerdown", onDown);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerdown", onDown);
    };
  }, []);

  // Startup: load everything once, keep the splash for at least 1.8 seconds.
  useEffect(() => {
    let alive = true;
    const minimum = new Promise((r) => setTimeout(r, 1800));
    // After a driver crash Windows can take minutes to answer. The window opens anyway, so "Undo all changes" can be reached.
    const late = window.setTimeout(() => {
      setInfo((i) => i ?? { version: "", is_admin: true, os: "Windows", journal_path: "", other_user: null, notice: null });
      setReady(true);
      setSplashDone(true);
      say({ kind: "info", text: "Windows is slow to answer. Your tweaks show up here as soon as it has." });
    }, 20000);
    (async () => {
      try {
        setSplashMsg("Checking your system");
        const [i, t, g] = await Promise.all([api.appInfo(), api.listTweaks(), api.gameModeStatus()]);
        if (!alive) return;
        setInfo(i);
        setListing(t);
        setGame(g);
        if (i.notice) say({ kind: "info", text: i.notice });
        // Not worth holding the start back for: the Tweaks page shows it when it is there.
        api.repairScan().then((f) => alive && setFindings(f)).catch(() => {});
        setSplashMsg("Ready");
      } catch (e) {
        if (!alive) return;
        window.clearTimeout(late);
        setInfo({ version: "", is_admin: false, os: "Windows", journal_path: "", other_user: null, notice: null });
        say({ kind: "error", text: (e as Error).message });
      }
      window.clearTimeout(late);
      await minimum;
      if (!alive) return;
      setReady(true);
      setSplashDone(true);
    })();
    return () => {
      alive = false;
      window.clearTimeout(late);
    };
  }, [say]);

  // Without the list there is nothing to choose, so ask again each time the page is opened.
  useEffect(() => {
    if (!ready || page !== "tweaks" || tweaks.length) return;
    api.listTweaks().then(setListing).catch((e: Error) => say({ kind: "error", text: e.message }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ready, page]);

  // A newer Astral? Asked quietly: no internet is no reason for an error message.
  useEffect(() => {
    if (!ready || !settings.lookForUpdates) return;
    const look = () => api.updateCheck().then((u) => u && setUpdate(u)).catch(() => {});
    void look();
    const id = window.setInterval(look, 6 * 3600 * 1000);
    return () => window.clearInterval(id);
  }, [ready, settings.lookForUpdates]);

  // The first start after an update says so.
  useEffect(() => {
    if (!ready || !info) return;
    try {
      const before = localStorage.getItem("astral.version");
      localStorage.setItem("astral.version", info.version);
      if (before && before !== info.version) {
        log(`Updated to version ${info.version}`);
        say({ kind: "ok", text: `Astral is now version ${info.version}. Your settings and undo history are still here.` });
      }
    } catch {
      /* storage can be unavailable; then there is just no message */
    }
  }, [ready, info, log, say]);

  // Everything live, read together so that the graphs line up: once a second, twice with the graphs open.
  const watching = part !== null;
  useEffect(() => {
    if (!ready) return;
    let alive = true, running = false, skipped = 0;
    const tick = async () => {
      // A game in front gets fewer questions, unless the graphs are open, for example on a second screen.
      if (running || document.hidden || (!document.hasFocus() && ++skipped % (watching ? 2 : 4))) return;
      running = true;
      try {
        const [s, l] = await Promise.all([api.stats().catch(() => null), api.liveHardware().catch(() => null)]);
        if (!alive) return;
        if (s) setStats(s);
        if (l) setLive(l);
        if (s || l) setSamples((list) => add(list, sample(Date.now(), s, l)));
      } finally {
        running = false;
      }
    };
    void tick();
    const id = window.setInterval(() => void tick(), watching ? 500 : 1000);
    return () => { alive = false; window.clearInterval(id); };
  }, [ready, watching]);
  useEffect(() => {
    if (ready) api.hardwareInfo().then(setHw).catch(() => undefined);
  }, [ready]);
  useEffect(() => { if (page !== "dashboard") setPart(null); }, [page]);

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

  /** A spark flies from the switch to the logo when something is turned on, and back when it is turned off. */
  function showChange(id: string, on: boolean) {
    const el = document.querySelector(`[data-tweak="${id}"]`);
    if (!el) return;
    if (on) {
      core.spin += Math.PI;
      void spark(centerOf(el), corePoint()).then(() => core.pulse(0.5));
    } else {
      core.pulse(0.25);
      void spark(corePoint(), centerOf(el), "#b99cf8");
    }
  }

  // Long work goes on in the background, whatever page is open.
  const [job, setJob] = useState<Job | null>(null);
  const [closedJob, setClosedJob] = useState(0);
  useEffect(() => {
    let gone = false;
    const t = window.setInterval(() => void api.jobStatus().then((j) => !gone && setJob((o) => (JSON.stringify(o) === JSON.stringify(j) ? o : j))).catch(() => undefined), 700);
    return () => { gone = true; window.clearInterval(t); };
  }, []);

  // Good news goes away by itself. An error stays until it is closed.
  const finished = job && !job.running && job.done ? job.id : 0;
  useEffect(() => {
    if (!finished) return;
    const t = window.setTimeout(() => setClosedJob(finished), 12000);
    return () => window.clearTimeout(t);
  }, [finished]);

  /** Resolves to false when the user backs out of tweaks that can go wrong. Then nothing at all is changed. */
  async function applyChanges(changes: Change[]): Promise<boolean> {
    if (changes.length === 0) return true;
    const bad = tweaks.filter((t) => t.risk && changes.some((c) => c.id === t.id && ("option" in c ? c.option !== t.baseline : c.enabled)));
    if (bad.length && !(await new Promise<boolean>((answer) => setRisky({ tweaks: bad, answer })))) return false;
    const run = queue.current.then(() => applyNow(changes));
    queue.current = run.catch(() => {});
    await run;
    return true;
  }

  async function applyNow(changes: Change[]) {
    cancelled.current = false;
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
      if (cancelled.current) break;
      const t = tweaks.find((x) => x.id === c.id);
      const name = t?.title ?? c.id;
      try {
        if ("option" in c) {
          setListing(await api.setChoice(c.id, c.option));
          log(`${name}: ${t?.options.find((o) => o.id === c.option)?.label ?? c.option}`);
          showChange(c.id, c.option !== t?.baseline);
          if (c.option !== t?.baseline && t?.note) notes.add(t.note);
        } else {
          setListing(await api.setTweak(c.id, c.enabled));
          log(`${name} ${c.enabled ? "turned on" : "turned off"}`);
          showChange(c.id, c.enabled);
          if (c.enabled && t?.note) notes.add(t.note);
        }
        done++;
      } catch (e) {
        failed.push(`${name}: ${(e as Error).message}`);
      }
    }
    if (cancelled.current) return;
    if (failed.length) say({ kind: "error", text: failed.join(" ") });
    else say({ kind: "ok", text: `${done} ${done === 1 ? "change" : "changes"} applied.${notes.size ? " " + [...notes].join(" ") : ""}` });
  }

  function changeSettings(s: Settings) {
    setSettings(s);
    saveSettings(s);
  }

  toggleConsole.current = () => changeSettings({ ...settings, consoleOpen: !settings.consoleOpen });

  async function repair(ids: string[]) {
    try {
      setFindings(await api.repairFix(ids));
      setListing(await api.listTweaks());
      log("Harmful settings repaired");
      say({ kind: "ok", text: "Windows' own settings are back. Restart the PC to finish." });
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    }
  }

  /** Plays a full-screen sequence around `work`, long enough to be seen even when Windows answers at once. */
  async function withSequence(kind: NonNullable<Sequence>, work: () => Promise<void>) {
    setLaunch(kind);
    const shown = new Promise((r) => setTimeout(r, settings.reduceMotion ? 0 : kind === "start" ? 2500 : 1900));
    try {
      await work();
      await shown;
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setLaunch(null);
    }
  }

  async function checkForUpdate() {
    try {
      const u = await api.updateCheck();
      setUpdate(u);
      if (u) setUpdateOpen(true);
      else say({ kind: "ok", text: "You have the newest version of Astral." });
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    }
  }

  /** Waits for changes that are being made first. Astral closes when the installer starts, so this only comes back with an error. */
  async function installUpdate() {
    await queue.current;
    await api.updateInstall();
  }

  /** With a profile, its choices go before the ones in Settings. */
  async function setGameMode(active: boolean, profile?: GameProfile) {
    setLaunching(profile ?? null);
    await withSequence(active ? "start" : "stop", async () => {
      await queue.current;
      const open = profile ? await prepare(profile) : [];
      const now = await api.gameMode(active, profile?.power ?? settings.gamePowerPlan, profile?.services ?? settings.gamePauseServices, profile?.background ?? settings.gameBackground).finally(readAgain);
      // A profile can do nothing more than close programs. Then there is no Game Mode to stop.
      setGame(now);
      log(active ? (profile ? `Ready for ${profile.title}` : "Game Mode started") : "Game Mode stopped, settings restored");
      if (open.length) say({ kind: "info", text: `Still running: ${open.join(", ")}. Close it yourself, it may be asking you to save.` });
      else if (profile) say({ kind: "ok", text: `Everything is ready for ${profile.title}. Open the game.` });
    });
  }

  async function readAgain() {
    setGame(await api.gameModeStatus());
    setListing(await api.listTweaks());
    setFindings(await api.repairScan());
  }

  async function undoAll() {
    cancelled.current = true;
    await withSequence("undo", async () => {
      await queue.current;
      // Read again also when something could not be undone, so that the pages show how it is.
      const undone = await api.revertAll().finally(readAgain);
      log("Everything undone");
      say({ kind: "ok", text: undone.length ? `Undid ${undone.length} ${undone.length === 1 ? "change" : "changes"}. Windows is back to how it was.` : "Nothing to undo. Windows is already as Astral found it." });
    });
  }

  const launchSteps =
    launch === "undo"
      ? ["Reading what Astral saved", "Putting every setting back"]
      : launch === "stop"
        ? ["Bringing back your power plan", "Starting paused services again"]
        : ["Remembering how Windows looks now", ...(launching?.close.length ? ["Closing programs"] : []), ...(launching?.power ?? settings.gamePowerPlan ? ["Performance power plan"] : []), ...(launching?.services ?? settings.gamePauseServices ? ["Pausing background services"] : []), ...(launching?.background ?? settings.gameBackground ? ["Making room for the game"] : [])];

  const recommended = () => {
    setRecommend((n) => n + 1);
    setPage("tweaks");
  };

  const commands: Command[] = [
    { id: "game", label: game ? "Stop Game Mode" : "Start Game Mode", hint: "Action", icon: "bolt", run: () => void setGameMode(!game) },
    { id: "restore", label: "Create restore point", hint: "Action", icon: "shieldCheck", run: () => void createRestorePoint() },
    { id: "update", label: update ? `Update to version ${update.version}` : "Check for updates", hint: "Action", icon: "download", run: () => (update ? setUpdateOpen(true) : void checkForUpdate()) },
    { id: "console", label: settings.consoleOpen ? "Close the console" : "Open the console", hint: "Ctrl J", icon: "chevron", run: () => toggleConsole.current() },
    ...([["dashboard", "Home", "dashboard"], ["tweaks", "Tweaks", "sliders"], ["games", "Games", "gamepad"], ["nvidia", "NVIDIA", "monitor"], ["cleaner", "Cleaner", "sparkle"], ["benchmark", "Benchmark", "chart"], ["apps", "Apps", "grid"], ["drivers", "Drivers, BIOS and memory", "cpu"], ["startup", "Startup apps", "power"], ["windows", "Windows repair and features", "shieldCheck"], ["network", "Network", "wifi"], ["settings", "Settings", "cog"]] as const).map(
      ([id, label, icon]) => ({ id, label, icon, hint: "Page", run: () => setPage(id) }),
    ),
    ...tweaks.filter((t) => settings.showAdvanced || !t.advanced).map((t) => ({ id: `t-${t.id}`, label: t.title, hint: `Tweak in ${t.category}`, icon: "sliders" as const, run: () => { setJump((j) => ({ query: t.title, n: j.n + 1 })); setPage("tweaks"); } })),
  ];

  return (
    <div className="relative flex h-full overflow-clip bg-void" data-motion={settings.reduceMotion ? "reduced" : undefined}>
      <WindowBar />
      <RiskDialog tweaks={risky.tweaks} onAnswer={(yes) => { setRisky({ tweaks: [] }); risky.answer?.(yes); }} />
      <CommandPalette open={palette} onClose={() => setPalette(false)} commands={commands} />

      {info && (
        <div className="relative flex h-full w-full">
          <Sidebar changed={tweaks.filter((t) => t.origin === "astral").length + (game ? 1 : 0)} onSearch={() => setPalette(true)} page={page} onNavigate={setPage} onUndoAll={undoAll} version={info.version} update={update?.version ?? null} onUpdate={() => setUpdateOpen(true)} />
          <div className="relative flex min-w-0 flex-1" data-console={settings.consoleOpen ? "open" : "closed"}>
          <Space load={stats?.cpu ?? null} temp={live?.cpu_temp_c ?? live?.gpus[0]?.temp_c ?? null} game={game} still={settings.reduceMotion} sequence={launch} steps={launchSteps}>
          <main ref={scroller} className="under-bar overflow-x-hidden overflow-y-auto">
            <AnimatePresence mode="wait">
              <motion.div key={page} initial={{ opacity: 0, x: 24, filter: "blur(8px)" }} animate={{ opacity: 1, x: 0, filter: "blur(0px)", transitionEnd: { filter: "none", transform: "none" } }} exit={{ opacity: 0, x: -16, filter: "blur(6px)" }} transition={{ duration: 0.24 }} className="page min-h-full">
                {page === "dashboard" && (
                  <Dashboard info={info} tweaks={tweaks} game={game} onGame={setGameMode} stats={stats} samples={samples} part={part} onPart={setPart} live={live} hw={hw} onRestorePoint={createRestorePoint} activity={activity} onNavigate={setPage} onRecommended={recommended} onUndoGraphics={async (ids) => void (await applyChanges(ids.map((id) => ({ id, enabled: false }))))} onDone={(text) => say({ kind: "ok", text })} onToggle={async (id, enabled) => void (await applyChanges([{ id, enabled }]))} onShowTweak={(title) => { setJump((j) => ({ query: title, n: j.n + 1 })); setPage("tweaks"); }} onError={(text) => say({ kind: "error", text })} />
                )}
                {page === "tweaks" && <Tweaks hw={hw} onGames={() => setPage("games")} onPrograms={() => setPage("apps")} onDone={(text) => say({ kind: "ok", text })} onError={(text) => say({ kind: "error", text })} findings={findings} onRepair={repair} jump={jump} onJumped={() => setJump({ query: "", n: 0 })} listing={listing} recommend={recommend} showAdvanced={settings.showAdvanced} onApply={applyChanges} />}
                {page === "cleaner" && <Cleaner say={say} log={log} />}
                {page === "games" && <Games say={say} log={log} gameMode={game} onStart={(p) => setGameMode(true, p)} onStop={() => setGameMode(false)} />}
                {page === "nvidia" && <Nvidia say={say} log={log} />}
                {page === "drivers" && <Drivers say={say} log={log} />}
                {page === "apps" && <Apps say={say} log={log} job={job} />}
                {page === "windows" && <Windows say={say} job={job} />}
                {page === "startup" && <Startup say={say} log={log} />}
                {page === "network" && <Network say={say} log={log} />}
                {page === "settings" && <SettingsPage info={info} settings={settings} onChange={changeSettings} update={update} onCheck={checkForUpdate} onUpdate={() => setUpdateOpen(true)} tweaks={tweaks} onApply={applyChanges} say={say} />}
                {page === "benchmark" && <Benchmark say={say} log={log} tweaks={tweaks} onListing={setListing} />}
              </motion.div>
            </AnimatePresence>
          </main>
          </Space>
          <Console open={settings.consoleOpen} onToggle={() => toggleConsole.current()} />
          </div>
        </div>
      )}

      <AnimatePresence>
        {job && job.id !== closedJob && !notice && <JobCard key={job.id} job={job} right={`calc(${settings.consoleOpen ? "var(--console-open)" : "var(--console-closed)"} + 1.5rem)`} onStop={() => void api.jobStop()} onClose={() => setClosedJob(job.id)} />}
      </AnimatePresence>

      <UpdatePanel open={updateOpen} update={update} current={info?.version ?? ""} onInstall={installUpdate} onClose={() => setUpdateOpen(false)} />

      <AnimatePresence>
        {notice && (
          <motion.div
            key={notice.text}
            role="status"
            initial={{ opacity: 0, y: 20, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 12 }}
            className="fixed bottom-6 z-40 flex max-w-[28.75rem] items-start gap-3 rounded-2xl border bg-[rgba(14,15,22,.97)] px-[1.125rem] py-4 text-[0.8438rem] leading-relaxed shadow-2xl"
            style={{ right: `calc(${settings.consoleOpen ? "var(--console-open)" : "var(--console-closed)"} + 1.5rem)`, borderColor: notice.kind === "error" ? "rgba(255,194,122,.5)" : "rgba(185,156,248,.35)" }}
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

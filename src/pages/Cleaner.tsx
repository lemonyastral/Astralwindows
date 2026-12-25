import { AnimatePresence, motion } from "framer-motion";
import { useCallback, useEffect, useMemo, useState } from "react";
import Icon from "../components/Icon";
import Stage from "../components/Stage";
import { api } from "../lib/api";
import { core } from "../lib/core3d";
import { formatBytes } from "../lib/format";
import type { BackupInfo, CleanReport, JunkItem, RegIssue } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}

/** Never ticked from the start: deleted files are gone for good, and games stutter until the shader cache is rebuilt. */
const OPT_IN = ["recycle-bin", "shader-cache"];

type Tab = "junk" | "registry";

const CHECK_TITLE: Record<string, { title: string; sub: string }> = {
  "app-paths": { title: "Missing program shortcuts", sub: "App Paths entries whose program was deleted" },
  "shared-dlls": { title: "Missing shared files", sub: "Shared file counters for files that are gone" },
  "mui-cache": { title: "Old program names", sub: "Cached names of programs that no longer exist" },
  startup: { title: "Startup entries for missing programs", sub: "Set to start with Windows, but the program is gone" },
  uninstall: { title: "Broken uninstall entries", sub: "Entries in Apps and features whose uninstaller is gone" },
};

function Checkbox({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return <input type="checkbox" aria-label={label} className="h-[1.125rem] w-[1.125rem] shrink-0 accent-[#b99cf8]" checked={checked} onChange={(e) => onChange(e.target.checked)} />;
}

export default function Cleaner({ say, log }: Props) {
  const [tab, setTab] = useState<Tab>("junk");
  const tabs = (
    <div role="tablist" aria-label="Cleaner" className="flex w-fit rounded-xl border border-white/10 bg-panel p-1">
      {([["junk", "Junk files"], ["registry", "Registry"]] as const).map(([id, label]) => (
        <button key={id} role="tab" aria-selected={tab === id} onClick={() => setTab(id)} className="rounded-lg px-5 py-2 text-sm font-medium transition-colors" style={{ background: tab === id ? "rgba(185,156,248,.18)" : "transparent", color: tab === id ? "#efe6ff" : "var(--color-mute)" }}>
          {label}
        </button>
      ))}
    </div>
  );
  return <div className="flex min-h-full flex-col gap-5 px-8 pb-12">{tab === "junk" ? <Junk say={say} log={log} tabs={tabs} /> : <Registry say={say} log={log} tabs={tabs} />}</div>;
}

/** How long the logo swallows the junk. Deleting is often faster, and then the picture finishes first. */
const PULL = 3400;

function Junk({ say, log, tabs }: Props & { tabs: React.ReactNode }) {
  const [items, setItems] = useState<JunkItem[] | null>(null);
  const [sel, setSel] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState<"scan" | "clean" | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [report, setReport] = useState<CleanReport | null>(null);
  const [left, setLeft] = useState(1);

  async function scan() {
    setBusy("scan");
    setReport(null);
    setConfirm(false);
    try {
      const found = await api.scanJunk();
      setItems(found);
      // Everything with something in it is ticked, except the Recycle Bin: people often want those files back.
      setSel(Object.fromEntries(found.map((i) => [i.id, i.bytes > 0 && !OPT_IN.includes(i.id)])));
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }

  const chosen = useMemo(() => (items ?? []).filter((i) => sel[i.id] && i.bytes > 0), [items, sel]);
  const total = chosen.reduce((a, i) => a + i.bytes, 0);
  const groups = [...new Set((items ?? []).map((i) => i.group))];

  // While files are deleted, the logo pulls dust in from the whole window and the number runs down.
  useEffect(() => {
    if (busy !== "clean") return;
    const from = performance.now();
    let id = 0;
    const step = (now: number) => {
      const p = Math.min(1, Math.max(0, (now - from) / PULL));
      core.suck = p;
      setLeft(1 - p);
      id = requestAnimationFrame(step);
    };
    core.energy = 0.8;
    if (!core.still) id = requestAnimationFrame(step);
    return () => {
      cancelAnimationFrame(id);
      core.suck = -1;
      core.energy = core.rest;
      core.spin += Math.PI * 2;
      core.pulse(1.4);
      setLeft(1);
    };
  }, [busy]);

  async function clean() {
    setBusy("clean");
    try {
      const shown = new Promise((r) => setTimeout(r, core.still ? 0 : PULL));
      const r = await api.cleanJunk(chosen.map((i) => i.id));
      await shown;
      setReport(r);
      log(`Cleaned ${formatBytes(r.freed_bytes)} of junk files`);
      setConfirm(false);
      setItems(null);
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }

  const button = "px-7 py-3 text-[.9375rem]";
  const empty = items === null;
  return (
    <>
      <Stage
        title={busy === "clean" ? `${formatBytes(total * left)} left` : busy === "scan" ? "Looking through your PC" : report ? `${formatBytes(report.freed_bytes)} freed` : empty ? "Find what can go" : total > 0 ? `${formatBytes(total)} can go` : "Nothing to clean"}
        sub={
          busy === "clean" ? "Files in use are skipped."
          : report ? `${report.removed_files.toLocaleString("en")} files removed.${report.skipped_files > 0 ? ` ${report.skipped_files} were in use and skipped. Close your browsers and games and run it again to get those too.` : ""}`
          : empty ? "Looks through temporary files, caches and the Recycle Bin. Nothing is deleted until you press Clean."
          : `${chosen.length} ${chosen.length === 1 ? "category" : "categories"} selected. Deleted files do not go to the Recycle Bin.`
        }
      >
        {empty || busy === "scan" ? (
          <button className={`btn-primary ${button}`} disabled={busy !== null} onClick={scan}>{busy === "scan" ? "Analyzing" : report ? "Analyze again" : "Analyze"}</button>
        ) : confirm ? (
          <>
            <button className={`btn-primary ${button}`} disabled={busy !== null} onClick={clean}>{busy === "clean" ? "Cleaning" : `Yes, delete ${formatBytes(total)}`}</button>
            <button className={`btn ${button}`} disabled={busy !== null} onClick={() => setConfirm(false)}>Cancel</button>
          </>
        ) : (
          <>
            <button className={`btn-primary ${button}`} disabled={busy !== null || total === 0} onClick={() => setConfirm(true)}>Clean</button>
            <button className={`btn ${button}`} disabled={busy !== null} onClick={scan}>Analyze again</button>
          </>
        )}
      </Stage>
      {tabs}

      {items === null ? (
        <p className="max-w-2xl text-[.875rem] leading-relaxed text-mute">
          Files used in the last hour are always left alone. Browser cleaning removes only cached pages, never passwords, history or bookmarks.
        </p>
      ) : (
        <>
          {groups.map((g) => (
            <section key={g} className="flex flex-col gap-3">
              <h2 className="font-display text-[1.0625rem] font-semibold">{g}</h2>
              <div className="card divide-y divide-white/[.06] !rounded-[1.125rem] px-5">
                {items.filter((i) => i.group === g).map((i) => (
                  <label key={i.id} className="flex cursor-pointer items-center gap-4 py-3.5" style={{ opacity: i.bytes === 0 ? 0.5 : 1 }}>
                    <Checkbox checked={!!sel[i.id] && i.bytes > 0} label={i.title} onChange={(v) => setSel((s) => ({ ...s, [i.id]: v }))} />
                    <span className="min-w-0 flex-1">
                      <span className="block text-[0.9375rem] font-medium">{i.title}</span>
                      <span className="block text-[0.7812rem] text-mute">{i.sub}</span>
                    </span>
                    <span className="text-right">
                      <span className="block text-[0.875rem] font-medium">{i.bytes === 0 ? "Nothing to clean" : formatBytes(i.bytes)}</span>
                      {i.bytes > 0 && <span className="block text-[0.75rem] text-dim">{i.files.toLocaleString()} files</span>}
                    </span>
                  </label>
                ))}
              </div>
            </section>
          ))}
        </>
      )}
    </>
  );
}

function Registry({ say, log, tabs }: Props & { tabs: React.ReactNode }) {
  const [issues, setIssues] = useState<RegIssue[] | null>(null);
  const [sel, setSel] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState<"scan" | "clean" | "restore" | null>(null);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [done, setDone] = useState<string | null>(null);

  const loadBackups = useCallback(async () => {
    try {
      setBackups(await api.registryBackups());
    } catch {
      setBackups([]);
    }
  }, []);
  useEffect(() => {
    loadBackups();
  }, [loadBackups]);

  async function scan() {
    setBusy("scan");
    setDone(null);
    try {
      const found = await api.scanRegistry();
      setIssues(found);
      setSel(Object.fromEntries(found.map((i) => [i.id, true])));
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }

  const chosen = (issues ?? []).filter((i) => sel[i.id]);
  const checks = [...new Set((issues ?? []).map((i) => i.check))];

  async function clean() {
    setBusy("clean");
    try {
      const r = await api.cleanRegistry(chosen.map((i) => i.id));
      log(`Registry cleaned: ${r.removed} entries removed, backup saved`);
      setDone(`${r.removed} ${r.removed === 1 ? "entry" : "entries"} removed. A backup was saved first, so you can undo this below.`);
      setIssues(null);
      await loadBackups();
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
      await loadBackups();
    } finally {
      setBusy(null);
    }
  }

  async function restore(file: string) {
    setBusy("restore");
    try {
      const n = await api.restoreRegistry(file);
      log(`Registry backup restored (${n} entries)`);
      say({ kind: "ok", text: `Put back ${n} ${n === 1 ? "entry" : "entries"} exactly as they were.` });
      setDone(null);
      await loadBackups();
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }

  return (
    <>
      <Stage low title="Registry leftovers" sub="Finds entries that point to programs or files that are gone. This tidies up, it does not make Windows noticeably faster. A backup is saved before anything is removed." />
      {tabs}

      {done && (
        <div role="status" className="card flex items-center gap-4 !rounded-[1.125rem] px-6 py-5" style={{ borderColor: "rgba(185,156,248,.4)" }}>
          <Icon name="shieldCheck" size={26} color="var(--color-accent)" />
          <div className="text-[0.875rem]">{done}</div>
        </div>
      )}

      {issues === null ? (
        <div className="card flex flex-col items-center gap-4 !rounded-[1.125rem] px-6 py-12 text-center">
          <Icon name="sparkle" size={30} color="var(--color-accent)" />
          <div className="font-display text-lg font-semibold">{busy === "scan" ? "Checking the registry" : "Scan the registry"}</div>
          <div className="max-w-sm text-sm text-mute">Looks in five well-known places. This only reads, it does not change anything.</div>
          <button className="btn-primary px-7 py-3 text-sm" disabled={busy !== null} onClick={scan}>{busy === "scan" ? "Scanning" : "Scan"}</button>
        </div>
      ) : issues.length === 0 ? (
        <div className="card flex flex-col items-center gap-3 !rounded-[1.125rem] px-6 py-12 text-center">
          <Icon name="shieldCheck" size={30} color="var(--color-accent)" />
          <div className="font-display text-lg font-semibold">Nothing broken found</div>
          <div className="text-sm text-mute">Your registry has no leftovers in the places Astral checks.</div>
          <button className="btn mt-1 px-6 py-2.5 text-sm" disabled={busy !== null} onClick={scan}>Scan again</button>
        </div>
      ) : (
        <>
          {checks.map((c) => (
            <section key={c} className="flex flex-col gap-3">
              <div>
                <h2 className="font-display text-[1.0625rem] font-semibold">{CHECK_TITLE[c]?.title ?? c}</h2>
                <div className="text-[0.7812rem] text-dim">{CHECK_TITLE[c]?.sub}</div>
              </div>
              <div className="card divide-y divide-white/[.06] !rounded-[1.125rem] px-5">
                {issues.filter((i) => i.check === c).map((i) => (
                  <label key={i.id} className="flex cursor-pointer items-center gap-4 py-3.5">
                    <Checkbox checked={!!sel[i.id]} label={i.missing} onChange={(v) => setSel((s) => ({ ...s, [i.id]: v }))} />
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[0.875rem] font-medium" title={i.missing}>{i.missing}</span>
                      <span className="block truncate text-[0.75rem] text-dim" title={`${i.hive}\\${i.key}`}>{i.hive}\{i.key}{i.value ? ` : ${i.value}` : ""}</span>
                    </span>
                  </label>
                ))}
              </div>
            </section>
          ))}
          <div className="sticky bottom-0 z-10 flex flex-wrap items-center justify-between gap-4 rounded-[1.125rem] border border-[rgba(185,156,248,.28)] bg-[rgba(14,15,22,.96)] px-6 py-5 backdrop-blur">
            <div>
              <div className="font-display text-base font-semibold">{chosen.length} of {issues.length} selected</div>
              <div className="mt-[0.1875rem] text-[0.7812rem] text-mute">A backup is saved before anything is removed.</div>
            </div>
            <div className="flex gap-3">
              <button className="btn px-5 py-3 text-sm" disabled={busy !== null} onClick={scan}>Scan again</button>
              <button className="btn-primary px-6 py-3 text-sm" disabled={busy !== null || chosen.length === 0} onClick={clean}>{busy === "clean" ? "Cleaning" : "Fix selected"}</button>
            </div>
          </div>
        </>
      )}

      <AnimatePresence>
        {backups.length > 0 && (
          <motion.section initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} className="flex flex-col gap-3">
            <h2 className="font-display text-[1.0625rem] font-semibold">Undo</h2>
            <div className="card divide-y divide-white/[.06] !rounded-[1.125rem] px-5">
              {backups.map((b) => (
                <div key={b.file} className="flex items-center gap-4 py-3.5">
                  <Icon name="undo" size={18} color="var(--color-dim)" />
                  <div className="flex-1">
                    <div className="text-[0.875rem] font-medium">{new Date(b.created * 1000).toLocaleString()}</div>
                    <div className="text-[0.7812rem] text-mute">{b.items} {b.items === 1 ? "entry" : "entries"} removed</div>
                  </div>
                  <button className="btn px-4 py-2 text-[0.8125rem]" disabled={busy !== null} onClick={() => restore(b.file)}>{busy === "restore" ? "Restoring" : "Put back"}</button>
                </div>
              ))}
            </div>
          </motion.section>
        )}
      </AnimatePresence>
    </>
  );
}

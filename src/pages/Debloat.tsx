import { useEffect, useMemo, useRef, useState } from "react";
import Icon from "../components/Icon";
import { PageHeader } from "../components/PageHeader";
import { api } from "../lib/api";
import { formatBytes } from "../lib/format";
import type { AppItem, EdgeStatus, Leftover, Program } from "../lib/types";

interface Props {
  say: (n: { kind: "ok" | "error" | "info"; text: string }) => void;
  log: (text: string) => void;
}

type Tab = "windows" | "programs" | "edge";

const TABS: [Tab, string, string][] = [
  ["windows", "Windows apps", "A short, checked list of preinstalled apps. Undo all does not bring apps back, but you can install them again from the Store."],
  ["programs", "Programs", "Everything Windows lists as installed. Astral opens the program's own uninstaller and then looks for folders it left behind."],
  ["edge", "Microsoft Edge", "Uninstalls the browser and deletes its files. The part other programs draw their windows with stays."],
];

export default function Debloat(props: Props) {
  const [tab, setTab] = useState<Tab>("windows");
  return (
    <div className="flex min-h-full flex-col gap-5 px-8 pb-12">
      <PageHeader title="Remove apps" sub={TABS.find((t) => t[0] === tab)![2]}>
        <div role="tablist" aria-label="Remove apps" className="flex w-fit rounded-xl border border-white/10 bg-panel p-1">
          {TABS.map(([id, label]) => (
            <button key={id} role="tab" aria-selected={tab === id} onClick={() => setTab(id)} className="rounded-lg px-5 py-2 text-sm font-medium whitespace-nowrap transition-colors" style={{ background: tab === id ? "rgba(185,156,248,.18)" : "transparent", color: tab === id ? "#efe6ff" : "var(--color-mute)" }}>
              {label}
            </button>
          ))}
        </div>
      </PageHeader>
      {tab === "windows" ? <WindowsApps {...props} /> : tab === "programs" ? <Programs {...props} /> : <Edge {...props} />}
    </div>
  );
}

function WindowsApps({ say, log }: Props) {
  const [apps, setApps] = useState<AppItem[] | null>(null);
  const [sel, setSel] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState<"scan" | "remove" | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [failed, setFailed] = useState<string[]>([]);

  async function scan() {
    setBusy("scan");
    setConfirm(false);
    try {
      setApps(await api.scanApps());
      setSel({});
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }

  const picked = useMemo(() => (apps ?? []).filter((a) => sel[a.id]), [apps, sel]);
  const total = picked.reduce((n, a) => n + a.bytes, 0);
  const groups = [...new Set((apps ?? []).map((a) => a.group))];

  async function remove() {
    setBusy("remove");
    try {
      const r = await api.removeApps(picked.map((a) => a.id));
      setFailed(r.failed);
      log(`Removed ${r.removed.length} apps`);
      say({ kind: r.failed.length ? "info" : "ok", text: `${r.removed.length} apps removed${r.failed.length ? `, ${r.failed.length} failed` : ""}.` });
      setConfirm(false);
      setApps(await api.scanApps());
      setSel({});
    } catch (e) {
      say({ kind: "error", text: (e as Error).message });
    } finally {
      setBusy(null);
    }
  }

  return (
    <>
      {failed.length > 0 && (
        <div role="alert" className="card !rounded-[1.125rem] px-6 py-4 text-[0.8125rem]" style={{ borderColor: "rgba(255,194,122,.4)" }}>
          <div className="mb-1 font-medium">Windows refused some apps</div>
          {failed.map((f) => <div key={f} className="text-mute">{f}</div>)}
        </div>
      )}

      {apps === null ? (
        <div className="card flex flex-col items-center gap-4 !rounded-[1.125rem] px-6 py-12 text-center">
          <Icon name="sparkle" size={30} color="var(--color-accent)" />
          <div className="font-display text-lg font-semibold">{busy === "scan" ? "Looking at your apps" : "Find removable apps"}</div>
          <div className="max-w-sm text-sm text-mute">Shows which of the listed apps are installed on this PC. This only reads.</div>
          <button className="btn-primary px-7 py-3 text-sm" disabled={busy !== null} onClick={scan}>{busy === "scan" ? "Scanning" : "Scan apps"}</button>
        </div>
      ) : apps.length === 0 ? (
        <div className="card !rounded-[1.125rem] px-6 py-8 text-sm text-mute">None of the listed apps are installed. Nothing to remove.</div>
      ) : (
        <>
          {groups.map((g) => (
            <section key={g} className="flex flex-col gap-3">
              <h2 className="font-display text-[1.0625rem] font-semibold">{g}</h2>
              <div className="card divide-y divide-white/[.06] !rounded-[1.125rem] px-5">
                {apps.filter((a) => a.group === g).map((a) => (
                  <label key={a.id} className="flex cursor-pointer items-center gap-4 py-3.5">
                    <input type="checkbox" className="h-[1.125rem] w-[1.125rem] accent-[#b99cf8]" checked={!!sel[a.id]} onChange={(e) => setSel((s) => ({ ...s, [a.id]: e.target.checked }))} />
                    <span className="flex-1">
                      <span className="block text-[0.9375rem] font-medium">{a.title}</span>
                      <span className="block text-[0.7812rem] text-mute">{a.sub}</span>
                    </span>
                    <span className="text-[0.8125rem] text-dim">{a.bytes > 0 ? formatBytes(a.bytes) : ""}</span>
                  </label>
                ))}
              </div>
            </section>
          ))}
          <div className="flex flex-wrap items-center justify-between gap-4 rounded-[1.125rem] border border-white/10 bg-white/[.03] px-6 py-5">
            <div className="text-sm text-mute">{picked.length === 0 ? "Pick apps to remove" : `${picked.length} selected, ${formatBytes(total)}`}</div>
            {confirm ? (
              <div className="flex items-center gap-3">
                <span className="text-[0.8125rem] text-mute">Remove {picked.length} apps? Undo all will not bring them back.</span>
                <button className="btn px-5 py-3 text-sm" disabled={busy !== null} onClick={() => setConfirm(false)}>Cancel</button>
                <button className="btn-primary px-6 py-3 text-sm" disabled={busy !== null} onClick={remove}>{busy === "remove" ? "Removing" : "Yes, remove"}</button>
              </div>
            ) : (
              <button className="btn-primary px-6 py-3 text-sm" disabled={picked.length === 0 || busy !== null} onClick={() => setConfirm(true)}>Remove selected</button>
            )}
          </div>
        </>
      )}
    </>
  );
}

const message = (e: unknown) => (e as Error).message;

function Programs({ say, log }: Props) {
  const [list, setList] = useState<Program[] | null>(null);
  const [query, setQuery] = useState("");
  const [asking, setAsking] = useState<string | null>(null);
  const [open, setOpen] = useState<Program | null>(null);
  const [left, setLeft] = useState<{ name: string; items: Leftover[] } | null>(null);
  const [sel, setSel] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState(false);
  const alive = useRef(true);

  const load = () => api.listPrograms().then((p) => alive.current && setList(p)).catch((e) => { setList([]); say({ kind: "error", text: message(e) }); });
  useEffect(() => {
    alive.current = true;
    void load();
    return () => { alive.current = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // The uninstaller has its own window, so Astral looks until Windows no longer lists the program.
  useEffect(() => {
    if (!open) return;
    let stop = false;
    const timer = setInterval(async () => {
      const there = await api.programInstalled(open.id).catch(() => true);
      if (stop || there) return;
      stop = true;
      clearInterval(timer);
      const items = await api.programLeftovers().catch(() => []);
      setOpen(null);
      setSel({});
      setLeft({ name: open.name, items });
      log(`Uninstalled ${open.name}`);
      void load();
    }, 1500);
    return () => { stop = true; clearInterval(timer); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  async function uninstall(p: Program) {
    setAsking(null);
    setLeft(null);
    setBusy(true);
    try {
      await api.uninstallProgram(p.id);
      setOpen(p);
    } catch (e) {
      say({ kind: "error", text: message(e) });
    } finally {
      setBusy(false);
    }
  }

  async function clean() {
    if (!left) return;
    setBusy(true);
    try {
      const paths = left.items.filter((l) => sel[l.path]).map((l) => l.path);
      const failed = await api.deleteLeftovers(paths);
      say(failed.length ? { kind: "error", text: failed.join(" ") } : { kind: "ok", text: `${paths.length} ${paths.length === 1 ? "folder" : "folders"} moved to the recycle bin.` });
      setLeft(null);
    } catch (e) {
      say({ kind: "error", text: message(e) });
    } finally {
      setBusy(false);
    }
  }

  const q = query.trim().toLowerCase();
  const shown = (list ?? []).filter((p) => `${p.name} ${p.publisher}`.toLowerCase().includes(q));
  const chosen = left?.items.filter((l) => sel[l.path]) ?? [];

  return (
    <>
      {open && (
        <div role="status" className="card flex flex-wrap items-center justify-between gap-4 !rounded-[1.125rem] px-6 py-4 text-sm">
          <span>Finish in the window of <b className="font-semibold">{open.name}</b>. Astral continues when the program is gone.</span>
          <button className="btn px-4 py-2 text-[0.8125rem]" onClick={() => { setOpen(null); void load(); }}>Stop waiting</button>
        </div>
      )}
      {left && (
        <section aria-label="Left behind" className="card !rounded-[1.125rem] px-6 py-5">
          <h2 className="font-display text-[1.0625rem] font-semibold">{left.name} is gone</h2>
          {left.items.length === 0 ? (
            <p className="mt-1 text-sm text-mute">No folders were left behind.</p>
          ) : (
            <>
              <p className="mt-1 text-sm text-mute">It left these folders. Pick the ones to move to the recycle bin.</p>
              <div className="mt-3 divide-y divide-white/[.06]">
                {left.items.map((l) => (
                  <label key={l.path} className="flex cursor-pointer items-center gap-4 py-3">
                    <input type="checkbox" className="h-[1.125rem] w-[1.125rem] accent-[#b99cf8]" checked={!!sel[l.path]} onChange={(e) => setSel((s) => ({ ...s, [l.path]: e.target.checked }))} />
                    <span className="min-w-0 flex-1">
                      <span className="block text-[0.875rem] break-all">{l.path}</span>
                      {l.personal && <span className="block text-[0.7812rem] text-[#ffc27a]">Can hold settings or saved games</span>}
                    </span>
                    <span className="text-[0.8125rem] text-dim">{formatBytes(l.bytes)}</span>
                  </label>
                ))}
              </div>
              <div className="mt-3 flex justify-end gap-3">
                <button className="btn px-5 py-2.5 text-sm" disabled={busy} onClick={() => setLeft(null)}>Keep them</button>
                <button className="btn-primary px-5 py-2.5 text-sm" disabled={busy || chosen.length === 0} onClick={clean}>Move {chosen.length || ""} to the recycle bin</button>
              </div>
            </>
          )}
        </section>
      )}

      <div className="flex flex-wrap items-center justify-between gap-3">
        <input type="search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Find a program" aria-label="Find a program" className="w-full max-w-sm rounded-xl border border-white/10 bg-panel px-4 py-2.5 text-sm outline-none focus:border-accent/60" />
        <span className="text-[0.8125rem] text-dim">{list === null ? "Reading the list" : `${shown.length} programs`}</span>
      </div>

      {list !== null && shown.length === 0 ? (
        <div className="card !rounded-[1.125rem] px-6 py-8 text-sm text-mute">No program matches.</div>
      ) : shown.length > 0 && (
        <div className="card divide-y divide-white/[.06] !rounded-[1.125rem] px-5">
          {shown.map((p) => (
            <div key={p.id} className="flex flex-wrap items-center gap-x-4 gap-y-2 py-3">
              <span className="min-w-0 flex-1 basis-56">
                <span className="block text-[0.9375rem] font-medium break-words">{p.name}</span>
                <span className="block text-[0.7812rem] text-mute">{p.locked ?? [p.publisher, p.version].filter(Boolean).join(", ")}</span>
              </span>
              <span className="text-[0.8125rem] text-dim">{p.bytes > 0 ? formatBytes(p.bytes) : ""}</span>
              {asking === p.id ? (
                <span className="flex gap-2">
                  <button className="btn px-4 py-2 text-[0.8125rem]" onClick={() => setAsking(null)}>Cancel</button>
                  <button className="btn-primary px-4 py-2 text-[0.8125rem]" onClick={() => void uninstall(p)}>Yes, uninstall</button>
                </span>
              ) : (
                <button className="btn px-4 py-2 text-[0.8125rem] disabled:opacity-40" aria-label={`Uninstall ${p.name}`} disabled={p.locked !== null || open !== null || busy} onClick={() => setAsking(p.id)}>Uninstall</button>
              )}
            </div>
          ))}
        </div>
      )}
    </>
  );
}

function Edge({ say, log }: Props) {
  const [edge, setEdge] = useState<EdgeStatus | null>(null);
  const [data, setData] = useState(true);
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [stuck, setStuck] = useState<string[]>([]);

  const load = () => api.edgeStatus().then(setEdge).catch((e) => say({ kind: "error", text: message(e) }));
  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function run(work: () => Promise<void>) {
    setBusy(true);
    try {
      await work();
    } catch (e) {
      say({ kind: "error", text: message(e) });
    } finally {
      setBusy(false);
      setConfirm(false);
      void load();
    }
  }
  const remove = () => run(async () => {
    const failed = await api.edgeRemove(data);
    setStuck(failed);
    log("Uninstalled Microsoft Edge");
    say({ kind: failed.length ? "info" : "ok", text: failed.length ? "Edge is uninstalled. Some files are in use until the PC restarts." : "Edge is uninstalled and its files are deleted." });
  });

  if (!edge) return <div className="card !rounded-[1.125rem] px-6 py-8 text-sm text-mute">Looking for Edge</div>;
  const alone = edge.other_browsers.length === 0;
  return (
    <>
      <section className="card flex flex-col gap-5 !rounded-[1.125rem] px-6 py-6">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <h2 className="font-display text-lg font-semibold">{edge.installed ? "Edge is installed" : "Edge is not installed"}</h2>
          {edge.installed && <span className="text-[0.8125rem] text-dim">{[edge.version, formatBytes(edge.bytes)].filter(Boolean).join(", ")}</span>}
        </div>
        {edge.installed ? (
          <>
            <ul className="flex list-disc flex-col gap-1.5 pl-5 text-sm text-mute">
              <li>Deleted: the browser, its folder, shortcuts and autostart.</li>
              <li>Kept: WebView2 and its updater. Astral, Discord, Teams and others draw with it, and it needs security updates.</li>
              <li>A large Windows update can bring Edge back. Then you can remove it here again.</li>
            </ul>
            <label className="flex cursor-pointer items-start gap-3 text-sm">
              <input type="checkbox" className="mt-0.5 h-[1.125rem] w-[1.125rem] accent-[#b99cf8]" checked={data} onChange={(e) => setData(e.target.checked)} />
              <span>Delete my Edge data too<span className="block text-[0.7812rem] text-mute">Bookmarks, saved passwords and history on this PC. This cannot be undone.</span></span>
            </label>
            {alone && <div role="alert" className="rounded-xl border border-[#ffc27a]/40 px-4 py-3 text-sm text-[#ffc27a]">No other browser was found. Install one first, or links will not open.</div>}
            {confirm ? (
              <div className="flex flex-wrap items-center justify-end gap-3">
                <span className="text-[0.8125rem] text-mute">{data ? "Uninstall Edge and delete its bookmarks and passwords?" : "Uninstall Edge and keep its data?"}{alone ? " You will have no browser." : ""}</span>
                <button className="btn px-5 py-3 text-sm" disabled={busy} onClick={() => setConfirm(false)}>Cancel</button>
                <button className="btn-primary px-6 py-3 text-sm" disabled={busy} onClick={remove}>{busy ? "Uninstalling" : "Yes, uninstall"}</button>
              </div>
            ) : (
              <button className="btn-primary self-end px-6 py-3 text-sm" onClick={() => setConfirm(true)}>Uninstall Edge</button>
            )}
          </>
        ) : (
          <div className="flex flex-wrap items-center justify-between gap-4">
            <p className="max-w-lg text-sm text-mute">Get it back lets Edge be installed again and opens its page in the Microsoft Store.</p>
            <button className="btn px-5 py-3 text-sm" disabled={busy} onClick={() => run(() => api.edgeBack())}>Get Edge back</button>
          </div>
        )}
      </section>
      {stuck.length > 0 && (
        <div role="alert" className="card !rounded-[1.125rem] px-6 py-4 text-[0.8125rem] text-mute">
          <div className="mb-1 font-medium text-ink">Still in use. Restart the PC, then these can be deleted</div>
          {stuck.map((s) => <div key={s} className="break-all">{s}</div>)}
        </div>
      )}
    </>
  );
}

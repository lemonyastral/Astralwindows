# Astral Windows Tool: handover for a new conversation

Read this whole file before touching anything. It is written for the next Claude session.

## 1. The user and the rules of the collaboration

- The user speaks **Swedish**. Chat replies are in Swedish, short, no code dumps in chat. **The app UI is English** (confirmed by the user).
- The user moved to a new Claude account with Pro (2026-12-24). Earlier work was done on a free account. Old chats do not carry over, so this file is the memory. Everything in the project must still be free (no paid services).
- Goal: a Windows 11 optimization program, "Astral Windows Tool", modelled on tinyboost.app. Main target: gaming and FPS (CS2, Valorant, Fortnite, Marvel Rivals) on **25H2 and 26H2**; keep it running on builds 22000 and up. Everything can be switched off, simple for everyone but able to be advanced, **no esport page**. Dark theme, real design with animations, animated vector logo.
- **"INGA DUBLETTER FÅR FINNAS": no duplicates may ever exist.** This is the user's hardest rule. The catalogue guard (section 5) enforces it. Never bypass it, never weaken it.
- The user has **100+ tweaks of their own that have NOT been sent yet**. When they arrive, import them through the duplicate guard and report what was merged, rejected or added (section 6).
- Be honest about limits. Never claim something works on a real PC if only CI tested it.

## 2. Repo, branches, CI

- Repo: `lemonyastral/Astralwindows` (GitHub). The old URL redirects; pushes print "This repository moved", which is harmless.
- `main` is the verified, working state (all four CI jobs green at commit `3060b86`, the new design). Work on a **new branch from `main`**, push it, check CI, then fast-forward `main` (`git push origin <branch>:main`) once green.
- Push with: `git -c push.negotiate=true push -q origin <branch>`.
- Commit trailers (required on every commit):
  ```
  Co-Authored-By: Claude <model of the current session> <noreply@anthropic.com>
  Claude-Session: <the current session URL given in the system reminder>
  ```
- CI: `.github/workflows/build.yml`, four jobs:
  1. **Core tests** (ubuntu): `cargo test -p astral-core`
  2. **Windows real tests** (windows-latest): `cargo test -p astral-core --test windows_real -- --nocapture --test-threads=1`. These change the real registry, services, tasks and DNS of the runner and check undo restores everything exactly.
  3. **Windows build**: `npm ci`, `npm run build`, `npx tauri build`, uploads artifact `astral-windows-tool`.
  4. **App screenshots** (section 11).
- How to watch CI: `gh run list --branch <b> --limit 1`, `gh run view <id> --json conclusion,jobs`, `gh run view <id> --log-failed`. `gh auth status` may claim the token is invalid, but `gh api`, `gh run list` and `gh run view` work.
- **`gh run download` is blocked by the proxy.** Do not try workarounds. The user downloads the built app from the GitHub Actions page (run "Build", artifact `astral-windows-tool`).
- The Tauri crate cannot be compiled locally (no GTK on the Linux box). CI is the only compile check for `src-tauri/src/main.rs` and `core/src/real.rs`. Everything else is testable locally.

## 3. Architecture

Stack: **Tauri 2 (Rust + WebView2) + React + TypeScript + Tailwind v4 + Framer Motion**.

```
src/                         React UI
  App.tsx                    shell, polling of live hardware, notices (say/log), settings
  pages/                     Dashboard, Tweaks, Cleaner, Benchmark, Debloat, Startup, Network, SettingsPage
  components/                HardwareCards, PageHeader, Sidebar, Toggle, Icon, ...
  lib/api.ts                 every backend call + DEMO DATA for plain-browser development
  lib/types.ts               TypeScript mirrors of the Rust structs
src-tauri/
  src/main.rs                Tauri commands only (thin). Uses the engine via with_engine()
  core/                      crate astral-core: ALL logic, no UI deps, testable on Linux
    catalogue/tweaks.json    the tweak catalogue (embedded at build time)
    catalogue/apps.json      the debloat app list (embedded)
    src/types.rs             Registry and Shell traits, RawVal, Hive
    src/real.rs              Windows implementations (WinRegistry, WinShell), cfg(windows)
    src/tweaks.rs            catalogue parsing + duplicate guard
    src/engine.rs            applies/undoes tweaks, startup, DNS; journal; revert_all
    src/journal.rs           saved originals
    src/junk.rs, regclean.rs, sensors.rs, startup.rs, network.rs, debloat.rs, bench.rs
    src/testutil.rs          MemReg (fake registry), NoShell (test only)
    tests/windows_real.rs    real-Windows tests (cfg windows)
docs/ADDING_TWEAKS.md        how to write tweaks (kinds, duplicate rules, build limits)
```

Design rule: **logic goes in `astral-core` behind the `Registry`/`Shell` traits** so it can be unit-tested on Linux with fakes, then proven on real Windows in `windows_real.rs`. `main.rs` only forwards calls.

Adding a feature touches, in order: core module + unit tests, engine method if it changes state, `main.rs` command + `generate_handler!`, `types.ts`, `api.ts` (**including demo data**), the page, a `windows_real.rs` test.

## 4. The journal (undo)

`%APPDATA%\AstralWindowsTool\journal.json` stores originals **before** any change. Fields: `tweaks`, `power`, `game_mode`, `tasks`, `commands` (with `prev_state`), `dns` (adapter GUID to saved setting), `startup` (id to saved values). All new fields must be `#[serde(default)]` so old journals still load. `revert_all` must work from the journal alone. Anything that changes the system must save its original first, once, and be covered by a test that undoes it exactly.

Not journaled on purpose: registry cleaner (has its own verified JSON backups with restore), junk cleaner (deletes files, cannot be undone), debloat (app removal cannot be undone by Astral; reinstall from the Store).

## 5. Tweak catalogue and the duplicate guard

`core/catalogue/tweaks.json`. Kinds: `registry`, `choice`, `service`, `tasks`, `command`, `power`, `planned`. Optional `min_build` / `max_build` (22000=21H2, 22621=22H2, 22631=23H2, 26100=24H2, 26200=25H2, 26300=26H2). Full syntax is in `docs/ADDING_TWEAKS.md`: read it before editing the catalogue.

`Catalogue::parse` rejects the whole file (all errors returned at once, `deny_unknown_fields`) if any of these is violated:
- unique tweak `id`, and unique **normalized title** (case, spaces and punctuation ignored);
- unique **registry targets** (hive + key + value). Services are desugared to `SYSTEM\CurrentControlSet\Services\<name>\Start`, so they are covered too;
- unique **task paths** (case-insensitive);
- unique `on` command fingerprints;
- commands need `off` steps and a `state` check; allowed programs only: powercfg, bcdedit, netsh, fsutil, sc, net, wevtutil, ipconfig, dism, w32tm, lodctr. **Never cmd, powershell or reg.**

`core/catalogue/apps.json` (debloat) has its own guard in `debloat.rs`: unique id, title, package; valid group; package characters whitelisted; a **protected list** (Store, App Installer, Edge, WebView2, Security, VCLibs, UI.Xaml, runtimes, shell experiences, `Windows.*`, Photos, Calculator, Notepad, Terminal, Paint and similar) can never be listed.

Engine facts you must not break:
- Services that do not exist on this PC are skipped; unsupported tweaks return `implemented=false` plus `unsupported_reason` (build limits, missing service/task).
- Service disable runs `sc stop`; restoring to automatic runs `sc start`.
- Task states come from one batched PowerShell call, cached 10 s, invalidated after changes. Task scripts use flat `'dir|name'` strings (nested arrays collapse for one task).
- A command that is already on is a no-op and is not journaled. If the `off` steps fail and the state check is a registry value, the saved `prev_state` is written back.
- Picking the default option of a choice first must not hide the original "absent" state.

## 6. Importing the user's 100+ tweaks (do this carefully)

1. Create a branch from `main`. Read `docs/ADDING_TWEAKS.md` and the current `tweaks.json`.
2. Convert the user's list into the catalogue format. Do **not** copy blindly: for each item decide kind, category, `requires` (none/signout/restart), `advanced`, build limits.
3. Before adding, compare against existing entries **by effect, not just by name**: the same registry value, service or task under a different title is a duplicate. Merge into one tweak (a tweak may carry several ops) or reject. The guard catches exact target collisions; you must catch semantic ones (e.g. two tweaks that both disable telemetry through different keys).
4. Run `cargo test -p astral-core`. Fix every guard error; never loosen the guard to make an import pass.
5. Tweaks needing PowerShell, `reg`, or `cmd` are **not allowed as commands**. Convert them to registry/service/task ops, or tell the user it cannot be expressed safely.
6. Appx removal is **not** a tweak kind (it lives in Debloat). Items about removing apps go to `apps.json` instead, subject to the protected list.
7. Report to the user (in Swedish): how many were added, merged, rejected as duplicates (with the reason and which existing tweak), rejected as unsafe, and anything needing a decision.
8. Update the demo data in `lib/api.ts` only if the UI needs it (it already fakes 120 tweaks).
9. Push, wait for all four CI jobs, then merge to `main`.

## 7. Hard-won rules (each came from a real bug)

- **Every read-only PowerShell script must end with `; exit 0`.** Otherwise PowerShell exits 1 when the last query finds nothing and good output is discarded.
- Registry cleaner must **never report anything inside the Windows folder** (SysWOW64 redirection gave false positives) and only reports an entry when its drive is present and the file is missing. Backup JSON is written and verified before deletion.
- Junk cleaner: fixed category list only, files older than 1 hour only, reparse points never followed, locked files skipped and counted, browsers cache only (never passwords, history or bookmarks).
- Never build a command from text sent by the UI. Ids are re-resolved against a fresh scan or the catalogue; GUIDs, IPs and package names are validated by whitelist (`set_script`, `remove_script`).
- DNS: only adapters that have an IPv4 DNS client object are listed (an adapter without one cannot be changed; found by CI).
- Startup apps use `StartupApproved` (enabled `02 00 00 00`+zeros, disabled `03 00 00 00`+FILETIME; an odd first byte means disabled). HKLM items write to both HKCU and HKLM approved keys.
- Windows Server on CI does not support restore points, so that test accepts an explained error. Restore points must be tested on a real Windows 11 PC by the user.
- CI VMs have no CPU temperature sensor and no NVIDIA GPU: CPU temp `None` is normal there. GPU temp/clocks/VRAM are NVIDIA-only (nvidia-smi); other GPUs only get name and usage.
- Never edit files by rebuilding content from truncated tool output.

## 8. What exists and what is verified

| Area | State |
|---|---|
| Tweaks: registry, choice, service, tasks, command, power plan, Game Mode, restore point, revert all | Done, verified on real Windows in CI (restore point not verifiable on Server) |
| Dashboard live CPU/RAM/GPU usage, speeds, temps | Done; sensor values vary per PC |
| Junk cleaner, registry cleaner (with backups/restore) | Done, verified in CI |
| Startup apps, Network (DNS + repairs), Debloat (curated list), Benchmark (before/after) | Done, CI green; Debloat removal not exercised on CI (no such apps) |
| Settings page, reduce-motion, localStorage settings | Done |
| The user's 100+ tweaks | **Not imported yet** |
| Tweaks marked `planned`: game-priority | Placeholders (`pause-services` is now a real service tweak) (`dns-servers` removed: the Network page covers it) |
| Design artifact (claude.ai/artifact/ANZ1vnRxrwpd2sQHkzqTnb) | Out of date. Optional: refresh with screenshots of the real pages |
| README and ADDING_TWEAKS | Both current |
| Code signing | None: Windows SmartScreen will warn. Free options are limited; tell the user honestly |

## 9. Local workflow

```
cd src-tauri && cargo test -p astral-core          # fast, must stay green
npm ci && npx tsc --noEmit && npm run build        # frontend type check and build
npm run dev                                        # browser with demo data (api.ts serves fake data outside Tauri)
```
Screenshots for design checks: Playwright is preinstalled; serve with `vite preview --port 4173`.

## 10. Working agreement for every session

1. Start with one Swedish sentence saying what you are about to do. Use a task list. Keep narration minimal.
2. Branch from `main`, small commits with the trailers above.
3. Never merge to `main` before all four CI jobs are green.
4. Finish with a short Swedish summary: what changed, what is verified on real Windows, what is not, one next step.
5. If something cannot be verified in CI, say so plainly and ask the user to test it on their PC.

## 11. Seeing the app, and Game Mode

- CI job **App screenshots** (`.github/screenshots.cjs`) starts the built app on Windows Server, presses only read-only buttons and force-pushes the pictures to the `ci-screenshots` branch. Look with `git fetch --depth=1 origin ci-screenshots` and `git archive FETCH_HEAD | tar x -C <empty dir>`. `errors.txt` holds UI console errors.
- CI runs on pushes to `main`, `feat/**` and `fix/**` only.
- Game Mode switches the power plan and stops SysMain and WSearch if running (start types untouched, names journaled in `game_mode.paused_services`). Those services must not also be catalogue tweaks (there is a test).
- The user wants the 100+ tweaks handled **last**.

## 12. Design decisions from the user (2026-12-23)

- Colours from win.astralindustries.se (#08050e, #b99cf8, #d980f5, #f2c14e). Do **not** copy that site's layout or type.
- It must look like a normal program: labelled sidebar, clear lists, easy to find things, details hidden until asked for. Artistic layouts (solar system, constellation) were rejected.
- The user wants visible animations and effects when things happen. Keep them, and keep "Reduce motion" working.
- Show a mockup before any further large redesign. `feat/site-design` was rejected; do not merge it.
- The website lists features the app lacks (process control, RAM timings calculator, OSD, recording, stress test). Not decided what to do.

## 13. Current state (2026-12-25)

- Catalogue: 84 tweaks (83 usable, `game-priority` is still planned). WinUtil (MIT) and AtlasOS (GPL-3) were read for settings only; no code or text was copied, and AtlasOS must never be copied from. `network-latency` was removed (Nagle is TCP only). `memory-integrity` is advanced: FACEIT and Vanguard on demand can require it.
- The guard also refuses harmful settings (`HARMFUL_TARGETS`, `HARMFUL_ARGS`), with a reason for each. Never remove an entry to make an import pass.
- Design (branch `feat/new-design`): one WebGL canvas behind every page (`lib/core3d.ts`, three.js, own shaders). Pages only talk to the `core` object: `Stage.tsx` tells it where the logo belongs, `Space.tsx` feeds it load, temperature, Game Mode and the start/stop/undo sequence, Cleaner sets `suck`, Benchmark sets `fill`. Without WebGL the flat logo is shown.
- The scene stops drawing while Game Mode is on and another window is in front, lowers its resolution on slow graphics cards, and falls back to a still picture (retried after 15 s, then more rarely). It is also still while a benchmark measures (`core.measuring`).
- All sizes are in rem and the root size follows the window (`index.css`), so everything scales from 940x560 to 4K. Never add px sizes above 2px.
- F11 is full screen (`toggle_fullscreen`), and `tauri-plugin-window-state` remembers size, place and maximized.
- Browser preview uses the real catalogue. Its benchmark only has noise between runs, because the website media is recorded from it: never make it show a gain.
- The user skipped the in-game overlay for now. The website's source is now `site/` (see below).
- Import of the user's pack "mmm pain v3" (made by Khorvie, 2026-12-25): 6 new tweaks, 5 registry values merged into existing ones, the rest rejected as duplicates, without effect, or harmful. Only settings were read; no program, script, power plan or text from the pack may be shipped, and never its Windows activation command. Its harmful settings were added to the guard.
- The user wants a minimal and quick Windows, not only FPS. Judge new tweaks on that too. The pack, WinUtil, AtlasOS, Wintoys, tinyboost and CCleaner were read again with that in mind (17 more tweaks, mostly Appearance).
- Console (`log.rs`, `Console.tsx`, Ctrl+J, on the right side: the user asked for that): `log::scope` wraps every user action, and `LoggedRegistry`/`LoggedShell` write each change and command. Only work inside a scope is written, so live polling stays out. Also saved to `%APPDATA%\\AstralWindowsTool\\console.log`. Wrap every new command that changes something.
- `TweakInfo.origin` ("astral" or "already") and `reset` (changed back after Astral turned it on). `repair.rs` finds harmful values left by other tools; its fixes live in the journal as `repair:<id>` and can be undone.
- `ForcedRegistry`: when Windows denies an administrator a registry write, the key is opened with SeRestorePrivilege. Owner and permissions stay. Only the engine uses it, never the registry cleaner. The guard still decides what may be changed: antivirus, firewall, Secure Boot, security fixes and updates stay off limits.
- Measured FPS research (2026-12-25): well tested are Memory Integrity (small, mostly 1% lows), Windows Game Mode (1% lows with background apps), two memory sticks, and the screen's refresh rate. `FpsChecks.tsx` shows them on Home only when the PC has the problem. Not added because tests disagree or show nothing: Xbox mode (Win+F11, 0 to 14 % depending on tester), global timer resolution, Virtual Machine Platform.
- `native.rs` holds direct Windows calls: full paths to Windows' own programs (a bare name could run a fake `sc.exe` next to Astral), old code page output, elevation check, service manager start type, mouse/menu settings that take effect at once, refresh rate with a 12 second trial.
- `RegOp.part` changes one entry of a `A=1;B=0;` value. Only one Astral can run at a time. Changes run in one queue in `App.tsx`, and "Undo all" stops it first.
- Wanted from the pack but needs its own code, not a catalogue entry: power saving on the *right* network card (the pack guesses adapter 0001/0002) and NVIDIA profile settings (NVAPI). The TrkWks service was rejected: it keeps shortcuts working when files move. USB selective suspend was rejected: Microsoft advises against turning it off, and it is already off for mice and keyboards.
- Next: real FPS and 1% low measurement (PresentMon), so tweaks can be judged per game.
- UI: labelled sidebar (Home, Tweaks, Cleaner, Benchmark, Remove apps, Startup apps, Network, Settings), Ctrl+K search (`CommandPalette.tsx`), `Space.tsx` (launch sequence), Sora font. Home is `pages/Dashboard.tsx`.
- Settings has `gamePowerPlan` and `gamePauseServices` switches for Game Mode.
- Screenshots and five short videos for the website were sent to the user (`astral-media.zip`, not in the repo). They show the real UI with example hardware, sizes, ping and apps.
- **No faked performance numbers.** A request for invented FPS/latency gains was declined. Only publish numbers measured on a real PC (CapFrameX plus the app's Benchmark).

Open items:
1. Fixed: "Turn off hibernation" no longer shows under "Recommended for gaming".
2. Offered, not yet answered: fix item 1, build or remove the "Coming soon" tweaks, publish a GitHub release for direct download.
3. The user should test the app on their own Windows 11 PC.
4. The pack is imported. Next: real measurements.

### Game benchmark (branch `feat/game-benchmark`, built on `feat/import-pack`)
- `gamebench/` is its own program, `astral-city.exe` (Rust, wgpu 31, DirectX 12 first, Vulkan as spare). See `gamebench/README.md`. The first street is done: rain, neon, traffic, a shootout, an explosion, real ray tracing, a mode without it, 3 runs with average, 1% low and 0.1% low.
- 2026-12-25: the user said the people and cars looked like Roblox. They were replaced by free real models (Microsoft Rocketbox, Khronos CarConcept, Poly Haven): `gamebench/tools`, `CREDITS.md`. Never add a model without a clear free license.
- CI job "Game benchmark" draws a picture with DirectX 12 and runs a short measurement in a window, both on Windows' software renderer. Pictures and `result.json` land on branch `ci-gamebench`.
- 2026-12-26: the user wants the quality and functions of Heaven and 3DMark. Version 0.2 has a menu, five levels, five tests, points, a result page with before/after, stress test and free camera. Details in `gamebench/README.md`. Never show example numbers as real results.
- 2026-12-26 (later): the user still said "Roblox, should look like GTA 6". Version 0.3 has daylight with a photographed sky and ray traced sun, matte cloth and softer skin, real trees, furnished shops behind real glass, and real boxes in the physics test. Still open: only one car model (no other realistic free one was reachable; the user may add .glb files with a free license), standing shooters.
- Not tested on a real graphics card yet: speed, 8K materials (about 4.3 GB of graphics memory) and drivers.
- Next: the user's test on a real PC, more car models, moving fighters, better shop interiors, GPU temperature and clock, and a start button on the app's Benchmark page.

### Website, releases and updater (branch `feat/site-and-updater`, 2026-12-26)
- **Release:** raise the version in `tauri.conf.json`, `Cargo.toml` and `package.json`, write what is new in `CHANGELOG.md`, merge to `main`. `release.yml` runs every CI job and then publishes `v<version>` with `Astral-Windows-Tool-Setup.exe` (always that name) and `SHA256SUMS.txt`. A version that is already published is not published again.
- **Updater:** `core/src/update.rs`, `UpdatePanel.tsx`. Asks GitHub's API for the newest release, accepts only this repository's own URL, downloads over HTTPS, checks GitHub's SHA-256 with the file locked, starts the installer (`/P /UPDATE`) through a small `cmd` line that waits and starts Astral again. No signing key exists, so whoever can publish a release in the repository can update every user: the GitHub account needs two-factor sign-in. `.github/update-test.ps1` does a real update on Windows in CI.
- **Website:** `site/` is plain files, no build step, no CDN, no cookies. It works on any web host. Version, size, checksum, notes and the download button come from GitHub in the visitor's browser, so a release needs no change on the site. Without a release it says "coming soon". `python3 site/build.py` writes `tweaks.js` from the catalogue; CI fails when it is old or when the number of tweaks in the texts is wrong. Swedish is in the HTML and English next to it in `data-en`.
- **The film:** `site/film/` holds 241 pictures (and in `s/` a set for standing phones: the left 36 % is cut away, see `EDGE` in `app.js`), path traced with Blender Cycles from the user's own 3D models and the old page's camera path. Tools in `site/tools/film`; the models themselves are not in the repository. The graphics card is CC BY-NC 4.0 by exéla: credit it, and replace it if Astral is ever sold. The licence of the PC and CPU models is unknown. Corsair and DeepCool labels were replaced by Astral's; ROG, G.Skill, GeForce and AMD marks are still on the parts.
- **Smooth scrolling:** pictures are unpacked in Web Workers, only near the place that is shown, plus every twelfth all the time. Never draw an `<img>` on the canvas while scrolling: it is unpacked on the page's own thread and stutters.
- `dump.cjs` can list the parts in another order each time; match them by name before mixing with an older `scene.json`, and run `paint.py` again after it.
- The installer is not signed, so SmartScreen warns. The site says so.

### FPS review (2026-12-26)
- **Two-chip Ryzen X3D** (7900X3D, 7950X3D, 9900X3D, 9950X3D, HX3D): Ultimate or High performance can stop AMD's core parking and put games on the wrong chip. Game Mode leaves the plan alone on these, the tweak is not suggested, and Home warns when it is on. The user may still choose it.
- New checks on Home: memory below the speed in its part number (G.Skill, Corsair, Kingston, Crucial), and Resizable BAR on GeForce RTX 30 and newer through `nvidia-smi`. AMD and Intel cards are not checked. Preview: `?checks`.
- Memory Integrity: Windows Update turns it on by itself since October 2026, but leaves an explicit `Enabled=0` alone, which is what the tweak writes.
- Checked and still not added: global timer resolution, network registry values, telemetry as an FPS gain. No independent tests show a gain.

### Sources compared by machine (2026-12-26)
Every registry value in ReviOS (CC BY-SA 4.0, read only, never copy from), AtlasOS, WinUtil and the user's pack was compared with the catalogue. Wintoys, CCleaner and PowerToys have no readable list, so their features were read about.
- Added: `ai-service` (WSAIFabricSvc, Copilot+ PCs only), `layout-shortcuts`, `dynamic-lighting`, and 15 apps in `apps.json`.
- Left out on purpose: anything on updates, SmartScreen, Defender, firewall rules or BitLocker; the pack's GPU class values (made up or for one card); forced closing of hung programs (loses work); compatibility engine off; `Debugger=taskkill` on Windows files; crash dumps off; OOBE and branding values (only for a new installation).
- Reserved storage (DISM, about 7 GB) and the indexer's `RespectPowerModes` were considered. The first needs its own state check and room for updates, the second is no longer in Windows' Settings and Game Mode already pauses indexing.
- PowerToys has tools (windows, keys, colours), no speed settings.

### NVIDIA profiles, power plans, uninstaller and Edge (2026-12-26)
- **Power plan** (`ultimate-power-plan`) is a choice: own, Ultimate, Khorvie. `core/catalogue/power_plans.json` holds Khorvie's values, written in by us with credit. The old rule "no power plan from the pack" still means: never ship his files.
- **NVIDIA** (`nvidia.rs`, `Nvidia.tsx`): driver profiles through `nvapi64.dll`. The CS2 values are FPSHEAVEN's public ones (TinyBoost uses the same). One text setting that names the graphics card is left out. Old values are kept in `nvidia.json` next to the journal, and "Undo all" puts them back. Never tested on a real NVIDIA card: CI has none.
- **Programs** (`programs.rs`): the page only sends an id, the command is read again from the registry. Programs from HKCU start without administrator rights, because any program can write there. Leftover folders are never ticked beforehand and go to the recycle bin.
- **Edge** (`edge.rs`): Edge's own installer, then its folder, data (optional), shortcuts and autostart. WebView2, EdgeCore and EdgeUpdate must stay. CI removes Edge for real with `ASTRAL_REMOVE_EDGE=1`. No undo, but "Get Edge back".
- Page headers grow with their content since 2026-12-26. A fixed height put tabs under the list in small windows.

### Survey of GitHub's Windows tools (2026-12-26)
Read: WinUtil, Win11Debloat, Atlas, ReviOS, Winhance, optimizerDuck, RemoveWindowsAI, Sophia, SophiApp, privacy.sexy, Win-Debloat-Tools, RyTuneX, GTweak, optimizer, WinTune, Winslop, FlyOOBE, ET-Optimizer, Batlez, ZeroHook, Verified-Tweaks. Only for ideas: most are GPL, AGPL or PolyForm.
- Missing in Astral, by use: install and update programs (winget), repair Windows (SFC, DISM, Windows Update reset), save and load your own choices, remove OneDrive, Windows features on/off, an FPS meter (only ZeroHook uses PresentMon), a list of overlays that hook into games.
- Small settings missing: details on the blue screen, verbose status at startup, Num Lock at startup, seconds in the clock, long paths, Remote Assistance off, no shake to minimise, UTC hardware clock for dual boot.
- Left out on purpose: Defender, SmartScreen, UAC, stopping security updates, System Restore off, TPM bypass.
- Verified-Tweaks measured many "FPS tweaks": most gave no clear difference, NVIDIA profiles included (no run against driver defaults), and NetworkThrottlingIndex off was worse.

### Everything is called Astral, and points 1 to 8 (2026-12-26, evening)
- The user's rule: no other maker's name in the program or on the website. The plan is "Astral Power Plan" and the NVIDIA profile "Astral.nip". Where the values come from is only written in this file (above). The eight profiles for other games use five common settings (full clock speed, one pre-rendered frame, shader cache, texture filtering for performance) and leave G-SYNC alone. Launchers are not in `CAN_WAIT`, since a program started by one with low priority inherits it. `aka` in `power_plans.json` still recognises the plan when it was imported under its old name.
- `job.rs`: one long job at a time, with progress in `JobCard` on every page. Used by `winget.rs`, `restore.rs` (DISM, SFC, Windows Update), `features.rs`, `onedrive.rs`.
- `fps.rs`: counts Present events through ETW (DXGI and Direct3D 9). Never open or read a game's process: anti-cheat. Vulkan and OpenGL games may not show.
- `overlays.rs`: known programs by process name, and Vulkan layers from the registry.
- `src/lib/choices.ts`: the file with choices. Only turns things on, never off.
- 17 more tweaks for games and speed (103 in all). The placeholder `game-priority` is gone: `let_background_wait` in `system.rs` lowers background programs in Game Mode instead, because touching the game can upset anti-cheat. The list `CAN_WAIT` must never hold voice chat, recording, drivers or games.
- `docs/TWEAK_REVIEW.md`: what each tweak really does, and which duplicates were removed. Update it with the catalogue.
- The clips and pictures on the website still show the old menu.

### Games page (2026-12-27)
- The user's point: CS2 and most esports games are limited by the processor and memory. Put that first in new work.
- `games.rs`: lowers settings in the games' own files. Only keys that are already there, and undo leaves what the player changed later. CS2 names were checked against real files on the web, Unreal names against Epic's documents. Dynamic shadows in CS2 stay, they show enemies. Valorant (`RiotUserSettings.ini`, only keys that are there) can be overwritten by the settings Riot keeps for the account, and Multithreaded Rendering must be turned on in the game. Fortnite: `PreferredFeatureLevel=es31` is its Performance mode. Never tested with a real game installed.
- `system.rs`: `busy_programs`, `close_program` (asks like the X does, never forces).
- `give_way` also asks Windows for efficiency mode and low memory priority. A real test measures the gain on CI.

### Tweaks measured in CS2 (2026-12-27)
- `cores.rs` and `watch_cores`: CPU Sets for `cs2.exe` only (`cs2-cores`), because only that game was measured. Other games (`game-cores`) are never opened: the affinity is set on the launchers in `LAUNCHERS` and Windows hands it down to what they start. Source: bitsum.com/guides/gaming, which also says that it does not recommend it for Valorant. The launcher keeps it until it is restarted or the tweak is turned off while Astral is open. The tweak writes its choice to HKCU\Software\Astral Windows Tool, so undo and saved choices work, and the app acts on it while open. Asks only for PROCESS_SET_LIMITED_INFORMATION. Never open a game with kernel anti-cheat without a source that says it is allowed. CI tests it on an ordinary program, not on CS2.
- Sources and numbers are in `docs/TWEAK_REVIEW.md`. CS2 low settings follow the same test (MSAA, shadows, particles and textures cost most, Trilinear is bad, HDR stays).
- Home tells owners of a Ryzen 5000 or newer when Windows misses KB5041587.
- Added 2026-12-27 for processor, memory and graphics card: `xbox-mode` (GamingHomeApp, elevenforum.com; AncientGameplays saw gains on NVIDIA, Linus Tech Tips none), `x3d-games` (AMD's own per-program list under `amd3dvcache\Preferences\App`, 1 = cache, from VCacheTrayLite), `amd-shader-cache` (`UMD\ShaderCache` 31 00 to 32 00, overclock.net), `steam-graphics`, `browser-memory` (documented by Microsoft and Google), and the NVIDIA profile `all-astral` (shader cache without limit in the driver's Base Profile). None is tested on the real hardware.
- Looked at and left out the same day: `DisableDynamicPstate` with three other NVIDIA values (Valorant fell from 211 to 197 FPS, Verified-Tweaks), Control Flow Guard off (Windows security, and Valorant needs it), memory compression off (no measured gain, can hurt with 16 GB or less), 30 undocumented Radeon power values (no numbers), kernel queue values (12 of 14 names are not known settings), ULPS (only matters with two Radeon cards).
- Registry sweep 2026-12-27: every value in the 32 reference tools was compared with the catalogue. Added `game-graphics-card`, `game-bar-helper`, `page-combining`, `explorer-preload` and `device-links`. Left out: the MMCSS "Games" values (Microsoft writes that GPU Priority and SFIO Priority are not used, and the rest only counts for programs that sign up), the native NVMe driver (blocked by Microsoft in March 2026, trouble with BitLocker and backup), GlobalTimerResolutionRequests (games ask for a fine timer themselves), NoLazyMode, AlwaysOn and ThreadDpcEnable (no clear difference in Verified-Tweaks), Fast Startup (goes with `hibernation`), SearchOrderConfig (same job as `driver-updates`), UAC, SmartScreen, Defender and the driver blocklist (security).
- 2026-12-27, afternoon: the user wanted `mmcss-games` and `native-nvme` anyway, with honest notes. `native-nvme` uses the two overrides that testers needed (156965516 is left out, it makes DISM report damage) plus Safe Boot entries, and is refused with BitLocker or VeraCrypt. Microsoft blocks it on many builds. A newer way, `EnableNVMeInterface` under the controller's `Device Parameters\StorPort`, is read by 24H2 and 25H2 but was only tried by one person (revoconner.com), so it is not used.
- New source: github.com/nohuto/win-config (what Windows really reads, from the binaries) and nohuto/regkit (clean registry copies for each version and lists of values read at boot). Check new registry values there first. From it: `timer-requests`, `power-logging`, `disk-logging`, `boot-logging`, `program-checks`, `app-archiving`, `nvidia-telemetry`. `browser-ai-model` is documented by Google and Microsoft. Nothing in Windows was found that uses the MMCSS task "Games".
- 2026-12-27, evening: the user wants FPS a player can notice. `gain` in the catalogue holds what tests found and puts the tweak under "Most FPS" on the Tweaks page. Only write numbers from a real test there. `UNREAL_MOST` in `games.rs` is the stronger choice (render scale 70%, no FPS limit). PUBG has its own `ScreenScale`, so `sg.ResolutionQuality` is left alone there. Sources: hone.gg (Marvel Rivals, before the November client), pcoptimizedsettings.com (PUBG, 4K on an RTX 4080 Super), XDA and Tom's Hardware (Memory Integrity). Numbers from missoutpc.com were not used: they sell the service and change many things at once.
- 2026-12-27, later: the user wants programs and registry tweaks for processor, memory and graphics card in Astral, not a list in chat. "Most FPS" now shows every tweak with `helps`, by part of the PC. `gpu_power.rs` raises the NVIDIA power limit to the highest one the driver reports (`nvidia-smi -pl`), keeps what each card had in `gpu-power` next to the journal, and `keep_power()` sets it again at start because the driver forgets it at a restart. Tested with a fake driver only, never on a real card. "Free memory" trims the `CAN_WAIT` programs and empties the standby list; Game Mode only trims, and only when less than a quarter of the memory is left. There is no measured FPS gain for either, so neither claims one. The "Tune for FPS" programs are third-party, and CI checks that every winget id exists. AMD Ryzen Master was left out: no winget package was found.
- 2026-12-27, later: the user wants registry tweaks for the games, not game settings. `game-priority` writes `PerfOptions` under Image File Execution Options. The guard now lets only `CpuPriorityClass` and `IoPriority` through there. Star Citizen's developer describes the same value for Easy Anti-Cheat, and Bitsum recommends registry priority for Valorant. Windows Game Mode writes normal priority over it. Left out: `UseLargePages` (players saw 0 to a few percent, nothing found on anti-cheat, needs the right to lock memory), Segment Heap for games (no FPS change according to win-config).
- 2026-12-27, evening: 0.2.0 is public and `main` equals it. The user asked for the grey Windows title bar to go. `decorations: false` plus `WindowBar.tsx` (drag region, three buttons) and `--bar` in `index.css`; everything at the window's top edge must leave that height free. `screenshots.cjs` tests the buttons on the real window and photographs the desktop. The hover menu for snap layouts on the maximize button is lost with it; Win+Z still works.
- 2026-12-27, night: with 0.2.0 on the user's PC, Marvel Rivals flickered at start and the graphics driver crashed until a restart. Cause not proven (his log has not been seen), but `multiplane-overlay` set `GraphicsDrivers\DisableOverlays`, which is known to do exactly this (winutil issue 4896). Removed, now refused by the guard, found by Repair, and `take_back()` restores it at start on PCs that got it from Astral. `crashes.rs` reads driver crashes from the System log for the card on Home. **Before adding a graphics value, search for crash reports about it, not only for whether Windows reads it.** The CI has no graphics card, so nothing about full screen or a real driver is tested there.
- 2026-12-28: bug hunt on the user's request. `revert_all_told` and the parts in `main.rs` go on when one thing fails. All undo files go through `kept.rs` (flushed to disk, with a spare). `WinShell::run` has time limits, because `nvidia-smi` never answers after a driver crash; use `run_within` for anything a page waits for. `with_engine` uses `block_in_place`. Background programs that gave way are kept in `waiting.json`. Astral rests when it is not in front. The CI job "Every tweak at once" turns on all tweaks in the real app and checks that "Undo all" gives back exactly what was there. The CI has no graphics card, so scripts there must set `reduceMotion`, or drawing takes the whole processor.
- 2026-12-28: 0.2.1 is public. The website in `site/` has new pictures and clips of 0.2.1, made with `site/tools/record.cjs` (steps the clock, so it works without a graphics card). win.astralindustries.se is on a host Claude cannot reach: the user uploads the zip himself, so ask before saying the site is live.
- 2026-12-28, evening: the user asked if everything in his pack was in Astral, and then wanted all of it "with warnings about what can happen". 45 tweaks named `exp-...` in the category Experimental hold the rest of the pack's values, with our own texts. Left out, and told to the user: the BIOS tool, `x2apicpolicy` (Windows may not start, and then nothing can be undone), automatic updates fully off (`NoAutoUpdate`; `exp-updates-ask` uses AUOptions 2 instead) and BITS, turning off thermal throttling on Radeon, `ForceVoltage`, a made-up card id, one screen's own value, blocking addresses in the hosts file and firewall, and other people's programs. `repair_scan` does not complain about values the user chose here. CI has no graphics card, so the driver values are never tried on a real one.
- 2026-12-29: `[restart]` in a commit message runs "Restart with everything on" (about 25 minutes): Windows 11 Enterprise evaluation in QEMU on a Linux runner (dockur/windows), installed with our real installer. It turns every tweak on, restarts, undoes, restarts in the middle of Game Mode, turns the experimental ones on, starts in Safe Mode, undoes there and compares each time. Pictures go to the branch `ci-restart`. Run it before every release and whenever a tweak that needs a restart is added. It found that Windows writes over `num-lock` at sign-out unless the key itself is on. Still untested anywhere: a real graphics card, real games, laptops.
- 2026-12-29: `regfiler/` is the owner's own way in: each `.reg` file there becomes one Experimental tweak. `core/build.rs` puts the files in the app, `core/src/regfiles.rs` turns them into catalogue entries (id `reg-<file name>`), then the normal rules apply. `PROTECTED` there is stricter than `HARMFUL_TARGETS`: no services, no `Control\Class`, no protection, no deletions. "Your files in regfiler" in Core tests prints the result in Swedish in the run's summary (`cargo run -p astral-core --example regfiler`). The website counts only `tweaks.json`; when a file has proved itself, move it there with a proper text and delete the file. He may commit to `regfiler/` straight on `main`: a wrong file only stops the next release.
- 2026-12-29: the owner wants the program inside the website. `python3 site/tools/pack.py /tmp/Astral-website.zip` makes the zip with the newest released installer in it. He hosts it himself (Apache on Windows, looks like XAMPP) on win.astralindustries.se. That is this site, not astralindustries.se, which is another one and never ours to touch.
- 2026-12-29: hardware readings. `core/src/live.rs` asks Windows (D3DKMT perf data, PDH counters with English names) for every graphics card and the processor's real speed; `nvidia-smi` comes first for NVIDIA and Windows fills the gaps (`merge_gpus`). Processor temperature, memory temperature and real timings need a kernel driver. We ship none: PawnIO (used by LibreHardwareMonitor and FanControl) is blocked by FACEIT, WinRing0 by Defender. Instead `read_shared` reads HWiNFO's and Afterburner's shared memory. The HWiNFO layout is from memory of its public header and has only been tested with made-up data, never with a real HWiNFO. Do not work around HWiNFO's 12 hour limit.
- 2026-12-31: the user wants temperatures on every PC without another program, updated like Afterburner. This replaces "we ship no driver" from 2026-12-29: FACEIT accepts the latest PawnIO since its new signature (2.1.0 and later; their help page says to update). `core/src/chip.rs` reads through it with signed modules in `core/pawnio/` (LGPL, unmodified; the driver only runs signed ones). The driver itself is installed by winget, only when the user presses "Turn on" on Home. Only reads: Intel MSR 0x1B1/0x1A2, Ryzen SMN 0x59800, DDR5 hub register 0x31, DDR4 JC42 register 5, Ryzen timings SMN 0x50204/8. It takes the mutexes all monitoring programs share. `chip::rest` lets go of the driver before it is installed or removed. NVIDIA goes through `nvml.rs`, not nvidia-smi. HWiNFO/Afterburner are still read silently when something is missing. Never tested on real hardware: temperatures and timings; CI only proves that the driver installs and takes the modules. Intel timings would need the IntelMCHBAR module. Vanguard and other anti-cheat with PawnIO: not known.
- `programs.json` has `find`: the name Windows lists, `*` for anything. A new program needs one, a test says so.
- 2026-12-31, evening: read SynergyOS, SynToolkit (GPL) and AtlasOS (GPL) for the user, only for which settings exist; no code or text was copied. 23 tweaks added. Left out and told to him: everything that turns off Defender, UAC, SmartScreen, the firewall, updates or processor fixes; Synergy's USB interrupt tweak (needs the inpoutx64 driver), its DLL for Steam and `PP_ThermalAutoThrottlingEnable`; more Radeon clock gating values (his driver has crashed before); turning off devices such as HPET; Store app updates; other people's power plans. Ideas for later: A/B test of one tweak in "Benchmark, In games" (their ab-bench measures A, B, B, A), and warnings on Home for missing drivers, a full disk and a wrong clock.
- `settings_changed` now gets key and value name. It matters for `Control Panel\Keyboard`, which three tweaks share.
- The restart test sometimes said that `advertising-id` was not as before. Windows turns it off by itself minutes after the first sign-in; Astral had never touched it (it was not in the test's own list of what it turned on). The test now saves the state right before it turns everything on.
- 2026-12-31, second round: the owner wanted tweaks that make Windows lighter even when they are not sold as FPS tweaks. AtlasOS, SynergyOS, SynToolkit, WinUtil, Wintoys (closed source, changelog only) and his pack were compared again with `/tmp`-scripts that list values, services and tasks not in the catalogue. 28 added: services (`health-service`, `program-check-services`, `app-service-manual`, `exp-…`), scheduled tasks, autologgers, Fast Startup, Explorer drawing, Brave, Firefox and Office. The pack has nothing left except what was refused before. Left out again: automatic maintenance off (stops TRIM and virus scans), Store updates off, `TabletInputService` (typing breaks), `BDESVC` (BitLocker), `CldFlt`, `NetBT`, `SharedAccess` (WSL), `CryptSvc`, `StorSvc`, `DiagTrack` as a new tweak (already in `telemetry`), UCPD, IPv6, UTC clock. Nothing may ever be removed from Astral without the owner asking. The virtual PC froze when `sc stop Ndu` ran: a driver (`Type` 1, 2 or 8) is now never stopped or started live (`is_driver` in `engine.rs`). Tasks that Windows keeps for itself are skipped and logged instead of failing the whole tweak.
- The installer's look is in `src-tauri/installer/`: `astral.nsh` (pages), `webview2.nsh`, `art.py` (pictures) and `installer.nsi` (Tauri's template with our pages, from tauri-cli 2.13.1). Compare it when the CLI is updated. CI clicks through it in `.github/installer-pictures.ps1`.
- 2027-01-01: 0.2.4 is public. The update button is tested from 0.2.0, 0.2.2 and 0.2.3.
- 2027-01-01: Apps has 135 programs (`programs.json`), checked against winget-pkgs and installed for real in CI (`[apps]` in the commit message, or `[apps:Id,Id]`). `place` = folder winget insists on, `window` = its installer must show its window. A program that refuses administrators (Spotify) is installed through a scheduled task as the person. Not in winget: NVIDIA App, AMD's driver, Armoury Crate, Samsung Magician, Medal. WhatsApp is only in the Store. TreeSize Free hangs when installed silently, so it was left out.
- 2027-01-01: temperatures. `gpu_heat.rs` asks NvAPI (GeForce), ADL (Radeon) and IGCL (Arc) for hot spot and video memory; RTX 50 goes through PawnIO's Nvidia.bin. `chip.rs` reads every Intel core, every Ryzen chip and AMD before Ryzen. The owner's own PC (i7-14700K, RTX 4080 SUPER) showed 64 °C package next to Afterburner's CPU1 57 °C, and 51 next to 52 °C on the card. Cores and hot spot are not yet seen on a real PC.
- 2027-01-02: **0.3.0 is public** (the owner said "Kör"). A commit message with `[restart3]` at the head of `main` makes the release wait for the three virtual PCs, which takes over an hour.
- 2027-01-02: WindowsHero (MIT, PowerShell) was read for functions and settings, never for code or text. From it: `servers.rs`, `bios.rs`, `hogs.rs`, `gpu_clock.rs` (NVML clock offsets in `nvml.rs`), grades in `LagTest.tsx`, 22 tweaks, and `{pci-graphics}`/`{pci-network}` in keys (`DEVICES` in `tweaks.rs`). What was left out and why is in `TWEAK_REVIEW.md`. Clocks are written down before they are set, are only a trial until the user presses Keep, and are never set again after a driver crash or a hard stop (Kernel-Power 41). The clocks and the BIOS guide have never run on a real gaming PC.
- Windows' scheduler does not run in Safe Mode, so tasks cannot be undone there (`NO_TASKS_IN_SAFE_MODE`). Windows can also say yes to turning a task off and leave it on (`SavedTask.stayed_on`).
- The virtual PCs in the restart test sometimes freeze by themselves: on 2027-01-02 one never finished installing Windows and one froze at a restart before any tweak was on. Look at which step it was before blaming a tweak.
- `[restart3]` in a commit message runs the restart test on three virtual PCs. Each tweak is named before it is turned on.
- 2027-01-01, night: 0.3.0. The owner chose 1, 2, 4, 5 and 6 of seven ideas, and wanted a search for drivers on the makers' sites. He did NOT choose Game Mode that starts by itself, or an error report.
  - `stutter.rs` compares the seconds with slow frames to the calm ones (`watch_pc` in `system.rs` reads the PC once a second). A cause needs a clear difference, and heat only counts when the clock fell too. `TweakTest.tsx` runs off, on, on, off and does not save its runs in the history.
  - `latency.rs` listens to Windows' interrupt events in a system logger session of its own, not "NT Kernel Logger", so other tools are not disturbed. Driver addresses need SeDebugPrivilege since 24H2.
  - `lag.rs` fills the line from Cloudflare, then Hetzner and OVH if it says no. It stops at 700 MB for each way, but always takes at least 15 pings.
  - `drivers.rs` reads NVIDIA's lookup service, AMD's and Intel's pages, MSI's and ASUS' JSON and Gigabyte's and ASRock's pages. A page that changes gives "See the maker's page", never a wrong version. `[makers]` in a commit message asks the real pages and prints the answers. `may_open` is the only way an address is opened: a maker not in `HOSTS` is refused. Links open through the desktop, so the browser does not run as administrator.
  - Realtek writes 1125.21.903.2024 in Windows and 11.21.0903.2024 on pages. `compare` knows that, and says nothing when the numbers are counted in different ways.
  - `core/examples/draw.rs` is a "game" for CI: it draws and stands still every third second. `screenshots.cjs` measures it through the whole app.
  - Not seen on a real PC: a real game's stutter, and real driver delays.
  - Bug hunt the same night: `common_parts_are_found` asks for 25 GeForce, 16 Radeon and 30 motherboards on the real pages ([makers]). `rubbish_never_stops_it` feeds the page readers with rubbish, because a panic closes the app. Gigabyte's Z790 UD AX is the only board without a list there; its button opens the maker's search.

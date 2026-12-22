# Astral Windows Tool

A Windows 11 optimizer built with Tauri 2 (Rust) and React. Every change it makes can be undone.

## How it stays safe

- Before a tweak is applied, Astral writes the original value to a journal in `%APPDATA%\AstralWindowsTool\journal.json`.
- "Undo all changes" puts every journaled value back exactly as it was.
- A Windows restore point is requested before the first change of a session.
- Tweaks that are not built yet are shown as "Coming soon" and cannot be switched on.

## What works today

| Area | Status |
| --- | --- |
| Tweaks, Game Mode, restore point, undo everything | Working |
| Dashboard with live CPU, memory and GPU readings | Working (sensors vary per PC) |
| Junk cleaner and registry cleaner (with backups) | Working |
| Startup apps, network (DNS and repairs), debloat, benchmark, settings | Working |
| Some tweaks | Marked "Coming soon" |

Tested in GitHub Actions on Windows Server, not on every Windows 11 PC. Restore points and app removal are not verified there.

## Build

The app only runs on Windows. The Windows build happens in GitHub Actions: open the **Actions** tab, pick the latest run, and download the `astral-windows-tool` artifact. It holds the `.exe` and an installer.

Locally on Windows (Node 22 and Rust required):

```
npm install
npm run tauri dev      # run with live reload
npm run tauri build    # produce the exe and installer
```

The interface also runs in a normal browser with demo data: `npm run dev`.

Core logic tests run on any system: `cd src-tauri && cargo test -p astral-core`.

## Known limits

- The app asks for administrator rights because it writes to `HKLM` and creates restore points.
- Per-user tweaks (mouse, advertising ID, Game Bar) apply to the account that runs Astral. If you elevate with a different admin account than the one you play on, those settings land on the admin account.
- Windows allows one restore point per 24 hours by default. Astral says so when it is skipped.

## Layout

- `src/` React interface (pages, components, splash)
- `src-tauri/core/` tweak engine, journal and tests, no UI code
- `src-tauri/src/main.rs` Tauri commands
- `assets/logo/` logo files (PNG, SVG, animated SVG)

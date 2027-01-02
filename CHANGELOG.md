# Changelog

The text under each version is shown on GitHub, on the website and in Astral's "New update" window.

## 0.3.0

- **Why did it stutter?** Measure a game under Benchmark, In games. Astral now shows every hitch and what was different in those moments: another program, full video memory, full memory, heat, the processor, the graphics card, or something that happens on a timer. When nothing stands out, it says so.
- **Test a tweak.** Four runs in your own game with the tweak off, on, on and off. Astral tells whether the difference is bigger than the one between two equal runs, and puts the tweak back if you stop.
- **Drivers**, a new page. It looks on the makers' own pages for newer drivers: NVIDIA, AMD and Intel for graphics, AMD and Intel for the chipset, and ASUS, MSI, Gigabyte and ASRock for sound, network and Bluetooth. Astral installs nothing by itself. You get the file or the page from the maker.
- **Delay test**, on the same page. Times every driver in Windows and shows which one makes games stutter or the sound crackle. Nothing is installed for it.
- **Lag when the line is full**, under Network. Shows how much your ping grows while somebody downloads or uploads, and whether it is the Wi-Fi or the line.
- **A profile for each game**, under Games. Choose what Game Mode does for each one, and which programs it closes first.
- **Ping to game servers**, under Network. Valve's own Counter-Strike servers, and eighteen cities where many games have theirs. Shows which region to pick.
- **BIOS and memory**, next to Drivers. Reads your motherboard, processor and memory, and tells what is right, what is worth changing and where it usually is in your BIOS. It also tells if a 13th or 14th generation Intel processor lacks Intel's fix. A button restarts the PC straight into the BIOS.
- **Higher clock speed**, under NVIDIA. Try a little more in small steps, keep it only when it has been stable, and Astral takes it away by itself after a crash. The voltage is never touched.
- **Programs that can make games stutter**, under Benchmark, In games. Finds lights, sensor programs, recorders and heavy antivirus on your PC, says what they do, and can close them.
- The lag test gives grades from A+ to F, and tells if the line is good enough for shooters, voice chat and streaming while somebody downloads.
- 22 new tweaks, 246 in all. Less AI in Windows and Edge, fewer jobs in the background, and a PC that the network cannot wake. Fourteen of them are in Experimental with a warning, such as interrupt priority, message interrupts and packet offloads on the network card.
- Apps can remove eight more preinstalled apps, and the shader cleaner finds the folders that newer drivers use.
- Astral Power Plan also keeps the SSD awake.
- **Fixed:** in Safe Mode, "Undo all changes" now says that scheduled jobs have to wait for a normal start. A job that Windows has removed by itself no longer stops the undo.

## 0.2.6

- Home shows both the processor's package temperature and its hottest core. Click Processor to see every core. A Ryzen shows each chip with cores, because it does not tell single cores.
- The graphics card's hot spot and video memory temperature are shown next to the normal one: GeForce (RTX 50 too, with the sensor driver on) and Radeon. Arc shows its video memory.
- Two cards of the same kind no longer mix up their readings, and "Some sensors from MSI Afterburner" is only shown when something really comes from there.
- Apps has 135 programs instead of 43: Opera GX and five more browsers, Battle.net, VALORANT, Roblox, Minecraft, Spotify, G HUB, Razer Synapse, iCUE, CapCut, WinRAR, ChatGPT and many others.
- Search in the list, and update the programs you already have on the same page.
- Spotify, which refuses to be installed by an administrator, now installs as you.

## 0.2.5

- The installer and the uninstaller have Astral's own look, in one dark window. They tell you in plain words what they are doing.
- Fewer steps: choose the folder and the shortcut on the first page, and press Install.

## 0.2.4

- Astral reads the processor's and memory's temperatures itself, without HWiNFO. Press "Turn on" on Home once. It installs PawnIO, a small signed driver, because Windows lets only drivers read them.
- Processor power, and on Ryzen the memory's real timings, are read the same way. Not every DDR4 stick has a temperature sensor.
- Everything live updates every second, and twice a second with the graphs open. Before it was every fourth second.
- Click Processor, Memory or Graphics on Home for live graphs of temperature, speed, usage, power and more, up to 15 minutes back.
- Apps shows at once which programs you already have, and finds more of them.
- 51 new tweaks, 224 in all. Among them: free the Print Screen key, stop accidental Narrator and mouse keys, "Run with priority" and "Restart File Explorer" in the right-click menu, faster copies to a NAS, long file paths, and less data from Office and Search. Sixteen of them are in Experimental with a warning.
- 28 of the new tweaks make Windows itself lighter: fewer services and scheduled jobs in the background, fewer logs, Fast Startup off, and less from Brave, Firefox and Office. Ten of them are in Experimental, because something stops working. No FPS gain is measured for these.
- "Shortest key repeat delay" no longer turns Num Lock on or off.
- Astral never stops or starts a driver while Windows runs, because that can freeze the PC. Drivers change at the next restart.
- A scheduled job that Windows keeps for itself no longer stops the rest of a tweak.

## 0.2.3

- Temperature, speed and load for graphics cards of every make. Before, only NVIDIA cards showed temperature and speed.
- The processor's real speed right now. Before, many PCs only showed the base speed.
- Speed, timings and temperature are always visible on Home, without opening the details.
- Astral shows the processor's temperature, and the memory's temperature and timings, from HWiNFO while it is open. MSI Afterburner works for the processor. Home explains how. Astral has no driver of its own for this, because anti-cheat can block such drivers.

## 0.2.2

- New category, **Experimental**: 45 tweaks that can cause problems. Each one says in plain words what can go wrong, and Astral asks once more before it turns them on. Undo puts everything back, as always.
- Among them are hidden driver values for NVIDIA and Radeon, processor and USB power, network values, more services to turn off, and more privacy for Edge and Windows. They only reach a card from the right maker.
- They are never picked by "Review safe tweaks", never listed under "Most FPS", and they promise no more FPS.
- If the graphics driver crashes, Home also points at the experimental graphics tweaks.
- "Num Lock on after sign-in" now survives a restart. Windows wrote it over when the key itself was off.
- Astral opens even if Windows is slow to answer, for example after a driver crash. Before, it could stay on the start picture.
- 173 tweaks in all.

## 0.2.1

- **Fixed: flickering and graphics driver crashes in full screen.** "Turn off multiplane overlay" also set `DisableOverlays`, which can crash full screen games. The value is gone, Astral puts it back by itself on PCs that have it, and Tweaks finds it if another tool set it. Restart the PC afterwards.
- Astral tells you on Home when the graphics driver has crashed while its graphics changes are on, and undoes them with one click.
- "Undo all changes" goes on when one thing cannot be put back, and tells which. Before, one error left everything after it on.
- The undo history survives if the PC freezes or loses power while Astral saves it.
- The rest of Astral keeps working while Windows takes long over one change.
- Astral no longer waits for ever when Windows or the NVIDIA driver does not answer, for example after a driver crash.
- Astral draws nothing and asks Windows for less while another program is in front, so it takes less from your game on a second screen.
- Background programs get their normal speed back also when Astral was closed during Game Mode.
- "Undo all changes" tells you to close a game that is running, because the game would write its settings back.
- The higher power limit is taken back by itself if the graphics driver has crashed with it.
- Astral finds and repairs `TdrLevel`, which stops Windows from restarting a graphics driver that has crashed.
- "Most FPS" no longer lists multiplane overlay and full screen optimizations. They are fixes for a problem, not more FPS.
- The grey Windows title bar is gone. Astral has its own window buttons, and the background goes all the way up.
- Tweaks with several choices, such as Windows Game Mode, no longer say "Already on" when they are set to Off.
- Rings no longer stay on the screen after each click when animations are turned off in Windows.

## 0.2.0

First public beta.

- 128 tweaks for games, a quicker Windows, a cleaner look and more privacy. Each one can be undone.
- Shows what was already on before Astral came, and finds harmful settings that other tools left behind.
- Choose the power plan: your own, Ultimate Performance or Astral Power Plan.
- Astral.nip, NVIDIA profiles for nine esports games and one for all games, and your own .nip files. The old driver settings come back with one click.
- FPS meter for games: average, 1% low and 0.1% low, before and after. Also lists programs that can draw over games.
- Install and update programs with winget, Microsoft's own installer.
- Repair Windows files, reset Windows Update, and turn Windows features on and off.
- Uninstall OneDrive. Your own files stay.
- Save your choices to a file and load them on another PC.
- Uninstall programs and clear the folders they leave behind.
- Uninstall Microsoft Edge and its files. WebView2 stays, because other programs need it.
- Give Counter-Strike 2, Valorant, Fortnite, PUBG and Marvel Rivals their own processor cores.
- Most FPS: 33 tweaks sorted by processor, memory and graphics card, those with test results first, and a button in Games that also draws the game at 70% and removes its FPS limit.
- Highest power limit for NVIDIA cards, as far as the maker allows. Back to what it was with one click.
- Free memory: takes back what background programs hold but do not use. Game Mode does it by itself when memory is short.
- Programs to tune the processor and the graphics card, installed by Astral.
- New for games: Xbox mode, 3D V-Cache for Ryzen 9 X3D, saved shaders on Radeon, Steam off the graphics card, browser tabs that give memory back, and games always on the fast graphics card.
- Games: see what takes processor and memory and close it, and lower the settings in Counter-Strike 2, Valorant, Fortnite, PUBG, Marvel Rivals and other Unreal Engine games with one click.
- Game Mode also makes browsers and sync programs give way to the game.
- Game Mode, cleaner, remove apps, startup apps, network tools and a benchmark for before and after.
- Checks for things that cost frames: a slow screen setting, memory below its rated speed, Resizable BAR, and a power plan that does not suit the processor.
- A console that shows every change Astral makes.
- New versions can be installed from inside Astral.

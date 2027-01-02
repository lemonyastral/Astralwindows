# What each tweak really does

Reviewed 2027-01-02, 246 tweaks. Nothing was removed because it lacks a proven gain: the user wants to decide that after measuring. "Benchmark, In games" in Astral shows the real difference on a PC.

Nothing here has been measured by us on a gaming PC. The verdicts come from Microsoft's documents and public tests.

## Can help games (21)

| Tweak | Verdict |
|---|---|
| Power plan | Can steady 1% lows on processors that change speed often. Often no difference on a desktop. |
| Disable mouse acceleration | Changes the feel of the mouse, not FPS or delay. |
| Faster windowed games | Microsoft documents lower delay in DirectX 10 and 11 games without exclusive full screen. |
| Hardware-accelerated GPU scheduling | Small or no difference in average FPS. NVIDIA Frame Generation needs it. |
| Windows Game Mode | On from the start. Only helps when something else is busy. |
| Turn off Xbox Game Bar capture | Only when background recording was on. It is off from the start on most PCs. |
| Give Counter-Strike 2 its own processor cores | Best measured gain of all: 827 to 897 FPS and 255 to 284 in 1% low in CS2 on a Ryzen 7 7800X3D (9Erza, CS2-Optimization-Guide, April 2026). Another player lost FPS on a 9800X3D. |
| Xbox mode for games | Tests disagree. AncientGameplays (11 games, RTX 4070 Ti Super): 1% low 15% better at 1080p, only about 2% on an RX 9070. Linus Tech Tips: no difference in seven games, up to 1.2 GB less memory used. |
| Keep games on the 3D V-Cache | AMD's own list. Matters when Game Bar does not recognise the game or is removed. We found no FPS test of the list itself. |
| Browser tabs give their memory back | Documented by Microsoft and Google to save memory. Helps only when a browser with many tabs is open and memory is short. |
| Games always get the fast graphics card | Large difference if a game has ended up on the built-in graphics, none otherwise. A Windows setting, documented by Microsoft. |
| Processor priority for esports games | Our CI test: 54% of the processor work with four busy programs, 104% with above normal, 103% with high, no difference on a quiet PC. Only when other programs keep the processor busy. Windows Game Mode sets the priority back to normal (nohuto/win-config). |
| Turn off Memory Integrity | CS2 on a Ryzen 7 7800X3D: 875 to 900 FPS and 274 to 288 in 1% low (9Erza). Other tests: from nothing to a few percent. Lowers security. |
| Turn off virtualization-based security | Tom's Hardware and others measured a few percent when the processor is the limit. Lowers security. |
| Turn off multiplane overlay | Fixed hard stutter in CS2 with two screens at different refresh rates in one public report (Danil1ch). No gain with one screen. |
| Variable refresh rate in more games | A Windows setting for windowed DirectX 11 games. Smoother on a screen with variable refresh rate, not more FPS. |
| Turn off Auto HDR | Only on an HDR screen where it was on. The cost is small. |
| Real full screen in older games | Fixes stutter in some older games. No difference or worse in others. |
| Keep ping steady during Windows downloads | Steadier ping while Windows downloads in the background. Documented by Microsoft. |
| Do not slow down games that crashed | Only for a game Windows has put on its slower memory after crashes. Microsoft documents it for Windows 7, and the setting is still there. |
| Keep the network card awake | Against short drops from power saving. No lower ping otherwise. |

## No proven gain (12)

| Tweak | Verdict |
|---|---|
| Turn off power throttling | Games are not throttled while you play them. Can help a game or server in the background. |
| Give Valorant, Fortnite, PUBG and Marvel Rivals their own cores | The same idea as for Counter-Strike 2, but no test of these games was found. Set on the launcher and inherited, the way Bitsum recommends for games with anti-cheat. Bitsum does not recommend it for Valorant. |
| Always keep Radeon shaders | A known driver value. Only reports from players, no measurement found. |
| Steam leaves the graphics card alone | A Steam setting. Less graphics memory used. No FPS test found. |
| No Game Bar helper beside your games | Players report fewer stutters. No controlled test found. |
| Stop searching memory for duplicates | Saves a little processor time. No FPS test found. |
| High priority for games in the multimedia scheduler | Microsoft: GPU Priority and SFIO Priority are not used. The rest only counts for programs that sign up. Added because the user wants it. |
| Precise timer for the whole system | Works as described. Most games already ask for a fine timer, so many will see nothing. |
| Fewer mouse messages to background windows | Documented by Microsoft. No FPS test found. |
| Reserve less CPU for background tasks | One public test (Verified-Tweaks) saw no clear difference. |
| Answer every network packet at once | Documented to lower delay and cost processor time. We found no test in games. |
| "Run with priority" in the right-click menu | Windows own way to start a program with a priority. See the tweak for esports games for our test. |

## Works, not FPS (64)

| Tweak | Verdict |
|---|---|
| Pause unused services | These services are mostly asleep, so the gain is very small. |
| Turn off printing | Does what it says. No FPS gain is claimed. |
| Stop Windows AI from holding memory | Does what it says. No FPS gain is claimed. |
| Turn off hibernation | Does what it says. No FPS gain is claimed. |
| Menu open delay | Feels quicker because Windows waits less. |
| Hover delay | Feels quicker because Windows waits less. |
| Reduce visual effects | Feels quicker because nothing is animated. |
| Stop Store apps in the background | Windows 11 has no switch for it any more. The second value was added 2026-12-26. Effect depends on the apps. |
| Stop Edge in the background | Does what it says. No FPS gain is claimed. |
| Turn off Widgets | Does what it says. No FPS gain is claimed. |
| Open large folders faster | Does what it says. No FPS gain is claimed. |
| Do not wake the PC for maintenance | Does what it says. No FPS gain is claimed. |
| Block software from the motherboard | Does what it says. No FPS gain is claimed. |
| Stop companion apps for new devices | Does what it says. No FPS gain is claimed. |
| Stop suggested apps from installing | Does what it says. No FPS gain is claimed. |
| Open startup apps without delay | Startup apps start sooner. The start itself can feel busier. |
| Keep Windows Update away from drivers | Does what it says. No FPS gain is claimed. |
| Fewer background processes | Fewer processes and less memory used. No FPS gain unless memory is short. |
| Do not note when files are read | Fewer writes. Too small to feel on an SSD. |
| No old short file names | Only noticed in folders with very many files. |
| Stop Chrome in the background | Does what it says. No FPS gain is claimed. |
| Stay offline while asleep | Does what it says. No FPS gain is claimed. |
| Do not reopen programs by themselves | Does what it says. No FPS gain is claimed. |
| Do not keep File Explorer ready in memory | A setting in File Explorer. About 35 MB less memory used in one published test. |
| Stop links to your phone and other devices | Two Windows policies. Fewer background processes. No FPS gain unless memory is short. |
| New NVMe driver from Windows Server | Faster SSD in tests, but testers saw about no difference in games. Blocked by Microsoft on many versions. Added because the user wants it. |
| No hidden AI model in Chrome and Edge | Documented by Google and Microsoft. Saves about 4 GB of disk. |
| Stop measuring power use per program | Values Windows reads at boot. Small saving in the background. |
| Stop performance logging in the disk driver | Values the storage driver reads. Small saving in the background. |
| Stop three logs nobody reads | Three trace sessions that nothing in Windows was found to read. |
| Stop checking programs for old problems | Windows policies. Less work in the background. |
| Do not archive apps by itself | A Windows policy. |
| Stop the service that watches for a slow PC | Does what it says. No FPS gain is claimed. |
| Stop the services that check your programs | Does what it says. No FPS gain is claimed. |
| No background jobs that go through your programs | Does what it says. No FPS gain is claimed. |
| No background jobs that write reports | Does what it says. No FPS gain is claimed. |
| No background jobs for maps, speech and shop demos | Does what it says. No FPS gain is claimed. |
| Stop more logs that start with Windows | Does what it says. No FPS gain is claimed. |
| Stop Windows from timing itself | Does what it says. No FPS gain is claimed. |
| A fresh Windows at every start | Does what it says. No FPS gain is claimed. |
| Search follows the power mode | Does what it says. No FPS gain is claimed. |
| Start the app installer only when needed | Does what it says. No FPS gain is claimed. |
| Icons instead of thumbnails | Does what it says. No FPS gain is claimed. |
| Simpler drawing on the desktop | Does what it says. No FPS gain is claimed. |
| No peek at the desktop | Does what it says. No FPS gain is claimed. |
| Remove extras from Brave | Does what it says. No FPS gain is claimed. |
| Turn off Sticky Keys shortcuts | Stops an interruption. No FPS gain. |
| Stop Alt+Shift from switching keyboard language | Stops an interruption. No FPS gain. |
| Let your RGB program control the lights | Stops an interruption. No FPS gain. |
| Stop the controller from opening Game Bar | Stops an interruption. No FPS gain. |
| Keep game volume during calls | Works. Nothing to do with FPS. |
| Turn off pop-up notifications | Stops an interruption. No FPS gain. |
| No update restarts while you play | No restart in the middle of a game. Updates are still installed. |
| Turn off the Windows key | Stops slips. No FPS gain. |
| Shortest key repeat delay | Works where Windows key repeat is used. Not in most shooters. |
| No Game Bar tips | Removes a pop-up. |
| Allow long file paths | Documented by Microsoft. |
| Do not share updates with other PCs | Does what it says. No lower ping. |
| Encrypt website lookups | Does what it says. No lower ping. |
| Stop asking the local network for names | Does what it says. No lower ping. |
| Do not hold back copies over the home network | Documented by Microsoft for slow, distant links. Often no difference at home. |
| No background jobs for cloud backup | Does what it says. No FPS gain is claimed. |
| No background jobs that look for problems | Does what it says. No FPS gain is claimed. |
| The network cannot wake the PC | Documented by Microsoft. Nothing to do with ping. |

## Privacy (37)

| Tweak | Verdict |
|---|---|
| Disable telemetry | Home and Pro keep the lowest level Windows requires. |
| Remove advertising ID | Does what it says. |
| Disable Recall | Does what it says. |
| Turn off telemetry tasks | Does what it says. |
| Turn off activity history | Does what it says. |
| Turn off tailored experiences | Does what it says. |
| Turn off online speech recognition | Does what it says. |
| Stop collecting typing and handwriting | Does what it says. |
| Stop tracking which apps you start | Does what it says. |
| Turn off feedback requests | Does what it says. |
| Do not send error reports | Does what it says. |
| Hide your language list from websites | Does what it says. |
| Keep the clipboard on this PC | Does what it says. |
| Turn off location | Does what it says. |
| Turn off AI in Windows apps | Does what it says. |
| Turn off web results in Search | Does what it says. |
| Remove tips and ads from the lock screen | Does what it says. |
| Remove suggestions from Settings | Does what it says. |
| Turn off tips and welcome screens | Does what it says. |
| Remove suggestions from Start | Does what it says. |
| Remove ads from File Explorer | Does what it says. |
| Remove extras from Edge | Does what it says. |
| Turn off AutoPlay | Does what it says. |
| Turn off NVIDIA driver telemetry | Two values from NVIDIA's own code. No FPS gain. |
| Turn off Office data collection | Policies documented by Microsoft for Office 2016 and later. |
| Search keeps no history | The same switches as in Settings, Search. |
| Stop usage logs that start with Windows | Two trace sessions for usage data. Not every PC has them. |
| Turn off Remote Assistance | Documented by Microsoft. |
| No background jobs from Office | Does what it says. |
| Turn off Firefox data collection | Does what it says. |
| Fetch no tips from the internet | Does what it says. |
| Send no memory dumps | Does what it says. |
| Keep AI away from your apps | Windows policies. The one for File Explorer is only described by others, not by Microsoft. |
| No AI in Edge | Edge policies documented by Microsoft. Some only count for work accounts. |
| No Rewards or Collections in Edge | Does what it says. |
| No suggestions about your account, phone or websites | Does what it says. |
| No background jobs that measure new features | Does what it says. |

## Look and habit (37)

| Tweak | Verdict |
|---|---|
| No accidental Narrator, mouse keys or contrast | The documented flag for the shortcut is removed. Stops a game from losing focus by accident. |
| Print Screen does not open Snipping Tool | The same switch as in Settings, Accessibility, Keyboard. |
| Taskbar alignment | Does what it says. |
| Windows theme | Does what it says. |
| Show seconds in the clock | Does what it says. |
| Num Lock on after sign-in | Does what it says. |
| Show details when Windows crashes | Does what it says. |
| Show file extensions | Does what it says. |
| Show hidden files | Does what it says. |
| File Explorer opens to | Does what it says. |
| End task from the taskbar | Does what it says. |
| Hide the Task view button | Does what it says. |
| Search on the taskbar | Does what it says. |
| Classic right-click menu | Does what it says. |
| Shorter right-click menu | Does what it says. |
| Remove Recommended from Start | Does what it says. |
| Hide recent files | Does what it says. |
| Remove Gallery from File Explorer | Does what it says. |
| Compact File Explorer | Does what it says. |
| Show details when copying files | Does what it says. |
| Turn off the snap pop-ups | Does what it says. |
| Only windows in Alt+Tab | Does what it says. |
| Skip the Settings home page | Does what it says. |
| Skip the lock screen | Does what it says. |
| Sharp sign-in background | Does what it says. |
| Turn off the startup sound | Does what it says. |
| Full quality wallpaper | Does what it says. |
| Hide user switching | Does what it says. |
| No pop-ups from your phone | Does what it says. |
| Do not minimise windows by shaking one | Does what it says. |
| No "Shortcut" in the name of new shortcuts | Does what it says. |
| Full right-click menu for many files | Does what it says. |
| Show what Windows does when it starts | Does what it says. |
| Remove Home from File Explorer | Does what it says. |
| Remove Network from File Explorer | Does what it says. |
| More pins in Start | Does what it says. |
| "Restart File Explorer" on the desktop | Does what it says. |

## Experimental, with a warning (75)

| Tweak | Verdict |
|---|---|
| Hidden NVIDIA power values | The screen can go black or the graphics driver can crash. If the screen stays black, start Windows in Safe Mode and press "Undo all changes" there. The card uses more power and gets warmer when it does nothing. Installing the driver again removes the values. |
| Lock NVIDIA power and clock values | The screen can go black or the graphics driver can crash. If the screen stays black, start Windows in Safe Mode and press "Undo all changes" there. The card runs hot and loud also on the desktop. In one test with some of these values, Valorant fell from 211 to 197 FPS. |
| Hidden Radeon driver values | The screen can go black or the graphics driver can crash. If the screen stays black, start Windows in Safe Mode and press "Undo all changes" there. Warmer card, higher power use. Pictures in games can look worse, and AMD Software can show other settings than the ones in use. |
| Lowest Radeon power latencies | The screen can go black or the graphics driver can crash. If the screen stays black, start Windows in Safe Mode and press "Undo all changes" there. We found no test that shows a gain. |
| Graphics scheduler values | No gain is known: we found nothing that shows that Windows uses these values. If the driver does use them, the card can run warmer or the screen can flicker. |
| Turn off the graphics energy driver | Power use per app can be missing in Windows. Some tools and laptops can report the battery wrong. |
| Lowest latency tolerance everywhere | A laptop loses battery time, sleep can stop working and the PC gets warmer. The screen can go black or the graphics driver can crash. If the screen stays black, start Windows in Safe Mode and press "Undo all changes" there. We found no test that shows a gain. |
| More processor power values | Sleep can stop working on laptops, and the battery lasts shorter. Most of the values have no known effect. |
| Kernel clock values | No gain is known: we found nothing that shows that Windows uses these values. If a later Windows does use them, the PC can become unstable. |
| Spread timer work over the cores | Can lower or raise the delay, depending on the PC. Can cause stutter or instability. |
| Desktop window manager values | No gain is known: we found nothing that shows that Windows uses these values. If the screen flickers or windows look wrong, undo it. |
| Stop USB power saving | Microsoft advises against it. Laptops lose battery time, and the mouse and keyboard may no longer wake the PC. |
| Smaller mouse and keyboard buffer | It gives no lower delay. With a fast mouse, such as 4000 or 8000 Hz, movement and key presses can be lost. |
| Processor time for the program in front | Other values than Windows own can make sound crackle, games stutter or recording and streaming lag. |
| Network driver buffers | Games, voice chat or downloads can lose their connection or become slower. Most of these values are undocumented. |
| Old TCP values | Downloads can become much slower and connections can give up too early. The games Astral is made for use UDP, so their ping does not get lower. |
| More power saving off on the network card | The network can drop for a moment when it is turned on, and the card uses a little more power. |
| Close programs that do not answer after one second | You can lose work that is not saved, and a program or service that is saving can leave a damaged file. |
| Turn off prefetching | Programs, games and Windows itself start slower, also on an SSD. |
| More animations and effects off | Some of them have no effect in Windows 11, and Windows may choose its own look again later. |
| Fewer checks and live tiles in File Explorer | Windows no longer warns when a disk is almost full, and shortcuts to files that have moved stop working. |
| Updates wait until you press Download | You must install updates yourself in Settings. A PC without security updates is much easier to attack, and anti-cheat can refuse to start on an old Windows. |
| Remove game recording completely | Recording, clips and screenshots with Game Bar stop working, and Windows can show an error when a game starts Game Bar. |
| Turn off sync for mail, contacts and calendar | Mail, contacts and calendar in Windows apps stop updating. |
| Block old encryption | Old programs, games, printers and routers that only know the old versions can no longer connect. |
| Block old sign-in to network folders | Network drives, a NAS, shared printers and remote desktop can stop working. |
| Turn off Remote Desktop | You can no longer reach this PC with Remote Desktop yourself. |
| Fewer ways to find names on the network | Old NAS devices and shared folders can disappear. Websites can open slower with some VPNs or with two networks. |
| Block location for every user | Weather, maps, Find my device and automatic time zone stop working, and Settings says that your organization manages it. |
| More privacy in Edge | Edge no longer fills in addresses and payment cards for you, and says that your organization manages it. |
| Block Cortana and web search with policies | Settings for search are locked and say that your organization manages them. |
| More data collection off | Spotlight pictures on the lock screen stop, some settings are locked, and Windows troubleshooters can find less. |
| Turn off pen, ink and voice typing | Voice typing, handwriting and the pen menu stop working. |
| No message sync and no button that shows passwords | You can no longer look at a password you are typing in Windows. |
| Hide the NVIDIA icon by the clock | Only the icon goes away. You open the NVIDIA app from Start instead. |
| Stricter clock sync between cores | The clock can become unstable on some PCs, which gives stutter. We found no test that shows a gain. |
| No picture while Windows starts | The screen is black while Windows starts, so it is harder to see if something is wrong. The start is not clearly faster. |
| Turn off Bluetooth | Bluetooth headsets, controllers, mice and keyboards stop working. Do not use it if your only mouse or keyboard is Bluetooth. |
| Turn off the search index | Search in Start and File Explorer becomes much slower, and search in Outlook can stop working. |
| Turn off SysMain | Programs can start slower, above all on a hard drive. Game Mode already pauses it while you play. |
| Turn off the Xbox services | Game Pass, Minecraft, Forza and other games from Xbox and Microsoft Store can no longer sign in, save or start. |
| Turn off GameInput | Controllers, wheels and some mice can stop working in games, and some new games refuse to start. |
| Turn off troubleshooting and data usage | Windows can no longer find or fix problems by itself, and network settings can show errors. |
| Turn off themes | Windows can look wrong, and settings for colours and backgrounds can stop working. |
| Turn off eight more services | Parental controls, location, VR streaming, some VPNs and old network names can stop working. Shortcuts to files that move break. |
| Stop power saving for disks | The disk gets warmer and a laptop's battery lasts shorter. Sleep can use much more power. No gain in games is known. |
| USB controllers never idle | A USB device can stop working until the PC restarts. Higher power use, and the PC may not sleep as deep. No gain is known. |
| Kernel interrupt values | Microsoft does not describe them and no gain is known. They can cause stutter or an unstable PC. |
| Power event values | Microsoft does not describe them and no gain is known. Sleep and battery reports can stop working. |
| No sleep and driver logging | Battery and sleep reports get empty, and driver problems are harder to find. The gain is very small. |
| Turn off network discovery | Other PCs, NAS, TVs and printers no longer show up by themselves. Games that open ports in the router can get a strict NAT, with trouble in voice chat and matchmaking. |
| Turn off the services for connected devices | Night light stops working. Phone Link and nearby sharing stop too, and Bluetooth in Settings can act up. |
| Turn off contacts and messages | Mail, Calendar and other Store apps that use your contacts can lose them or stop working. |
| Turn off smart cards and NFC | Card readers for the bank, work or ID cards stop working, and so do some security keys. |
| Turn off sensors | On laptops and tablets the screen no longer turns or changes brightness by itself. Windows Hello can also have trouble. |
| Turn off scanners | Scanners, the scanner in your printer and some cameras stop working. |
| Stop sharing files from this PC | Nobody can open shared folders or printers on this PC. You can still open folders on others. |
| Turn off the data usage driver | Data usage in Settings and network use per app in Task Manager can be empty. |
| Turn off crash reports and test versions | Crashes leave no report to search in, troubleshooters fail, and you cannot get test versions of Windows. Microsoft advises against turning two of them off. |
| Turn off services for companies and mobile data | Mobile hotspot, offline files, web folders and network disks (iSCSI) stop working. Do not use it on a work PC. Most of them sleep until needed, so the gain is small. |
| Turn off the NVIDIA service | NVIDIA Control Panel does not open, and the NVIDIA app and its overlay stop working. Some display settings may not be set at start. Undo it before you change anything there. |
| The processor handles every network packet itself | Downloads cost more processor time and can get slower on a fast line. Game packets are small and rarely bundled, so many will see no difference. |
| Keep the network card at full speed | The card uses more power, also when the PC sleeps. With a bad cable the connection can drop, because the card no longer goes down to a slower speed. |
| Turn off flow control on the network card | Packets can get lost when the line is full, and downloads can get slower. |
| Turn off the old IPv6 tunnels | Voice chat and inviting friends can stop working in Xbox and Game Pass games. Undo it if Settings, Gaming, Xbox Networking says that Teredo is blocked. |
| Message interrupts for graphics and network cards | A card that cannot do it stops working: no network, or only a simple picture, until you undo it and restart. Newer cards already do this, and then nothing changes. Installing a driver puts it back. |
| Graphics and network cards are answered first | Sound can crackle, and the mouse or the disk can have to wait. No gain has been measured. Run the delay test under Drivers before and after. |
| Turn off Windows' channel for offers | The daily pictures on the lock screen and the desktop (Windows Spotlight) stop. Choose a picture of your own in Settings. |
| Turn off Windows' own VPN | VPN connections made in Windows Settings stop working, and so do some VPN programs for work. |
| Turn off hardware notices | AutoPlay stops, and some backup, scanner and camera programs no longer start when you connect something. |
| Turn off push messages from the internet | Mail, calendar and chat apps from the Store no longer tell you when something arrives. Some of them can also be slow to update. |
| Turn off the service for screen brightness | On a laptop you can no longer change the brightness, and Night light can stop. |
| Turn off Logitech's service for lights | Logitech lights no longer follow Dynamic Lighting in Windows Settings. G HUB itself still controls them. |
| No automatic checks of disks | Errors on a disk are found later, perhaps when files are already damaged. Storage Sense no longer cleans by itself. |
| No background jobs for work networks | Do not use it on a PC from work or school: files from there stop syncing, and signing in can fail. |

## Duplicates removed 2026-12-26

- Apps: "Web Search from Bing" (the tweak "Turn off web results in Search" does it) and "Start Experiences" (the tweak "Turn off Widgets" does it).
- Apps: three entries for Xbox Game Bar became one.
- "Disable Recall and Copilot" is now "Disable Recall". The Copilot app is removed under Apps, in one place.
- OneDrive and Edge have their own tabs and are not in the list of programs too.

Looked at for the 17 tweaks added in the evening and left out: process priority through Image File Execution Options (anti-cheat can react, so Game Mode lowers background programs instead), USB selective suspend (Microsoft strongly recommends to keep it), automatic maintenance off (stops TRIM), Xbox services off (they only start when needed), global timer resolution and memory compression (no proof).

Looked for in measured CS2 tests on 2026-12-27 and left out because they gave nothing or made it worse: core parking off (half a percent slower, rigpolice.com), MSI mode for the graphics card (no difference, already on), old CS2 launch options (none helped, -mainthreadpriority 2 was slower), kernel, DPC, NVMe and Direct3D values (no difference or worse, Verified-Tweaks), binding FACEIT to one core (no difference). FACEIT itself costs about 5%.

WindowsHero (MIT) was read on 2027-01-02 for which settings exist, and 22 tweaks came from that. MSI mode is now there with a warning, because the owner wants such tweaks anyway. Left out: Defender exclusions and blocking of drive encryption (security), BBR2 (only for TCP, and known to break programs that talk to each other on the PC), removing the QoS and discovery parts from the network card, 512 network buffers (fewer can lose packets), services that Windows already has off (RemoteRegistry, RemoteAccess, NetTcpPortSharing, AppVClient, UevAgentService, shpamsvc), Edge's updater (security), and its FPS percentages.

Guards against new ones: `tweaks.rs` (registry values, services, tasks, commands, titles), `debloat.rs` (packages, titles), `winget.rs` (ids, titles), `features.rs`.

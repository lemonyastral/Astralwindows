# Adding tweaks

> The easy way, without code: put a `.reg` file in [`regfiler/`](../regfiler/README.md).

All tweaks live in `src-tauri/core/catalogue/tweaks.json`. The app reads this file at startup and **refuses to load it if any rule below is broken**. `cargo test -p astral-core` and CI check the same rules, so a duplicate can never reach a release.

## Kinds
- `registry`: an on/off switch. Lists registry operations with an `on` value, an optional `default`, and a type (`Dword`, `Str`, `Qword`, `Binary` as hex like `"90 12 03 80"`).
- `choice`: several options, each with its own operations. One option is the Windows default (`baseline`).
- `service`: sets the start type of Windows services (`automatic`, `manual`, `disabled`) and stops them when disabled. Services that do not exist on a PC are skipped, and Astral never creates one. Undo restores the saved start type and starts the service again if it was automatic.
- `tasks`: disables scheduled tasks, written as full paths like `\\Microsoft\\Windows\\Folder\\Name`. Undo only re-enables tasks that were enabled before.
- `command`: runs `on` steps, and **requires** `off` steps as the way back plus a `state` that tells Astral whether it is on. Prefer a registry `state`, because command output changes with the Windows language. Steps run without a shell, and only these programs are allowed: powercfg, bcdedit, netsh, fsutil, sc, net, wevtutil, ipconfig, dism, w32tm, lodctr. If the setting was already on before Astral, Astral does nothing and will not undo it later.
- `power`: the Ultimate Performance power plan (only one allowed).
- `planned`: shown as "Coming soon", changes nothing.

## Duplicate rules
1. Every `id` is unique (lowercase letters, digits, dashes).
2. Every title is unique (ignoring case, spacing and punctuation).
3. No two tweaks may write the same registry value (hive, key and name, ignoring case). Options inside one `choice` may share a target.
4. Categories, and option ids and labels inside a choice, are unique.
5. A service, a scheduled task or a command can belong to one tweak only. Services count as registry targets, so a service tweak and a registry tweak cannot change the same service.
6. `min_build` and `max_build` (optional) limit a tweak to Windows builds, for example `"min_build": 26100` for 24H2 and newer. Windows 11 builds: 22000 (21H2), 22621 (22H2), 22631 (23H2), 26100 (24H2), 26200 (25H2). On other builds the tweak is shown switched off with the reason.
7. Unknown fields are rejected, so typos do not silently do nothing.

8. Harmful settings are refused: `HARMFUL_TARGETS` and `HARMFUL_ARGS` in `tweaks.rs` list what other tools sell as FPS tweaks but that lowers security, breaks anti-cheat or causes stutter (Defender, firewall, Secure Boot, page file, HPET and dynamic tick, Nagle, CPU security fixes and so on), each with the reason.

9. Tweaks that can cause problems go in the category `Experimental` and need `"risk"`: what can go wrong, in plain words. They must be `advanced` and may not have `gain` or `helps`. The user has to accept the risk in a dialog. Only the harmful settings in `WITH_WARNING` are opened by a risk. Protection, updates, anti-cheat, `DisableOverlays`, `Tdr*` and anything that can stop Windows from starting stay refused.
10. `{nvidia}` and `{amd}` mean every graphics card from that maker (by its PCI id), and need a `risk`.

## Safe or advanced
"Review safe tweaks" ticks every on/off tweak that is not `advanced`. So a tweak that removes a feature, lowers security or is a matter of taste must be `advanced`.

All problems are reported together, so one run shows everything to fix.

## Lists in one value
Some values hold several settings, such as `SwapEffectUpgradeEnable=1;VRROptimizeEnable=0;`. Add `"part": "SwapEffectUpgradeEnable"` to the operation, with a text value. Astral then changes only that entry, also when undoing.

## Network cards
A key that ends with `{network}` means every real network card in the PC. With `"existing": true` the value is only changed where the driver already has it, with the same type. `{graphics}` means every graphics card, may have a subkey after it, and always needs `existing`. `"keep": true` leaves the value alone when Windows already has another one there. A value named `{games}` means the program of every game Windows has noticed (`GameConfigStore`).

## Only on some PCs
`"needs": { "hive", "key", "name", "missing" }` names a registry value that shows that the PC has the hardware or program. Without it the tweak is shown switched off with the text in `missing`.

## Measured gain
`"gain"` is one sentence with what a test found in games. It is shown on the tweak, which is then listed first under "Most FPS". Leave it out when there is no number.

`"helps"` (`cpu`, `ram` or `gpu`) puts the tweak under "Most FPS", in that group. A tweak with `gain` must have it.

# Adding tweaks

All tweaks live in `src-tauri/core/catalogue/tweaks.json`. The app reads this file at startup and **refuses to load it if any rule below is broken**. `cargo test -p astral-core` and CI check the same rules, so a duplicate can never reach a release.

## Kinds
- `registry`: an on/off switch. Lists registry operations with an `on` value, an optional `default`, and a type (`Dword`, `Str`, `Qword`, `Binary` as hex like `"90 12 03 80"`).
- `choice`: several options, each with its own operations. One option is the Windows default (`baseline`).
- `power`: the Ultimate Performance power plan (only one allowed).
- `planned`: shown as "Coming soon", changes nothing.

## Duplicate rules
1. Every `id` is unique (lowercase letters, digits, dashes).
2. Every title is unique (ignoring case, spacing and punctuation).
3. No two tweaks may write the same registry value (hive, key and name, ignoring case). Options inside one `choice` may share a target.
4. Categories, and option ids and labels inside a choice, are unique.
5. Unknown fields are rejected, so typos do not silently do nothing.

All problems are reported together, so one run shows everything to fix.

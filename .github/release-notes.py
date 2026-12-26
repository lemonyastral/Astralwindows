"""Prints what CHANGELOG.md says about the current version. Stops the release when the version numbers differ or the text is missing."""
import json, re, sys
version = json.load(open("src-tauri/tauri.conf.json"))["version"]
others = {
    "package.json": json.load(open("package.json"))["version"],
    "src-tauri/Cargo.toml": re.search(r'^version = "(.+?)"', open("src-tauri/Cargo.toml").read(), re.M)[1],
}
for name, v in others.items():
    if v != version:
        sys.exit(f"{name} says {v}, tauri.conf.json says {version}")
m = re.search(rf"^## {re.escape(version)}\b.*?\n(.*?)(?=^## |\Z)", open("CHANGELOG.md", encoding="utf-8").read(), re.M | re.S)
if not m or not m[1].strip():
    sys.exit(f"CHANGELOG.md has nothing about {version}")
print(m[1].strip())

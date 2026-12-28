"""Writes tweaks.js from the app's own catalogue, so the website can never list something Astral does not have. Run after every catalogue change."""
import json, pathlib, sys
here = pathlib.Path(__file__).parent
cat = json.load(open(here.parent / "src-tauri/core/catalogue/tweaks.json", encoding="utf-8"))
val = lambda v: "not set" if v is None else str(next(iter(v.values())))
plain = lambda x: x.replace('{network}', 'each network card').replace('{graphics}', 'each graphics card').replace('{nvidia}', 'the NVIDIA card').replace('{amd}', 'the Radeon card').replace('{games}', 'each game')
def lines(t):
    k = t["kind"]
    if k == "power": return ["powercfg: Ultimate Performance", "powercfg: Astral Power Plan, 55 values"]
    if k == "service": return [f"service {s['name']}: {s['default']} -> {s['start']}" for s in t["services"]]
    if k == "tasks": return [f"task {x.rsplit(chr(92), 1)[1]}: off" for x in t["tasks"]]
    if k == "command": return [" ".join([c["program"], *c["args"]]) for c in t["on"]]
    ops = t["ops"] if k == "registry" else next(o["ops"] for o in reversed(t["options"]) if any(p["value"] != p.get("default") for p in o["ops"]))
    return [f"{o['hive']}\\{plain(o['key'])}\\{plain(o['name']) or '(Default)'}: {val(o.get('default'))} -> {val(o['value'])}" for o in ops]
out = [{"t": t["title"], "s": t["sub"], "c": t["category"], "a": int(bool(t.get("advanced"))), "l": lines(t), **({"r": t["risk"]} if t.get("risk") else {})} for t in cat["tweaks"] if t["kind"] != "planned"]
text = "// Made by build.py from the app's catalogue. Do not edit.\nwindow.TWEAKS=" + json.dumps(out, ensure_ascii=False, separators=(",", ":")) + ";\n"
target = here / "tweaks.js"
if "--check" in sys.argv:
    page = (here / "index.html").read_text(encoding="utf-8")
    if target.read_text(encoding="utf-8") != text: sys.exit("site/tweaks.js is old. Run: python3 site/build.py")
    if f'data-count="{len(out)}"' not in page: sys.exit(f"The website says another number than the app's {len(out)} tweaks")
else:
    target.write_text(text, encoding="utf-8")
print(len(out), "tweaks")

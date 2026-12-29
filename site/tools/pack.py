"""Packs the website with the newest released program in it: python3 site/tools/pack.py <out.zip>. Needs gh."""
import hashlib, json, pathlib, re, subprocess, sys, zipfile
site, repo, exe = pathlib.Path(__file__).parents[1], "lemonyastral/Astralwindows", "Astral-Windows-Tool-Setup.exe"
rel = json.loads(subprocess.check_output(["gh", "api", f"repos/{repo}/releases/latest"]))
asset = next(a for a in rel["assets"] if a["name"] == exe)
data = subprocess.check_output(["gh", "api", f"repos/{repo}/releases/assets/{asset['id']}", "-H", "Accept: application/octet-stream"])
if "sha256:" + hashlib.sha256(data).hexdigest() != asset["digest"]: sys.exit("The program is not the one GitHub lists")
version = rel["tag_name"].lstrip("v")
page = (site / "index.html").read_text(encoding="utf-8")
page, n = re.subn(r'data-get href="[^"]+"', f'data-get download href="{exe}"', page)
page, m = re.subn(r"<html", f'<html data-own="{version}"', page, count=1)
assert n >= 3 and m == 1, (n, m)
with zipfile.ZipFile(sys.argv[1], "w", zipfile.ZIP_DEFLATED) as z:
    for p in sorted(site.rglob("*")):
        r = p.relative_to(site).as_posix()
        if p.is_file() and not r.startswith(("tools/", ".")) and r not in ("build.py", "index.html") and p.suffix != ".md": z.write(p, r)
    for name, content in (("index.html", page), (exe, data)):
        info = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
        info.external_attr, info.compress_type = 0o644 << 16, zipfile.ZIP_DEFLATED
        z.writestr(info, content)
print("Astral", version, "in", sys.argv[1])

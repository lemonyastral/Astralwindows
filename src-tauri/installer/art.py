"""Draws the pictures in the installer. Run it again after changing something: python3 src-tauri/installer/art.py (needs playwright and Pillow)."""
import base64, io, pathlib
from PIL import Image
from playwright.sync_api import sync_playwright
here = pathlib.Path(__file__).parent; root = here.parent.parent
logo = base64.b64encode((root / "public/favicon.svg").read_bytes()).decode()
font = base64.b64encode((root / "gamebench/assets/sora-bold.ttf").read_bytes()).decode()
css = f"@font-face{{font-family:S;src:url(data:font/ttf;base64,{font})}}*{{margin:0;box-sizing:border-box}}body{{font-family:S;background:#0d0817;color:#f4eefc}}"
import random; random.seed(7)
stars = "".join(f'<i style="left:{random.random()*232:.1f}px;top:{random.random()*400:.1f}px;width:{(s:=random.choice([1,1,1,1.6,2.2]))}px;height:{s}px;opacity:{random.uniform(.25,.95):.2f}"></i>' for _ in range(90))
side = f"""<style>{css}
#a{{position:relative;width:232px;height:400px;overflow:hidden;background:
 radial-gradient(150px 120px at 50% 40%,rgba(185,156,248,.50),transparent 70%),
 radial-gradient(220px 150px at 0% 78%,rgba(217,128,245,.30),transparent 72%),
 radial-gradient(200px 170px at 100% 10%,rgba(96,110,255,.32),transparent 72%),
 linear-gradient(180deg,#130a26,#0a0614)}}
#a:after{{content:"";position:absolute;inset:0 0 0 auto;width:1px;background:linear-gradient(transparent,rgba(185,156,248,.45),transparent)}}
i{{position:absolute;border-radius:50%;background:#fff}}
img{{position:absolute;left:46px;top:88px;width:140px;filter:drop-shadow(0 0 16px rgba(185,156,248,.85))}}
b,span{{position:absolute;left:0;width:100%;text-align:center}}b{{top:256px;font-size:27px;letter-spacing:.01em}}span{{top:294px;font-size:9.5px;letter-spacing:.26em;color:#c9bbe8;text-indent:.26em}}</style>
<div id=a>{stars}<img src="data:image/svg+xml;base64,{logo}"><b>Astral</b><span>WINDOWS TOOL</span></div>"""
def button(text): return f"""<style>{css}#a{{width:148px;height:40px;background:#0d0817}}p{{height:40px;border-radius:11px;background:linear-gradient(135deg,#dccbff,#a47cf5);color:#150a2b;font-size:13.5px;display:grid;place-items:center}}</style><div id=a><p>{text}</p></div>"""
pictures = {"side": side, **{n.lower().replace(" ", "-"): button(n) for n in ("Install", "Update", "Open Astral", "Uninstall", "Close")}}
with sync_playwright() as p:
    b = p.chromium.launch()
    for scale in (100, 125, 150, 200):
        page = b.new_page(device_scale_factor=scale / 100)
        for name, html in pictures.items():
            page.set_content(html); page.evaluate("document.fonts.ready"); page.wait_for_timeout(150)
            Image.open(io.BytesIO(page.locator("#a").screenshot())).convert("RGB").save(here / "art" / f"{name}-{scale}.bmp")
    b.close()

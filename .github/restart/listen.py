"""Takes the reports from the virtual PC. Ends with 0 when it is done and nothing went wrong."""
import http.server, os, subprocess, sys, threading, time
os.makedirs("pictures", exist_ok=True)
errors, last, done = [], [time.time()], threading.Event()
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path.startswith("/file/"):
            open("pictures/" + os.path.basename(self.path), "wb").write(self.rfile.read(int(self.headers["Content-Length"])))
            self.send_response(200); self.end_headers(); return
        text = self.rfile.read(int(self.headers.get("Content-Length", 0))).decode("utf-8", "replace")
        print(time.strftime("%H:%M:%S"), text, flush=True)
        last[0] = time.time()
        if "ERROR" in text or '"wrong":["' in text or '"error":"' in text or '"back":["' in text: errors.append(text)
        self.send_response(200); self.end_headers(); self.wfile.write(b"ok")
        if text.endswith("DONE"): done.set()
    def log_message(self, *a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(("0.0.0.0", 8099), H).serve_forever, daemon=True).start()
limit = int(sys.argv[1]) * 60
while not done.wait(10):
    if time.time() - last[0] > limit:
        errors.append(f"no word from the PC for {sys.argv[1]} minutes")
        # What is on its screen? The virtual PC's own control channel can tell even when Windows cannot.
        try:
            subprocess.run([sys.executable, "-m", "pip", "install", "-q", "--break-system-packages", "vncdotool"], timeout=120)
            at = subprocess.run(["docker", "inspect", "-f", "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}", "pc"], capture_output=True, text=True).stdout.strip()
            subprocess.run([sys.executable, "-m", "vncdotool.command", "-s", at + "::5900", "capture", "pictures/frozen.png"], timeout=60)
        except Exception as e: print("no picture of the screen:", e)
        break
print("\n".join(["", "Problems:", *errors]) if errors else "\nEverything worked.")
sys.exit(bool(errors))

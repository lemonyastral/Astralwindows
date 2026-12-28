"""Takes the reports from the virtual PC. Ends with 0 when it is done and nothing went wrong."""
import http.server, os, sys, threading, time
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
        errors.append(f"no word from the PC for {sys.argv[1]} minutes"); break
print("\n".join(["", "Problems:", *errors]) if errors else "\nEverything worked.")
sys.exit(bool(errors))

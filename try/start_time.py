"""Compares how long Meow takes to show a page with two builds of CEF.
start_time.py <bundle> <unpacked official build> [arguments for Meow]"""
import http.server, os, pathlib, shutil, statistics, subprocess, sys, tempfile, threading, time

ROUNDS = 10
bundle, official = map(pathlib.Path, sys.argv[1:3])
painted = threading.Event()
PAGE = b"<!doctype html><p>Hello<script>requestAnimationFrame(() => requestAnimationFrame(() => fetch('/painted')))</script>"


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/painted":
            self.server.at = time.perf_counter()
            painted.set()
        body = PAGE if self.path == "/page" else b""
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
threading.Thread(target=server.serve_forever, daemon=True).start()
other = bundle.with_name("official")
shutil.rmtree(other, ignore_errors=True)
shutil.copytree(bundle, other)
for part in ("Release", "Resources"):
    shutil.copytree(official / part, other, dirs_exist_ok=True)
windows = os.name == "nt"
if windows:
    shutil.copy(official / "Release/bootstrap.exe", other / "meow.exe")
else:
    for folder in (bundle, other):
        subprocess.run(["strip", folder / "libcef.so"], check=True)


def size(folder):
    return sum(file.stat().st_size for file in folder.rglob("*") if file.is_file())


times = {"own": [], "official": []}
folders = {"own": bundle, "official": other}
data = {name: tempfile.mkdtemp() for name in folders}
for name, folder in folders.items():
    print(name, "bundle", round(size(folder) / 1e6, 1), "MB")
for turn in range(ROUNDS + 1):
    for name in sorted(folders, reverse=turn % 2 == 1):
        painted.clear()
        program = folders[name] / ("meow.exe" if windows else "meow")
        start = time.perf_counter()
        meow = subprocess.Popen([program, *sys.argv[3:], f"http://127.0.0.1:{server.server_port}/page"],
                                env={**os.environ, "MEOW_DATA": data[name]}, start_new_session=not windows,
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        shown = painted.wait(40)
        if turn:  # The first start creates the profile.
            times[name].append((server.at - start) * 1000 if shown else float("nan"))
        elif not shown:
            print(name, "showed nothing, exit code", meow.poll())
        time.sleep(1)
        if windows:
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(meow.pid)], capture_output=True)
        else:
            os.killpg(meow.pid, 9)
        meow.wait()
        time.sleep(0.7)
for name, values in times.items():
    print(name, "median", round(statistics.median(values)), "ms, all", [round(v) if v == v else None for v in values])

"""The browser version in a window of its own, on Windows: what build-web.sh does, without a
Unix shell, ImageMagick or the Noto fonts, then a local server and a browser window without
tabs or address bar.

    python tools/windows.py build     compile the game and fill dist/
    python tools/windows.py play      open the game; closing its window stops the server

Needs Rust with the wasm32-unknown-unknown target, Python with Pillow, and Edge, Chrome or
Brave. The translations are not rebuilt (tools/translate.py, banner_text.py, loading_text.py):
the assets' own are used, and the loading screens are the French ones.
"""
import functools
import hashlib
import http.server
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import urllib.parse
import winreg

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS, DIST = os.path.join(ROOT, "assets"), os.path.join(ROOT, "dist")
# Fixed: the browser keeps characters and saved games by address.
PORT = 8000
PROFILE = os.path.join(os.environ["LOCALAPPDATA"], "VendettaWeb")


def read(path):
    with open(path, encoding="utf-8", newline="") as f:
        return f.read()


def write(path, text):
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def digest(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()[:16]


def replace(text, old, new):
    if old not in text:
        sys.exit(f"build: {old!r} not found")
    return text.replace(old, new)


def run(*command, **options):
    return subprocess.run(command, cwd=ROOT, check=True, **options)


def loader():
    """macroquad's JavaScript, with build-web.sh's changes (see there for why)."""
    lock = read(os.path.join(ROOT, "Cargo.lock"))
    version = re.search(r'name = "macroquad"\s+version = "([^"]+)"', lock).group(1)
    home = os.environ.get("CARGO_HOME") or os.path.join(os.path.expanduser("~"), ".cargo")
    registry = os.path.join(home, "registry", "src")
    paths = [os.path.join(registry, d, f"macroquad-{version}", "js", "mq_js_bundle.js") for d in os.listdir(registry)]
    text = read(next(p for p in paths if os.path.exists(p)))
    text = replace(text, "function i(){}register_plugin=function(e){e.env.ws_connect", "var register_plugin;function i(){}register_plugin=function(e){e.env.ws_connect")
    text = replace(
        text,
        'function(e){console.error("Failed to decode audio buffer",e)})',
        'function(x){console.error("Failed to decode audio buffer ("+s+" octets)",x),n.set(i,e.createBuffer(1,1,e.sampleRate))}).catch(function(){})',
    )
    attributes = "{antialias:false,alpha:false,depth:false,stencil:false,premultipliedAlpha:false}"
    for context in ("webgl", "webgl2"):
        text = replace(text, f'getContext("{context}")', f'getContext("{context}",{attributes})')
    return text


def scenarios():
    """Lists the scenarios copied by hand (tools/scenarios.py), keeping what was there first."""
    backup = os.path.join(ROOT, "target", "assets-before")
    manifest = os.path.join(ASSETS, "manifest.txt")
    if not os.path.exists(backup):
        os.makedirs(backup)
        shutil.copy2(manifest, backup)
        shutil.copytree(os.path.join(ASSETS, "Sauvegardes"), os.path.join(backup, "Sauvegardes"))
    run(sys.executable, "-I", "tools/scenarios.py", "assets")
    # (it writes Windows' line ends)
    text = read(manifest)
    if "\r" in text:
        write(manifest, text.replace("\r\n", "\n"))


def artworks():
    from PIL import Image

    folder = os.path.join(ASSETS, "Images", "Chargement")
    os.makedirs(os.path.join(DIST, "art"), exist_ok=True)
    arts = []
    for name in sorted(os.listdir(folder)):
        if not name.lower().endswith(".png"):
            continue
        webp = os.path.join(DIST, "art", name[:-4] + ".webp")
        Image.open(os.path.join(folder, name)).save(webp, quality=82, method=6, alpha_quality=100)
        arts.append(["FR", f"art/{urllib.parse.quote(name[:-4])}.webp?v={digest(webp)}"])
    return arts


def build():
    run("cargo", "build", "--release", "-p", "client", "--target", "wasm32-unknown-unknown")
    os.makedirs(DIST, exist_ok=True)
    shutil.copy2(os.path.join(ROOT, "target", "wasm32-unknown-unknown", "release", "client.wasm"), DIST)
    for name in ("favicon.ico", "qrcode.js"):
        shutil.copy2(os.path.join(ROOT, "web", name), DIST)
    write(os.path.join(DIST, "mq_js_bundle.js"), loader())
    link = os.path.join(DIST, "assets")
    if not os.path.exists(link):
        # A junction: a symbolic link needs administrator rights.
        import _winapi

        _winapi.CreateJunction(ASSETS, link)
    scenarios()
    with open(os.path.join(DIST, "races.json"), "wb") as f:
        run("cargo", "run", "--release", "-q", "-p", "sim", "--example", "races", "assets", stdout=f)
    with open(os.path.join(DIST, "races.json"), encoding="utf-8") as f:
        json.load(f)
    run(sys.executable, "bundle.py", "assets", "dist")

    page = read(os.path.join(ROOT, "web", "index.html"))
    page = replace(page, 'const build = "dev";', f'const build = "{digest(os.path.join(DIST, "client.wasm"))}";')
    for name in ("client.wasm", "mq_js_bundle.js", "qrcode.js", "races.json", "bundles.json"):
        page = replace(page, f'"{name}"', f'"{name}?v={digest(os.path.join(DIST, name))}"')
    arts = json.dumps(artworks(), separators=(",", ":"))
    page = replace(page, "const arts = [/* build-web.sh */];", f"const arts = {arts};")
    write(os.path.join(DIST, "index.html"), page)
    print("dist/ ready")


def browser():
    for name in ("msedge.exe", "chrome.exe", "brave.exe"):
        for hive in (winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE):
            try:
                path = winreg.QueryValue(hive, rf"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{name}").strip('"')
            except OSError:
                continue
            if os.path.exists(path):
                return path
    sys.exit("play: Edge, Chrome or Brave not found")


class Handler(http.server.SimpleHTTPRequestHandler):
    """serve.py's caching headers."""

    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript"}

    def end_headers(self):
        versioned = "v=" in self.path.partition("?")[2]
        self.send_header("Cache-Control", "public, max-age=31536000, immutable" if versioned else "no-cache")
        super().end_headers()

    def log_message(self, *args):
        pass


class Server(http.server.ThreadingHTTPServer):
    # On Windows, reusing the address would let two servers share the port.
    allow_reuse_address = False


def play():
    if not os.path.exists(os.path.join(DIST, "index.html")):
        build()
    try:
        server = Server(("127.0.0.1", PORT), functools.partial(Handler, directory=DIST))
    except OSError:
        sys.exit(f"play: port {PORT} is taken; is the game already open?")
    threading.Thread(target=server.serve_forever, daemon=True).start()
    # A profile of its own: a process that lasts as long as the window, and its own saves.
    subprocess.run([
        browser(),
        f"--app=http://127.0.0.1:{PORT}/",
        f"--user-data-dir={PROFILE}",
        "--start-maximized",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-background-mode",
        "--autoplay-policy=no-user-gesture-required",
    ])
    server.shutdown()


if __name__ == "__main__":
    commands = {"build": build, "play": play}
    if len(sys.argv) != 2 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    commands[sys.argv[1]]()

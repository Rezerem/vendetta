"""The browser version in a window of its own, on Windows: what build-web.sh does, without a
Unix shell, ImageMagick or the Noto fonts, then a local server and a browser window without
tabs or address bar.

    python tools/windows.py build     compile the game and fill dist/
    python tools/windows.py play      open the game; closing its window stops the server,
                                      and that of online games if the page started it

Needs Rust with the wasm32-unknown-unknown target, Python with Pillow, and Edge, Chrome or
Brave. The translations are not rebuilt (tools/translate.py, banner_text.py, loading_text.py):
the assets' own are used, and the loading screens are the French ones.
"""
import functools
import hashlib
import http.server
import ipaddress
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import threading
import urllib.parse
import winreg

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS, DIST = os.path.join(ROOT, "assets"), os.path.join(ROOT, "dist")
# Fixed: the browser keeps characters and saved games by address.
PORT = 8000
# The server of online games is open to the local network, and serves the page to the others'
# browsers. Its port is the one chosen in the page, else this one, always the same if it can (another
# one is taken if it is not free).
GAME_HOST, GAME_PORT = "0.0.0.0", 8766
# Ports the browsers refuse to open, among those that can be chosen (1024 and up).
BLOCKED_PORTS = {1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, *range(6665, 6670), 6679, 6697, 10080}
SERVER = os.path.join(ROOT, "target", "release", "server.exe")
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
    text = replace(text, 'case"Backquote":return 96', 'case"Backquote":return 313')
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
    run("cargo", "build", "--release", "-p", "server")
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
    run(sys.executable, "-I", "tools/translate.py", "mods", "assets")
    run("cargo", "run", "--release", "-q", "-p", "assetconv", "--", "mods", "assets")
    # (one of each for every choice of mods)
    data = run("cargo", "run", "--release", "-q", "-p", "sim", "--example", "races", "assets", "dist", stdout=subprocess.PIPE)
    data = {name: digest(os.path.join(DIST, name)) for name in data.stdout.decode().split()}
    for name in data:
        with open(os.path.join(DIST, name), encoding="utf-8") as f:
            json.load(f)
    run(sys.executable, "bundle.py", "assets", "dist")

    page = read(os.path.join(ROOT, "web", "index.html"))
    page = replace(page, 'const build = "dev";', f'const build = "{digest(os.path.join(DIST, "client.wasm"))}";')
    for name in ("client.wasm", "mq_js_bundle.js", "qrcode.js", "bundles.json"):
        page = replace(page, f'"{name}"', f'"{name}?v={digest(os.path.join(DIST, name))}"')
    page = replace(page, "const dataVersions = {/* build-web.sh */};", f"const dataVersions = {json.dumps(data)};")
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


def lan_address():
    """This computer's address on the local network, if it has one."""
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        try:
            # (tells the network interface it would go through; sends nothing)
            s.connect(("192.0.2.1", 9))
            routed = [s.getsockname()[0]]
        except OSError:
            routed = []
    try:
        others = socket.gethostbyname_ex(socket.gethostname())[2]
    except OSError:
        others = []
    local = [ipaddress.ip_network(n) for n in ("192.168.0.0/16", "10.0.0.0/8", "172.16.0.0/12")]
    return next((a for a in routed + others if any(ipaddress.ip_address(a) in n for n in local)), None)


class PortTaken(OSError):
    """The port chosen for the server of online games cannot be used."""


def port_free(port):
    """Whether no program listens on `port` of this computer's own address: Windows would let the
    server open it all the same, but the page would reach that program instead (its own server,
    for PORT)."""
    with socket.socket() as s:
        try:
            s.bind(("127.0.0.1", port))
        except OSError:
            return False
    return True


class GameServer:
    """The server of online games (server/), started when the page asks for it."""

    def __init__(self):
        self.lock = threading.Lock()
        self.process = self.port = None

    def status(self):
        running = self.process is not None and self.process.poll() is None
        return {"running": running, "port": self.port if running else None, "address": lan_address() if running else None}

    def start(self, chosen=None):
        """Starts it on the port `chosen`, and no other; without one, on the usual one or a free one."""
        with self.lock:
            if self.status()["running"]:
                return
            if chosen in BLOCKED_PORTS:
                raise PortTaken(f"browsers refuse port {chosen}")
            with socket.socket() as s:
                s.bind((GAME_HOST, 0))
                free = s.getsockname()[1]
            for port in (chosen,) if chosen else (GAME_PORT, free):
                if not port_free(port):
                    continue
                process = subprocess.Popen([SERVER, str(port), DIST, GAME_HOST], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)
                # it says so once it listens (nothing: it could not)
                if process.stdout.readline():
                    self.process, self.port = process, port
                    return
                process.wait()
                process.stdout.close()
            if chosen:
                raise PortTaken(f"port {chosen} is taken")
            raise OSError("the server stopped at once")

    def stop(self):
        with self.lock:
            if self.process:
                self.process.kill()
                self.process.wait()
                self.process.stdout.close()
                self.process = None


game_server = GameServer()


class Handler(http.server.SimpleHTTPRequestHandler):
    """serve.py's caching headers, and the page's hold on the server of online games: GET
    /game-server tells whether it runs, POST /game-server/start (?port=N to choose its port) and
    /stop."""

    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript"}

    def end_headers(self):
        versioned = "v=" in self.path.partition("?")[2]
        self.send_header("Cache-Control", "public, max-age=31536000, immutable" if versioned else "no-cache")
        super().end_headers()

    def ours(self):
        """Whether the request is from the game's page: no other site may name this address, nor
        send this header here."""
        host = self.headers.get("Host", "").rpartition(":")[0]
        return host in ("127.0.0.1", "localhost") and self.headers.get("X-Vendetta") == "1"

    def answer(self, code, content):
        body = json.dumps(content).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path != "/game-server":
            return super().do_GET()
        self.answer(200, game_server.status()) if self.ours() else self.send_error(403)

    def do_POST(self):
        path, _, query = self.path.partition("?")
        action = {"/game-server/start": game_server.start, "/game-server/stop": game_server.stop}.get(path)
        if not action or not self.ours():
            return self.send_error(403 if action else 404)
        options = {}
        port = urllib.parse.parse_qs(query).get("port")
        if port and path == "/game-server/start":
            if not re.fullmatch("[0-9]{4,5}", port[0]) or not 1024 <= int(port[0]) <= 65535:
                return self.send_error(400)
            options["chosen"] = int(port[0])
        try:
            action(**options)
        except PortTaken as e:
            print(f"game server: {e}", file=sys.stderr)
            return self.answer(409, {**game_server.status(), "taken": True})
        except OSError as e:
            print(f"game server: {e}", file=sys.stderr)
            return self.answer(500, game_server.status())
        self.answer(200, game_server.status())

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
    command = [
        browser(),
        f"--app=http://127.0.0.1:{PORT}/",
        f"--user-data-dir={PROFILE}",
        "--start-maximized",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-background-mode",
        "--autoplay-policy=no-user-gesture-required",
    ]
    try:
        subprocess.run(command)
    finally:
        game_server.stop()
        server.shutdown()


if __name__ == "__main__":
    commands = {"build": build, "play": play}
    if len(sys.argv) != 2 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    commands[sys.argv[1]]()

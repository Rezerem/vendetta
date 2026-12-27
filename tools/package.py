"""The game as two files, without a browser: release/Vendetta.exe (or Vendetta on Linux) and
release/Vendetta.zip, the assets, whose .ini files can be edited in place.

    python tools/package.py

Needs Rust, and the assets already converted (assets/).
"""
import os
import shutil
import subprocess
import sys
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS, OUT = os.path.join(ROOT, "assets"), os.path.join(ROOT, "release")
# Compressed already.
STORED = (".png", ".ogg", ".gif", ".otf")


def main():
    subprocess.run(["cargo", "build", "--release", "-p", "client"], cwd=ROOT, check=True)
    os.makedirs(OUT, exist_ok=True)
    suffix = ".exe" if sys.platform == "win32" else ""
    shutil.copy2(os.path.join(ROOT, "target", "release", "client" + suffix), os.path.join(OUT, "Vendetta" + suffix))
    with open(os.path.join(ASSETS, "manifest.txt"), encoding="utf-8") as f:
        names = ["manifest.txt"] + [line.split("\t")[0] for line in f if line.strip()]
    path = os.path.join(OUT, "Vendetta.zip")
    # (written aside: a failure leaves the previous one whole)
    with zipfile.ZipFile(path + ".tmp", "w") as z:
        for name in names:
            method = zipfile.ZIP_STORED if name.lower().endswith(STORED) else zipfile.ZIP_DEFLATED
            z.write(os.path.join(ASSETS, *name.split("/")), name, method)
    os.replace(path + ".tmp", path)
    for name in sorted(os.listdir(OUT)):
        print(f"release/{name}: {os.path.getsize(os.path.join(OUT, name)) / 1e6:.1f} MB")


if __name__ == "__main__":
    main()

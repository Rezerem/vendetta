#!/usr/bin/env python3
"""Takes in the scenarios and campaigns of `ASSETS/Sauvegardes/` when their files were copied
there from an installed game after `assetconv` ran: re-encodes the ones still in Latin-1 to
UTF-8 and lists them in `ASSETS/manifest.txt`, without which the game does not see them.

    python3 -I tools/scenarios.py ASSETS

Does nothing to files already converted.
"""

import os
import sys


def fnv1a(data):
    h = 0xCBF29CE484222325
    for b in data:
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def main(assets):
    manifest = os.path.join(assets, "manifest.txt")
    with open(manifest, encoding="utf-8") as f:
        before = f.read()
    lines = {l.split("\t")[0]: l for l in before.split("\n") if l.strip()}
    for folder, _, names in os.walk(os.path.join(assets, "Sauvegardes")):
        for name in names:
            if not name.lower().endswith((".snr", ".txt")):
                continue
            path = os.path.join(folder, name)
            with open(path, "rb") as f:
                data = f.read()
            try:
                data.decode("utf-8")
            except UnicodeDecodeError:
                # (as assetconv: the bytes cp1252 leaves undefined are control characters)
                text = "".join(bytes([b]).decode("cp1252", "ignore") or chr(b) for b in data)
                data = text.encode("utf-8")
                with open(path, "wb") as f:
                    f.write(data)
            rel = os.path.relpath(path, assets).replace(os.sep, "/")
            lines[rel] = f"{rel}\t{len(data)}\t{fnv1a(data):016x}"
    after = "\n".join(sorted(lines.values())) + "\n"
    if after != before:
        with open(manifest, "w", encoding="utf-8") as f:
            f.write(after)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])

#!/usr/bin/env python3
"""Scrie site/latest.json din ultima lansare publică (rulați după fiecare lansare, apoi `python3 site/build.py`)."""
import json, pathlib, re, subprocess
# alpha-urile sunt „prerelease”, iar /releases/latest nu le numără: luăm cea mai nouă lansare publică din listă
ver = lambda r: tuple(int(x) for x in re.findall(r"\d+", r["tag_name"]))
j = max((r for r in json.loads(subprocess.check_output(["gh", "api", "repos/chiuta/PELICULA/releases"])) if not r["draft"]), key=ver)
rules = {
    "linux-appimage": r"\.AppImage$", "linux-targz": r"linux.*\.tar\.gz$", "windows-zip": r"^PELICULA-v.*windows.*\.zip$",
    "windows-portable": r"^PELICULAPortable.*\.zip$", "macos-dmg": r"\.dmg$", "android-apk": r"\.apk$",
}
out = {}
for k, rx in rules.items():
    for a in j["assets"]:
        if re.search(rx, a["name"], re.I):
            out[k] = {"name": a["name"], "url": a["browser_download_url"], "size": a["size"]}
            break
pathlib.Path(__file__).with_name("latest.json").write_text(json.dumps({"tag": j["tag_name"], "assets": out}, indent=1) + "\n")
print(j["tag_name"], sorted(out))

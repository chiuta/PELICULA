#!/usr/bin/env python3
"""Generează șirurile Android (res/values*/strings.xml) și iOS (*.lproj/Localizable.strings)
din cataloagele comune: ../crates/pelicula-core/i18n/<cod>.tsv + i18n/<cod>.tsv (chei mobile).
Limba de rezervă este engleza (Android `values/`), restul sunt completate din ro apoi en."""
import re, sys, pathlib
HERE = pathlib.Path(__file__).resolve().parent
CORE = HERE.parent / "crates/pelicula-core/i18n"
CODES = "ro en fr it es pt de hu uk rmy tr crh ru sr sk bg hr el yi cs pl hy rue sq mk eo la".split()
# Folderele de resurse Android: cod de 2 litere → values-xx; altfel BCP-47 `b+cod`.
ANDROID = {c: (f"values-{c}" if len(c) == 2 and c != "yi" else f"values-b+{c}") for c in CODES}
ANDROID["en"] = "values"
# Cheile din nucleu care au sens pe mobil (restul sunt doar pentru desktop).
KEEP = """tab_record tab_capture tab_library tab_settings tab_about start stop pause resume cancel recording paused ready saved
shot_now shot_delay no_image search open share delete confirm_delete empty_library language fps quality q_low q_medium q_high
countdown max_duration mic off about_text save_settings low_disk mode mode_screen mode_audio folder copy_link link_copied
default_dev t_arrow t_line t_rect t_ellipse t_highlight t_blur t_pen t_text undo redo clear save color thickness update_check""".split()

def load(p):
    d = {}
    if p.exists():
        for line in p.read_text(encoding="utf-8").splitlines():
            if "\t" in line:
                k, v = line.split("\t", 1)
                d[k] = v.replace("\\n", "\n")
    return d

def cat(code):
    d = load(CORE / f"{code}.tsv")
    d.update(load(HERE / f"i18n/{code}.tsv"))
    return d

def xml(s):
    s = s.replace("\\", "\\\\").replace("'", "\\'").replace('"', '\\"').replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    s = s.replace("\n", "\\n")
    if s.startswith(("@", "?")): s = "\\" + s
    return s

def ios(s):
    return s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")

def main():
    base = {}
    for c in ("ro", "en"):
        base.update({k: v for k, v in cat(c).items()})
    keys = [k for k in KEEP + [k for k in load(HERE / "i18n/ro.tsv")] if k in base]
    seen = []; [seen.append(k) for k in keys if k not in seen]; keys = seen
    en = cat("en")
    res = HERE / "android/app/src/main/res"
    xcode = HERE / "ios/Sources/Resources"
    for c in CODES:
        d = cat(c)
        miss = [k for k in keys if k not in d]
        if miss and c not in ("ro", "en"):
            print(f"{c}: lipsesc {len(miss)} chei (se folosește engleza): {miss[:4]}", file=sys.stderr)
        get = lambda k: d.get(k) or en.get(k) or base[k]
        out = res / ANDROID[c]; out.mkdir(parents=True, exist_ok=True)
        lines = ['<?xml version="1.0" encoding="utf-8"?>', "<resources>"]
        for k in keys:
            lines.append(f'    <string name="{k}">{xml(get(k))}</string>')
        lines.append("</resources>")
        (out / "strings.xml").write_text("\n".join(lines) + "\n", encoding="utf-8")
        lp = xcode / f"{c}.lproj"; lp.mkdir(parents=True, exist_ok=True)
        (lp / "Localizable.strings").write_text("".join(f'"{k}" = "{ios(get(k))}";\n' for k in keys), encoding="utf-8")
    # lista limbilor pentru limba pe aplicație (Android 13+) și pentru selector
    (res / "xml").mkdir(parents=True, exist_ok=True)
    tags = ["ro", "en"] + [c for c in CODES if c not in ("ro", "en")]
    (res / "xml/locales_config.xml").write_text('<?xml version="1.0" encoding="utf-8"?>\n<locale-config xmlns:android="http://schemas.android.com/apk/res/android">\n' + "".join(f'    <locale android:name="{t}"/>\n' for t in tags) + "</locale-config>\n", encoding="utf-8")
    names = {"ro":"Română","en":"English","fr":"Français","it":"Italiano","es":"Español","pt":"Português","de":"Deutsch","hu":"Magyar","uk":"Українська","rmy":"Romani (vlax)","tr":"Türkçe","crh":"Qırımtatarca","ru":"Русский","sr":"Српски","sk":"Slovenčina","bg":"Български","hr":"Hrvatski","el":"Ελληνικά","yi":"ייִדיש","cs":"Čeština","pl":"Polski","hy":"Հայերեն","rue":"Русиньскый","sq":"Shqip","mk":"Македонски","eo":"Esperanto","la":"Latina"}
    (HERE / "android/app/src/main/assets").mkdir(parents=True, exist_ok=True)
    (HERE / "android/app/src/main/assets/languages.tsv").write_text("".join(f"{c}\t{names[c]}\n" for c in CODES), encoding="utf-8")
    (xcode / "languages.tsv").write_text("".join(f"{c}\t{names[c]}\n" for c in CODES), encoding="utf-8")
    print(f"{len(keys)} chei × {len(CODES)} limbi")
main()

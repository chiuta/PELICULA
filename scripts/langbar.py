#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Umple bara de limbi din fiecare README.<cod>.md între <!-- langbar --> și <!-- /langbar -->."""
import pathlib, re, json
R = pathlib.Path(__file__).resolve().parent.parent
src = (R / "crates/pelicula-core/src/i18n.rs").read_text(encoding="utf8")
langs = re.findall(r'\("([a-z]{2,3})", "([^"]+)"\),', src.split("pub const LANGS")[1].split("];")[0])
def fname(c): return "README.md" if c == "ro" else f"README.{c}.md"
for cur, _ in langs:
    p = R / fname(cur)
    if not p.exists():
        continue
    bar = " · ".join(n if c == cur else f"[{n}]({fname(c)})" for c, n in langs if (R / fname(c)).exists())
    t = p.read_text(encoding="utf8")
    t2 = re.sub(r"<!-- langbar -->.*?<!-- /langbar -->", f"<!-- langbar -->\n{bar}\n<!-- /langbar -->", t, flags=re.S)
    if t2 != t:
        p.write_text(t2, encoding="utf8")

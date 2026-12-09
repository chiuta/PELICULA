#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Construiește pagina de prezentare: site/index.html și site/<cod>/index.html pentru fiecare limbă.
Textele vin din site/i18n/<cod>.json; ordinea limbilor este cea din crates/pelicula-core/src/i18n.rs."""
import json, hashlib, base64, re, pathlib, html, sys

ROOT = pathlib.Path(__file__).resolve().parent
SRC = (ROOT.parent / "crates/pelicula-core/src/i18n.rs").read_text(encoding="utf8")
CODES = re.findall(r'\("([a-z]{2,3})", "[^"]+"\),', SRC.split("pub const LANGS")[1].split("];")[0])
RTL = {"yi"}
REPO = "https://github.com/chiuta/PELICULA"
FEATURES = ["record", "share", "privacy", "annotate", "scenes", "highlight", "edit", "native"]

data = {}
for c in CODES:
    p = ROOT / "i18n" / f"{c}.json"
    if p.exists():
        data[c] = json.loads(p.read_text(encoding="utf8"))
missing = [c for c in CODES if c not in data]
if missing:
    print("lipsesc limbile:", ", ".join(missing), file=sys.stderr)
    if "--strict" in sys.argv:
        sys.exit(1)
CODES = [c for c in CODES if c in data]
keys = set(data["en"])
for c, d in data.items():
    if set(d) != keys:
        sys.exit(f"{c}: chei diferite de en")

CSS = """
:root{color-scheme:light dark;--bg:#fff;--fg:#14181f;--mut:#566070;--card:#f3f5f8;--line:#d5dae2;--acc:#0b5fd0;--accfg:#fff}
@media (prefers-color-scheme:dark){:root{--bg:#10141a;--fg:#e8ebf0;--mut:#a3adbb;--card:#1a2029;--line:#2c3542;--acc:#7ab2ff;--accfg:#08111f}}
*{box-sizing:border-box}html{scroll-behavior:smooth}
body{margin:0;background:var(--bg);color:var(--fg);font:16px/1.6 system-ui,-apple-system,"Segoe UI",Roboto,"Noto Sans",Arial,sans-serif}
a{color:var(--acc)}a:focus-visible,button:focus-visible,select:focus-visible{outline:3px solid var(--acc);outline-offset:2px}
header,main,footer{max-width:62rem;margin:0 auto;padding:0 1.25rem}
nav{display:flex;flex-wrap:wrap;gap:.75rem 1.25rem;align-items:center;padding:1rem 0;border-bottom:1px solid var(--line)}
nav .brand{font-weight:700;letter-spacing:.04em;margin-inline-end:auto}
nav a{text-decoration:none}nav label{display:flex;gap:.5rem;align-items:center;color:var(--mut)}
select{font:inherit;background:var(--card);color:var(--fg);border:1px solid var(--line);border-radius:.4rem;padding:.3rem .5rem}
.hero{padding:3.5rem 0 2rem}.hero h1{font-size:clamp(1.9rem,5vw,3rem);line-height:1.15;margin:0 0 1rem}
.hero p{font-size:1.15rem;color:var(--mut);max-width:44rem}
.btn{display:inline-block;margin:.5rem .75rem .5rem 0;padding:.7rem 1.2rem;border-radius:.5rem;text-decoration:none;font-weight:600;border:2px solid var(--acc)}
.btn.p{background:var(--acc);color:var(--accfg)}
.status{margin:1.5rem 0;padding:.9rem 1.1rem;border-inline-start:4px solid var(--acc);background:var(--card);border-radius:.3rem}
h2{margin:2.5rem 0 1rem;font-size:1.6rem}
.grid{display:grid;gap:1rem;grid-template-columns:repeat(auto-fit,minmax(15rem,1fr))}
.card{background:var(--card);border:1px solid var(--line);border-radius:.6rem;padding:1rem 1.1rem}
.card h3{margin:.1rem 0 .4rem;font-size:1.05rem}.card p{margin:0;color:var(--mut)}
pre{background:var(--card);border:1px solid var(--line);border-radius:.5rem;padding:1rem;overflow:auto;direction:ltr;text-align:left}
code{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:.92rem}
footer{padding:2rem 1.25rem 3rem;color:var(--mut);border-top:1px solid var(--line);margin-top:3rem}
.langs{display:flex;flex-wrap:wrap;gap:.4rem .9rem;list-style:none;padding:0;margin:.5rem 0 1rem}
@media (prefers-reduced-motion:reduce){html{scroll-behavior:auto}}
"""

JS = """
(function(){
var D=JSON.parse(document.getElementById('d').textContent),C=Object.keys(D),RTL=["yi"];
function set(c,push){
  var d=D[c];if(!d)return;
  document.documentElement.lang=c;document.documentElement.dir=RTL.indexOf(c)>-1?'rtl':'ltr';
  document.querySelectorAll('[data-i]').forEach(function(e){var v=d[e.getAttribute('data-i')];if(v!==undefined)e.textContent=v;});
  document.title=d.meta_title;document.querySelector('meta[name=description]').setAttribute('content',d.meta_desc);
  document.getElementById('sel').value=c;
  try{localStorage.setItem('pelicula-lang',c)}catch(e){}
  if(push){try{history.replaceState(null,'','?lang='+c)}catch(e){}}
}
var sel=document.getElementById('sel');
sel.addEventListener('change',function(){set(sel.value,true)});
var q=(location.search.match(/[?&]lang=([a-z]{2,3})/)||[])[1],st=null;
try{st=localStorage.getItem('pelicula-lang')}catch(e){}
var nav=(navigator.languages||[navigator.language||'']).map(function(l){return l.toLowerCase().split('-')[0]}).filter(function(l){return C.indexOf(l)>-1})[0];
var start=q&&D[q]?q:(document.documentElement.getAttribute('data-fixed')==='1'?document.documentElement.lang:(st&&D[st]?st:(nav||document.documentElement.lang)));
if(start!==document.documentElement.lang)set(start,false);
})();
"""

def render(code, fixed):
    d = data[code]
    t = lambda k: html.escape(d[k])
    cards = "\n".join(
        f'<div class="card"><h3 data-i="f_{f}_t">{t(f"f_{f}_t")}</h3><p data-i="f_{f}_d">{t(f"f_{f}_d")}</p></div>'
        for f in FEATURES
    )
    options = "\n".join(
        f'<option value="{c}"{" selected" if c == code else ""}>{html.escape(data[c]["lang_name"])}</option>' for c in CODES
    )
    links = "\n".join(
        f'<li><a href="../{c}/" hreflang="{c}" lang="{c}">{html.escape(data[c]["lang_name"])}</a></li>' for c in CODES
    )
    blob = json.dumps(data, ensure_ascii=False, separators=(",", ":")).replace("</", "<\\/")
    sh = lambda s: "sha256-" + base64.b64encode(hashlib.sha256(s.encode()).digest()).decode()
    csp = f"default-src 'none'; style-src '{sh(CSS)}'; script-src '{sh(JS)}' '{sh(blob)}'; img-src data:; base-uri 'none'; form-action 'none'"
    dir_ = "rtl" if code in RTL else "ltr"
    return f"""<!doctype html>
<html lang="{code}" dir="{dir_}"{' data-fixed="1"' if fixed else ''}>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="{csp}">
<title>{t("meta_title")}</title>
<meta name="description" content="{t("meta_desc")}">
<style>{CSS}</style>
</head>
<body>
<header>
<nav aria-label="PELICULA">
<span class="brand">PELICULA</span>
<a href="#features" data-i="nav_features">{t("nav_features")}</a>
<a href="#honest" data-i="nav_honest">{t("nav_honest")}</a>
<a href="#install" data-i="nav_install">{t("nav_install")}</a>
<label><span data-i="nav_lang">{t("nav_lang")}</span><select id="sel">{options}</select></label>
</nav>
<section class="hero">
<h1 data-i="tagline">{t("tagline")}</h1>
<p data-i="hero_sub">{t("hero_sub")}</p>
<a class="btn p" href="{REPO}" data-i="cta_source">{t("cta_source")}</a>
<a class="btn" href="#install" data-i="cta_install">{t("cta_install")}</a>
<div class="status" role="note" data-i="status">{t("status")}</div>
</section>
</header>
<main>
<section id="features"><h2 data-i="sec_features">{t("sec_features")}</h2>
<div class="grid">
{cards}
</div></section>
<section id="honest"><h2 data-i="sec_honest">{t("sec_honest")}</h2><p data-i="honest_d">{t("honest_d")}</p></section>
<section id="install"><h2 data-i="sec_install">{t("sec_install")}</h2>
<pre><code>git clone https://github.com/chiuta/PELICULA &amp;&amp; cd PELICULA
cargo build --release
pelicula doctor
pelicula record --share</code></pre>
<p data-i="install_note">{t("install_note")}</p></section>
<section><h2 data-i="sec_cleanroom">{t("sec_cleanroom")}</h2><p data-i="cleanroom_d">{t("cleanroom_d")}</p></section>
<section><h2 data-i="sec_langs">{t("sec_langs")}</h2><p data-i="langs_d">{t("langs_d")}</p>
<ul class="langs">
{links}
</ul></section>
</main>
<footer><span data-i="footer">{t("footer")}</span></footer>
<script type="application/json" id="d">{blob}</script>
<script>{JS}</script>
</body>
</html>
"""

(ROOT / "index.html").write_text(render("en", False), encoding="utf8")
for c in CODES:
    (ROOT / c).mkdir(exist_ok=True)
    (ROOT / c / "index.html").write_text(render(c, True), encoding="utf8")
print("pagini:", len(CODES) + 1)

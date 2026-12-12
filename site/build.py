#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Construiește pagina de prezentare PELICULA: site/index.html și site/<cod>/index.html pentru fiecare limbă.

Textele vin din site/i18n/<cod>.json; ordinea limbilor este cea din crates/pelicula-core/src/i18n.rs.
Capturile de ecran (site/img/<cod>_record.webp și <cod>_settings.webp) sunt făcute cu interfața reală, în fiecare limbă.
Pagina nu încarcă nimic din exterior; politica de securitate (CSP) se leagă de hash-urile stilului și ale scripturilor.
Familia vizuală: paginile aplicațiilor Rust de pe chiuta.ro (fond de noapte, accent galben, titluri cu serife)."""
import json, hashlib, base64, re, pathlib, html, sys

ROOT = pathlib.Path(__file__).resolve().parent
SRC = (ROOT.parent / "crates/pelicula-core/src/i18n.rs").read_text(encoding="utf8")
CODES = re.findall(r'\("([a-z]{2,3})", "[^"]+"\),', SRC.split("pub const LANGS")[1].split("];")[0])
RTL = {"yi"}
REPO = "https://github.com/chiuta/PELICULA"
# Adresa publică a site-ului (site/CNAME) și codurile og:locale cunoscute; limbile fără cod (crh, rmy, rue) nu primesc og:locale.
BASE = "https://" + (ROOT / "CNAME").read_text(encoding="utf8").strip() + "/"
OG_LOCALE = {"ro": "ro_RO", "en": "en_US", "fr": "fr_FR", "it": "it_IT", "es": "es_ES", "pt": "pt_PT", "de": "de_DE", "hu": "hu_HU",
             "uk": "uk_UA", "ru": "ru_RU", "bg": "bg_BG", "sr": "sr_RS", "mk": "mk_MK", "pl": "pl_PL", "cs": "cs_CZ", "sk": "sk_SK",
             "hr": "hr_HR", "sq": "sq_AL", "el": "el_GR", "hy": "hy_AM", "tr": "tr_TR", "eo": "eo_EO", "la": "la_VA", "yi": "yi_DE"}
FEATURES2 = ["guide", "proof", "coach", "marker"]
FEATURES = ["record", "share", "privacy", "annotate", "scenes", "highlight", "edit", "native"]

ICONS = {
    "record": '<circle cx="24" cy="24" r="15"/><circle cx="24" cy="24" r="5" fill="currentColor"/>',
    "share": '<path d="M9 29v6a4 4 0 0 0 4 4h22a4 4 0 0 0 4-4v-6"/><path d="M24 31V8"/><path d="m15 17 9-9 9 9"/>',
    "privacy": '<rect x="9" y="21" width="30" height="20" rx="3"/><path d="M16 21v-5a8 8 0 0 1 16 0v5"/><path d="M24 29v5"/>',
    "annotate": '<path d="M8 40 40 8"/><path d="M27 8h13v13"/><rect x="8" y="26" width="14" height="14" rx="2"/>',
    "scenes": '<rect x="6" y="9" width="36" height="26" rx="3"/><circle cx="35" cy="28" r="6"/><path d="M14 17h12M14 23h8"/>',
    "highlight": '<path d="M17 10l4 26 5-8 8-1z"/><path d="M12 14a14 14 0 0 1 4-5M8 20a18 18 0 0 1 2-6"/>',
    "edit": '<path d="M6 34h36"/><path d="M14 24V12M34 36V22"/><path d="M24 34V16"/><circle cx="14" cy="28" r="3"/><circle cx="34" cy="28" r="3"/>',
    "guide": '<rect x="7" y="6" width="26" height="36" rx="3"/><path d="M13 15h14M13 22h14M13 29h8"/><path d="m30 33 4 4 8-9"/>',
    "proof": '<path d="M24 5 8 11v12c0 10 7 17 16 20 9-3 16-10 16-20V11z"/><circle cx="24" cy="23" r="5"/><path d="M24 28v6"/>',
    "marker": '<path d="m10 36 4-9 18-18 5 5-18 18z"/><path d="m28 13 5 5M8 41h32"/>',
    "coach": '<rect x="6" y="9" width="36" height="24" rx="3"/><path d="M18 41h12M24 33v8"/><path d="m16 21 5 5 11-10"/>',
    "native": '<path d="M24 5 41 14.5v19L24 43 7 33.5v-19z"/><path d="M24 24 41 14.5M24 24 7 14.5M24 24v19"/>',
}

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
        sys.exit(f"{c}: chei diferite de en: {sorted(set(d) ^ keys)}")

CSS = """
:root{--night:#07182a;--plate:#0f2a43;--plate2:#133250;--ink:#eaf3fb;--ink2:#a9c3da;--line:#24425f;--sun:#ffc933;--sun2:#ffd75c;--blue:#3987e5;--rec:#ff5a4d;
--paper:#eef3f8;--card:#fff;--pink:#0b2038;--pink2:#38506a;--pline:#bccddd;--focus:#0b3a66;
--serif:"Iowan Old Style","Palatino Linotype",Palatino,"Book Antiqua","Noto Serif",Georgia,serif;
--sans:system-ui,-apple-system,"Segoe UI",Roboto,"Helvetica Neue","Noto Sans",Arial,sans-serif;
--mono:ui-monospace,"Cascadia Mono","SF Mono",Consolas,"Liberation Mono",monospace}
@media(prefers-color-scheme:dark){:root{--paper:#0a1c30;--card:#0f2a43;--pink:#eaf3fb;--pink2:#bcd1e5;--pline:#2f5578;--focus:#ffc933}}
*,*::before,*::after{box-sizing:border-box}
html{scroll-behavior:smooth;-webkit-text-size-adjust:100%}
body{margin:0;background:var(--paper);color:var(--pink);font:1.0625rem/1.6 var(--sans)}
h1,h2,h3,p{margin:0}a{color:inherit}
:focus-visible{outline:3px solid var(--focus);outline-offset:3px;border-radius:3px}
.hero :focus-visible,.foot :focus-visible{outline-color:var(--sun)}
.sr{position:absolute;width:1px;height:1px;margin:-1px;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap}
.skip{position:absolute;inset-inline-start:.75rem;top:-4rem;z-index:50;background:var(--sun);color:#0b2038;padding:.6rem 1rem;border-radius:6px;font-weight:650;text-decoration:none}
.skip:focus{top:.75rem}
.wrap{width:min(78rem,100% - 2.5rem);margin-inline:auto}
.hero{position:relative;background:var(--night);color:var(--ink);overflow:hidden;isolation:isolate}
.hero::before{content:"";position:absolute;inset:0;z-index:-2;background-image:linear-gradient(var(--line) 1px,transparent 1px),linear-gradient(90deg,var(--line) 1px,transparent 1px),linear-gradient(rgba(36,66,95,.45) 1px,transparent 1px),linear-gradient(90deg,rgba(36,66,95,.45) 1px,transparent 1px);background-size:96px 96px,96px 96px,24px 24px,24px 24px;opacity:.55;-webkit-mask-image:radial-gradient(120% 90% at 70% 40%,#000 25%,transparent 78%);mask-image:radial-gradient(120% 90% at 70% 40%,#000 25%,transparent 78%)}
.hero::after{content:"";position:absolute;width:60rem;height:60rem;inset-inline-end:-18rem;top:-22rem;z-index:-1;border-radius:50%;background:radial-gradient(circle,rgba(255,201,51,.16),rgba(255,201,51,0) 62%)}
.top{display:flex;flex-wrap:wrap;gap:1rem 1.5rem;align-items:center;justify-content:space-between;padding:1.25rem 0}
.mark{display:flex;align-items:center;gap:.7rem;text-decoration:none;font:600 1.15rem/1 var(--serif);letter-spacing:.2em}
.mark svg{width:2rem;height:2rem}
.nav{display:flex;flex-wrap:wrap;gap:.4rem 1.2rem;align-items:center}
.nav a{color:var(--ink2);text-decoration:none;font-size:.95rem}.nav a:hover{color:var(--ink)}
.langs{display:flex;flex-wrap:wrap;gap:.3rem;margin:0;padding:0;list-style:none;max-width:42rem}
.langs a{display:inline-flex;align-items:center;justify-content:center;font:600 .78rem/1 var(--sans);letter-spacing:.04em;min-width:2.5rem;min-height:2.5rem;padding:.35rem .5rem;border-radius:999px;border:1px solid var(--line);color:var(--ink2);text-decoration:none;text-transform:uppercase}
.langs a:hover{border-color:var(--ink2);color:var(--ink)}
.langs a[aria-current="true"]{background:var(--sun);border-color:var(--sun);color:#0b2038}
.hero-grid{display:grid;gap:2.5rem;padding:1.5rem 0 4.5rem;align-items:center}
@media(min-width:64rem){.hero-grid{grid-template-columns:minmax(0,5fr) minmax(0,7fr);padding:2.5rem 0 6rem;gap:3.5rem}}
.title{font:600 clamp(2.9rem,10.5vw,4.9rem)/.95 var(--serif);letter-spacing:.08em;overflow-wrap:anywhere}
.tag{font:400 clamp(1.3rem,2.5vw,1.8rem)/1.3 var(--serif);margin-top:1.4rem;max-width:24ch;color:var(--ink)}
.sub{margin-top:1.1rem;max-width:40ch;color:var(--ink2)}
.cta{display:flex;flex-wrap:wrap;gap:.8rem;margin-top:2rem}
.btn{display:inline-flex;align-items:center;gap:.55rem;min-height:3rem;max-width:100%;padding:.7rem 1.3rem;border-radius:8px;font:650 1rem/1.2 var(--sans);text-decoration:none;border:1.5px solid transparent;cursor:pointer}
.dlbar{margin-top:1.6rem;padding:1rem;border:1px solid var(--line);border-radius:12px;background:rgba(7,24,42,.55);backdrop-filter:blur(4px)}
.dlbar h2{margin:0 0 .7rem;font:700 .8rem/1 var(--sans);letter-spacing:.14em;text-transform:uppercase;color:var(--sun)}
.dls{display:grid;grid-template-columns:repeat(auto-fit,minmax(6.6rem,1fr));gap:.6rem}
.dls a{display:flex;flex-direction:column;gap:.15rem;padding:.7rem .8rem;border-radius:10px;text-decoration:none;color:var(--ink);border:1.5px solid var(--ink2);background:rgba(234,243,251,.04);transition:transform .15s,border-color .15s,background .15s}
.dls a:hover,.dls a:focus-visible{transform:translateY(-2px);border-color:var(--sun);background:rgba(255,201,51,.1)}
.dls a:first-child{background:var(--sun);border-color:var(--sun);color:#0b2038}
.dls b{font:700 1.05rem/1.1 var(--sans);display:flex;align-items:center;gap:.45rem}.dls b svg{width:1.2rem;height:1.2rem;flex:none}
.dlnote{margin:.7rem 0 0;font:500 .85rem/1.3 var(--sans);color:var(--ink2)}.dlnote a{color:inherit}
.dls small{font:500 .78rem/1.2 var(--sans);opacity:.8}
.filmbox{max-width:68rem;margin:0 auto;border-radius:12px;overflow:hidden;border:1px solid var(--line);box-shadow:0 30px 80px -30px rgba(0,0,0,.6);background:#041320}
.filmbox video{display:block;width:100%;height:auto;aspect-ratio:16/9}
.btn svg{width:1.15rem;height:1.15rem;flex:none}
.btn-sun{background:var(--sun);color:#0b2038}.btn-sun:hover{background:var(--sun2)}
.btn-line{border-color:var(--ink2);color:var(--ink);background:transparent}.btn-line:hover{border-color:var(--ink);background:rgba(234,243,251,.08)}
.plate{background:linear-gradient(180deg,rgba(19,50,80,.86),rgba(15,42,67,.92));border:1px solid var(--line);border-radius:6px;box-shadow:0 30px 80px -30px rgba(0,0,0,.7),inset 0 0 0 5px rgba(7,24,42,.5),inset 0 0 0 6px var(--line);padding:1.2rem 1.2rem 1rem;direction:ltr}
.stage{display:block;width:100%;height:auto;border-radius:4px;background:#0a1c30}
.stage text{font-family:var(--sans)}
.stage .mono{font-family:var(--mono)}
.sc{opacity:0;transition:opacity .45s}.sc.on{opacity:1}
.recdot{fill:var(--rec)}
.dash{stroke-dasharray:8 6}
.steps{display:flex;flex-wrap:wrap;gap:.4rem;margin:.9rem 0 .2rem;padding:0;list-style:none}
.steps button{font:600 .875rem var(--sans);min-height:2.5rem;padding:.35rem .9rem;border-radius:999px;border:1px solid var(--line);background:transparent;color:var(--ink2);cursor:pointer;display:inline-flex;gap:.5rem;align-items:center}
.steps button b{display:grid;place-items:center;width:1.4rem;height:1.4rem;border-radius:50%;background:var(--line);color:var(--ink);font-size:.75rem}
.steps button[aria-current="true"]{border-color:var(--sun);color:var(--ink)}
.steps button[aria-current="true"] b{background:var(--sun);color:#0b2038}
.cap{margin-top:.6rem;min-height:3.2em;color:var(--ink);font-size:1rem;line-height:1.5}
.ctl{display:flex;align-items:center;gap:.9rem;margin-top:.5rem}
.ctl button{flex:none;width:2.7rem;height:2.7rem;border-radius:50%;border:1.5px solid var(--ink2);background:transparent;color:var(--ink);display:grid;place-items:center;cursor:pointer}
.ctl button:hover{border-color:var(--sun);color:var(--sun)}
.ctl svg{width:1.05rem;height:1.05rem}
.ctl input{flex:1;min-width:0;height:2.4rem;accent-color:var(--sun);background:transparent;cursor:pointer}
section{padding:5.5rem 0}
.h2{font:600 clamp(1.9rem,4.2vw,3rem)/1.1 var(--serif);max-width:22ch}
.lead{margin-top:1.1rem;max-width:58ch;color:var(--pink2);font-size:1.125rem}
.promises{display:grid;gap:0;margin-top:3rem;border-top:1px solid var(--pline)}
@media(min-width:56rem){.promises{grid-template-columns:repeat(3,1fr)}}
.promise{padding:2rem 0 .5rem}
@media(min-width:56rem){.promise{padding:2rem 2rem .5rem 0}.promise+.promise{padding-inline-start:2rem;border-inline-start:1px solid var(--pline)}}
.ico{width:2.6rem;height:2.6rem;fill:none;stroke:currentColor;stroke-width:2.4;stroke-linecap:round;stroke-linejoin:round;color:var(--pink)}
.promise h3{font:600 1.45rem/1.2 var(--serif);margin-top:1rem}
.promise p{margin-top:.6rem;color:var(--pink2)}
.grid{display:grid;gap:1rem;margin-top:2.6rem;grid-template-columns:repeat(auto-fit,minmax(16rem,1fr))}
.fc{background:var(--card);border:1px solid var(--pline);border-radius:10px;padding:1.3rem 1.3rem 1.2rem}
.fc .ico{width:2.2rem;height:2.2rem}
.fc h3{font:600 1.15rem/1.25 var(--serif);margin-top:.8rem}
.fc p{margin-top:.45rem;color:var(--pink2);font-size:.975rem}
.studio{background:var(--card);border-block:1px solid var(--pline)}
.studio-grid{display:grid;gap:3rem;align-items:center}.studio-grid>*{min-width:0}
@media(min-width:64rem){.studio-grid{grid-template-columns:minmax(0,4fr) minmax(0,8fr)}}
.tabs{display:flex;flex-wrap:wrap;gap:.4rem;margin:0 0 .9rem;padding:0;list-style:none}
.tabs button{font:600 .9375rem var(--sans);min-height:2.6rem;padding:.4rem 1.1rem;border-radius:8px;border:1px solid var(--pline);background:transparent;color:var(--pink);cursor:pointer}
.tabs button[aria-selected="true"]{background:var(--pink);color:var(--paper);border-color:var(--pink)}
.shotbox{border:1px solid var(--pline);border-radius:10px;overflow:hidden;box-shadow:0 30px 70px -35px rgba(5,20,40,.55);background:#1c1c1c;direction:ltr}
.bar{display:flex;align-items:center;gap:.4rem;padding:.55rem .8rem;background:#0f2a43;border-bottom:1px solid #24425f}
.bar i{width:.65rem;height:.65rem;border-radius:50%;background:#2f5578}
.bar code{margin-inline-start:.7rem;font:.8rem var(--mono);color:#a9c3da;background:#0a1c30;border-radius:5px;padding:.15rem .7rem}
.shotbox img{display:block;width:100%;height:auto}
.shotbox img[hidden]{display:none}
.code{margin-top:1.4rem;max-width:56rem}
.code h3{font:650 1rem var(--sans);margin-bottom:.5rem}
.pre{position:relative;background:#0a1c30;color:#eaf3fb;border-radius:8px;padding:1rem 4.8rem 1rem 1.1rem;font:.9rem/1.7 var(--mono);white-space:pre-wrap;overflow-wrap:anywhere;border:1px solid #24425f;direction:ltr;text-align:left}
.pre .p{color:#7db6f2;user-select:none}
.copy{position:absolute;right:.55rem;top:.55rem;min-height:2.3rem;padding:.2rem .8rem;border-radius:6px;border:1px solid #3d6486;background:#0f2a43;color:#eaf3fb;font:600 .8125rem var(--sans);cursor:pointer}
.copy:hover{border-color:var(--sun)}
.stats{display:grid;grid-template-columns:repeat(2,1fr);gap:2rem 1.5rem;margin-top:0;max-width:60rem}
@media(min-width:48rem){.stats{grid-template-columns:repeat(4,1fr)}}
.stat b{display:block;font:600 clamp(2.4rem,5vw,3.6rem)/1 var(--serif);font-variant-numeric:lining-nums tabular-nums}
.stat span{display:block;margin-top:.4rem;color:var(--pink2);font-size:.9375rem;max-width:18ch}
.ticks{list-style:none;margin:2rem 0 0;padding:0;display:grid;gap:.8rem;max-width:50rem}
.ticks li{position:relative;padding-inline-start:1.5rem;color:var(--pink2)}
.ticks li::before{content:"";position:absolute;inset-inline-start:0;top:.62em;width:.6rem;height:.6rem;border-radius:50%;background:var(--sun)}
.not{margin-top:2.6rem;padding:1.4rem 1.6rem;border-inline-start:4px solid var(--sun);background:var(--card);max-width:50rem}
.not p{color:var(--pink2)}.not p+p{margin-top:.8rem}
.langlist{display:flex;flex-wrap:wrap;gap:.4rem .9rem;list-style:none;padding:0;margin:1.6rem 0 0}
.langlist a{color:var(--pink2)}
.fine{font-size:.875rem;color:var(--pink2);margin-top:1.1rem;max-width:62ch}
.foot{background:var(--night);color:var(--ink2);padding:3.5rem 0 4rem}
.foot .wrap{display:grid;gap:2rem}
@media(min-width:56rem){.foot .wrap{grid-template-columns:1fr auto;align-items:end}}
.foot .mark{color:var(--ink)}
.foot ul{display:flex;flex-wrap:wrap;gap:.4rem 1.5rem;margin:0;padding:0;list-style:none}
.foot a{color:var(--ink);text-underline-offset:.2em}
.foot p{max-width:52ch;font-size:.9375rem;margin-top:.8rem}
@media(prefers-reduced-motion:no-preference){.blink{animation:bl 1.1s steps(2,jump-none) infinite}.ring{transform-box:fill-box;transform-origin:center;animation:rg 1.6s ease-out infinite}.march{animation:mr 1.2s linear infinite}}
@keyframes bl{50%{opacity:.15}}@keyframes rg{0%{transform:scale(.4);opacity:.9}100%{transform:scale(1.8);opacity:0}}@keyframes mr{to{stroke-dashoffset:-28}}
@media(prefers-reduced-motion:reduce){html{scroll-behavior:auto}.sc{transition:none}}
"""

def _load_latest():
    p = pathlib.Path(__file__).with_name("latest.json")
    if p.exists():
        return json.loads(p.read_text(encoding="utf-8"))
    return {"tag": "", "assets": {}}


LATEST = _load_latest()
LATEST_TAG = LATEST.get("tag", "")

ICO = {'linux': '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M12 3c-2.5 0-3 2.6-3 5 0 1.5-.8 2.5-1.8 4C6 13.7 5 15.5 5 17c0 1.7 1.2 2.5 3 2.5h8c1.8 0 3-.8 3-2.5 0-1.5-1-3.3-2.2-5C16.8 10.5 16 9.5 16 8c0-2.4-.5-5-4-5z"/></svg>', 'windows': '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M3 5.5 10.5 4.5v6.5H3zM11.5 4.4 21 3v8h-9.5zM3 12h7.5v6.5L3 17.5zM11.5 12H21v8l-9.5-1.4z"/></svg>', 'apple': '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M16.4 12.6c0-2.3 1.9-3.4 2-3.5-1.1-1.6-2.8-1.8-3.4-1.8-1.4-.2-2.8.8-3.5.8s-1.8-.8-3-.8c-1.5 0-2.9.9-3.7 2.3-1.6 2.8-.4 6.8 1.1 9 .8 1.1 1.7 2.3 2.8 2.2 1.1 0 1.5-.7 2.9-.7s1.7.7 2.9.7 2-1.100 2.7-2.200c.9-1.300 1.200-2.500 1.200-2.600-.100 0-2.900-1.100-2-3.400zM14.200 6c.6-.8 1-1.800.9-2.800-.9 0-2 .6-2.600 1.400-.6.7-1.100 1.700-.9 2.700 1 .1 2-.5 2.600-1.300z"/></svg>', 'android': '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M5 17V10a7 7 0 0 1 14 0v7zM8 4 6.500 2M16 4l1.500-2"/><circle cx="9.500" cy="11" r=".8" fill="currentColor"/><circle cx="14.500" cy="11" r=".8" fill="currentColor"/></svg>'}


def tile(key, icon, name, fmt):
    a = LATEST.get("assets", {}).get(key)
    href = a["url"] if a else REPO + "/releases"
    size = f" · {round(a['size'] / 1048576)} MiB" if a else ""
    return f'<a href="{href}"><b>{ICO[icon]}{name}</b><small>{fmt}{size}</small></a>'


def dl(key, label):
    """Buton de descărcare: fișierul exact din ultima lansare (site/latest.json), altfel pagina lansării."""
    a = LATEST.get("assets", {}).get(key)
    cls = "btn-sun" if key == "linux-appimage" else "btn-line"
    if a:
        return f'<a class="btn {cls}" href="{a["url"]}" title="{a["name"]} · {round(a["size"] / 1048576)} MiB">{label}</a>'
    return f'<a class="btn {cls}" href="{REPO}/releases">{label}</a>'


JS = """
(function(){
var D=JSON.parse(document.getElementById('d').textContent),C=Object.keys(D),RTL=["yi"],H=document.documentElement,PRE=H.getAttribute('data-pre')||'';
var reduce=window.matchMedia&&matchMedia('(prefers-reduced-motion: reduce)').matches;
var lang=H.lang,step=1,playing=!reduce,timer=null,tab='record';
function $(s,r){return (r||document).querySelector(s)}function $$(s,r){return [].slice.call((r||document).querySelectorAll(s))}
function shot(){var im=$('#shot');im.src=PRE+'img/'+lang+'_'+tab+'.webp';im.alt=D[lang]['shot_'+tab];im.setAttribute('height',tab==='record'?430:700)}
function show(n){
  step=n;
  $$('.sc').forEach(function(g){g.classList.toggle('on',+g.getAttribute('data-s')===n)});
  $$('.steps button').forEach(function(b){b.setAttribute('aria-current',+b.getAttribute('data-s')===n?'true':'false')});
  $('#cap').textContent=D[lang]['stage'+n];$('#scrub').value=n;
}
function tick(){clearInterval(timer);if(playing)timer=setInterval(function(){show(step%4+1)},4200);
  var b=$('#play');b.setAttribute('aria-label',D[lang][playing?'ctl_pause':'ctl_play']);b.innerHTML=playing?'<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 5h3.5v14H7zM13.5 5H17v14h-3.5z"/></svg>':'<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M8 5v14l11-7z"/></svg>'}
function set(c,push){
  var d=D[c];if(!d)return;lang=c;
  H.lang=c;H.dir=RTL.indexOf(c)>-1?'rtl':'ltr';
  $$('[data-i]').forEach(function(e){var v=d[e.getAttribute('data-i')];if(v!==undefined)e.textContent=v});
  $$('[data-al]').forEach(function(e){var v=d[e.getAttribute('data-al')];if(v!==undefined)e.setAttribute('aria-label',v)});
  $$('.langs a').forEach(function(a){a.setAttribute('aria-current',a.getAttribute('hreflang')===c?'true':'false')});
  document.title=d.meta_title;$('meta[name=description]').setAttribute('content',d.meta_desc);
  show(step);tick();shot();var fv=$('#film-v');if(fv){var fs=PRE+'film/'+c+'.mp4';if(fv.getAttribute('src')!==fs){fv.setAttribute('src',fs);fv.setAttribute('poster',PRE+'film/'+c+'.webp');fv.setAttribute('aria-label',d.film_h)}}
  try{localStorage.setItem('pelicula-lang',c)}catch(e){}
  if(push){try{history.replaceState(null,'','?lang='+c)}catch(e){}}
}
$$('.langs a').forEach(function(a){a.addEventListener('click',function(e){e.preventDefault();set(a.getAttribute('hreflang'),true)})});
$$('.steps button').forEach(function(b){b.addEventListener('click',function(){playing=false;show(+b.getAttribute('data-s'));tick()})});
$('#play').addEventListener('click',function(){playing=!playing;tick()});
$('#scrub').addEventListener('input',function(){playing=false;show(+this.value);tick()});
$$('.tabs button').forEach(function(b){b.addEventListener('click',function(){tab=b.getAttribute('data-t');$$('.tabs button').forEach(function(x){x.setAttribute('aria-selected',x===b?'true':'false')});shot()})});
$$('.copy').forEach(function(b){b.addEventListener('click',function(){
  var t=b.parentNode.textContent.replace(b.textContent,'').replace(/^\\s*\\$ /gm,'').trim();
  function ok(){var o=b.textContent;b.textContent=D[lang].copied;setTimeout(function(){b.textContent=D[lang].copy},1500)}
  try{navigator.clipboard.writeText(t).then(ok,function(){})}catch(e){}
})});
var q=(location.search.match(/[?&]lang=([a-z]{2,3})/)||[])[1],st=null;
try{st=localStorage.getItem('pelicula-lang')}catch(e){}
var nav=(navigator.languages||[navigator.language||'']).map(function(l){return l.toLowerCase().split('-')[0]}).filter(function(l){return C.indexOf(l)>-1})[0];
var start=q&&D[q]?q:(H.getAttribute('data-fixed')==='1'?lang:(st&&D[st]?st:(nav||lang)));
set(start,false);
})();
"""

MARK = ('<svg viewBox="0 0 64 64" aria-hidden="true" focusable="false"><circle cx="32" cy="32" r="22" fill="none" stroke="#eaf3fb" stroke-width="3.4"/>'
        '<circle cx="32" cy="18" r="4.6" fill="#ffc933"/><circle cx="44.5" cy="39" r="4.6" fill="#eaf3fb"/><circle cx="19.5" cy="39" r="4.6" fill="#eaf3fb"/>'
        '<circle cx="32" cy="32" r="3.4" fill="#ffc933"/></svg>')
GH = '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 .5a11.5 11.5 0 0 0-3.64 22.41c.58.1.79-.25.79-.56v-2c-3.2.7-3.88-1.37-3.88-1.37-.52-1.33-1.28-1.69-1.28-1.69-1.04-.71.08-.7.08-.7 1.15.08 1.76 1.19 1.76 1.19 1.03 1.76 2.7 1.25 3.36.96.1-.75.4-1.25.73-1.54-2.55-.29-5.24-1.28-5.24-5.69 0-1.26.45-2.28 1.19-3.09-.12-.29-.52-1.46.11-3.04 0 0 .97-.31 3.17 1.18a11 11 0 0 1 5.78 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.58.23 2.75.11 3.04.74.81 1.19 1.83 1.19 3.09 0 4.42-2.7 5.4-5.27 5.68.41.36.78 1.06.78 2.14v3.17c0 .31.21.67.8.56A11.5 11.5 0 0 0 12 .5z"/></svg>'

QR = "".join(
    f'<rect x="{x*7}" y="{y*7}" width="6" height="6"/>'
    for y, row in enumerate(["111111011", "100001010", "101101110", "101101001", "100001110", "111111011", "000000101", "110101111", "011010010"])
    for x, v in enumerate(row) if v == "1"
)

STAGE = f"""<svg class="stage" viewBox="0 0 640 336" role="img" aria-labelledby="plate-h" focusable="false">
<rect x="0" y="0" width="640" height="336" fill="#0a1c30"/>
<g id="desk">
 <rect x="24" y="22" width="592" height="296" rx="10" fill="#0f2a43" stroke="#24425f" stroke-width="2"/>
 <rect x="24" y="22" width="592" height="28" rx="10" fill="#133250"/>
 <circle cx="44" cy="36" r="5" fill="#2f5578"/><circle cx="62" cy="36" r="5" fill="#2f5578"/><circle cx="80" cy="36" r="5" fill="#2f5578"/>
 <rect x="48" y="70" width="210" height="14" rx="4" fill="#24425f"/><rect x="48" y="96" width="320" height="8" rx="3" fill="#1b3a57"/>
 <rect x="48" y="114" width="290" height="8" rx="3" fill="#1b3a57"/><rect x="48" y="132" width="340" height="8" rx="3" fill="#1b3a57"/>
 <rect x="48" y="170" width="250" height="110" rx="6" fill="#133250"/><path d="M60 262l32-40 26 28 20-18 40 30z" fill="#1f4a73"/><circle cx="262" cy="196" r="10" fill="#ffc933" opacity=".85"/>
 <rect x="330" y="170" width="260" height="110" rx="6" fill="#0a1c30" stroke="#24425f"/>
 <rect x="346" y="186" width="120" height="8" rx="3" fill="#2f5578"/><rect x="346" y="204" width="200" height="8" rx="3" fill="#24425f"/><rect x="346" y="222" width="160" height="8" rx="3" fill="#24425f"/>
</g>
<g class="sc" data-s="1">
 <rect class="dash march" x="40" y="60" width="360" height="236" rx="4" fill="none" stroke="#ffc933" stroke-width="2.4"/>
 <circle cx="520" cy="262" r="38" fill="#133250" stroke="#ffc933" stroke-width="3"/>
 <circle cx="520" cy="254" r="11" fill="#a9c3da"/><path d="M498 290c4-14 14-20 22-20s18 6 22 20z" fill="#a9c3da"/>
 <g><circle class="ring" cx="300" cy="150" r="22" fill="none" stroke="#ffc933" stroke-width="3"/><path d="M296 140l4 28 6-9 9-1z" fill="#eaf3fb" stroke="#07182a" stroke-width="1.5"/></g>
 <rect x="470" y="62" width="130" height="30" rx="15" fill="#07182a" stroke="#24425f"/>
 <circle class="recdot blink" cx="490" cy="77" r="6"/><text class="mono" x="506" y="82" font-size="14" fill="#eaf3fb">REC 00:07</text>
</g>
<g class="sc" data-s="2">
 <path d="M300 60l-0 0" />
 <path d="M72 252L232 156" stroke="#ffc933" stroke-width="5" stroke-linecap="round" fill="none"/>
 <path d="M232 156l-24 3m24-3l-9 22" stroke="#ffc933" stroke-width="5" stroke-linecap="round" fill="none"/>
 <rect x="346" y="204" width="200" height="22" rx="4" fill="#a9c3da"/><text class="mono" x="356" y="220" font-size="14" fill="#0a1c30">•••• •••• ••••</text>
 <rect x="326" y="166" width="268" height="118" rx="6" fill="none" stroke="#ffc933" stroke-width="3" stroke-dasharray="3 5"/>
 <circle cx="104" cy="106" r="15" fill="#ffc933"/><text x="104" y="112" font-size="17" font-weight="700" text-anchor="middle" fill="#0b2038">1</text>
 <g><circle class="ring" cx="420" cy="100" r="22" fill="none" stroke="#ffc933" stroke-width="3"/><rect x="396" y="86" width="96" height="30" rx="6" fill="#07182a" stroke="#ffc933"/><text class="mono" x="444" y="106" font-size="14" text-anchor="middle" fill="#ffc933">Ctrl+S</text></g>
</g>
<g class="sc" data-s="3">
 <rect x="24" y="22" width="592" height="296" rx="10" fill="#07182a" opacity=".82"/>
 <rect x="60" y="84" width="520" height="52" rx="26" fill="#0f2a43" stroke="#ffc933" stroke-width="2.4"/>
 <path d="M92 112v-8a8 8 0 0 1 16 0v8m-20 0h24v14H88z" transform="translate(0 -3)" fill="none" stroke="#ffc933" stroke-width="2.4" stroke-linejoin="round"/>
 <text class="mono" x="126" y="116" font-size="17" fill="#eaf3fb">https://my-pc:7878/v/9f3a…c1</text>
 <g font-size="14" font-weight="600">
  <rect x="60" y="160" width="132" height="32" rx="16" fill="none" stroke="#a9c3da"/><text x="126" y="181" text-anchor="middle" fill="#eaf3fb">••••••••</text>
  <rect x="204" y="160" width="96" height="32" rx="16" fill="none" stroke="#a9c3da"/><text x="252" y="181" text-anchor="middle" fill="#eaf3fb">48 h</text>
  <rect x="312" y="160" width="128" height="32" rx="16" fill="none" stroke="#a9c3da"/><text x="376" y="181" text-anchor="middle" fill="#eaf3fb">5 × ▶</text>
 </g>
 <g transform="translate(486 150)" fill="#eaf3fb"><rect x="-6" y="-6" width="76" height="76" rx="6" fill="#ffc933"/><g transform="translate(0 0) scale(.96)" fill="#07182a">{QR}</g></g>
 <text class="mono" x="60" y="248" font-size="14" fill="#a9c3da">$ pelicula share --hours 48 --password ••••</text>
</g>
<g class="sc" data-s="4">
 <rect x="24" y="22" width="592" height="296" rx="10" fill="#07182a" opacity=".82"/>
 <rect x="90" y="52" width="460" height="256" rx="8" fill="#0f2a43" stroke="#24425f" stroke-width="2"/>
 <rect x="104" y="68" width="432" height="150" rx="4" fill="#0a1c30"/>
 <path d="M300 112l56 31-56 31z" fill="#ffc933"/>
 <rect x="104" y="236" width="432" height="6" rx="3" fill="#24425f"/><rect x="104" y="236" width="170" height="6" rx="3" fill="#ffc933"/>
 <g font-size="15" fill="#eaf3fb"><text x="104" y="278">▶ 3</text><text x="186" y="278">◉ 2</text><text class="mono" x="380" y="278" fill="#a9c3da">00:02:41</text></g>
 <text x="104" y="298" font-size="12" fill="#a9c3da">•••.•••.•.•</text>
</g>
</svg>"""


def render(code, fixed):
    d = data[code]
    t = lambda k: html.escape(d[k])
    pre = "../" if fixed else ""
    dir_ = "rtl" if code in RTL else "ltr"
    pills = "\n".join(
        f'<li><a href="{"../" if True else ""}{c}/" hreflang="{c}" lang="{c}" title="{html.escape(data[c]["lang_name"])}" aria-current="{"true" if c == code else "false"}">{c}</a></li>'
        if fixed else
        f'<li><a href="{c}/" hreflang="{c}" lang="{c}" title="{html.escape(data[c]["lang_name"])}" aria-current="{"true" if c == code else "false"}">{c}</a></li>'
        for c in CODES
    )
    steps = "\n".join(
        f'<li><button type="button" data-s="{n}" aria-current="{"true" if n == 1 else "false"}"><b>{n}</b><span data-i="step{n}">{t(f"step{n}")}</span></button></li>'
        for n in range(1, 5)
    )
    feats = "\n".join(
        f'<div class="fc"><svg class="ico" viewBox="0 0 48 48" aria-hidden="true" focusable="false">{ICONS[f]}</svg>'
        f'<h3 data-i="f_{f}_t">{t(f"f_{f}_t")}</h3><p data-i="f_{f}_d">{t(f"f_{f}_d")}</p></div>'
        for f in FEATURES
    )
    feats2 = "\n".join(
        f'<div class="fc"><svg class="ico" viewBox="0 0 48 48" aria-hidden="true" focusable="false">{ICONS[f]}</svg>'
        f'<h3 data-i="f_{f}_t">{t(f"f_{f}_t")}</h3><p data-i="f_{f}_d">{t(f"f_{f}_d")}</p></div>'
        for f in FEATURES2
    )
    gcode = ("$ pelicula record --clicks --keys --duration 60\n$ pelicula guide-quiz a1b2 &amp;&amp; pelicula guide-hotspot a1b2\n"
             "$ pelicula guide-scorm a1b2 &amp;&amp; pelicula guide-access a1b2.ghid.html\n$ pelicula seal a1b2 &amp;&amp; pelicula cosign a1b2 --key ana.key --name Ana\n"
             "$ pelicula fingerprint a1b2 &amp;&amp; pelicula match-copy a1b2 copie.mp4\n$ pelicula mcp --dir ~/PELICULA")
    gblock = '<div class="code"><pre class="pre"><button class="copy" type="button" data-i="copy">' + t("copy") + '</button>' + gcode.replace("$ ", "<span class=p>$ </span>") + '</pre></div>'
    langlist = "\n".join(
        f'<li><a href="{pre}{c}/" hreflang="{c}" lang="{c}">{html.escape(data[c]["lang_name"])}</a></li>' for c in CODES
    )
    codes = [
        ("how1_t", "$ git clone https://github.com/chiuta/PELICULA &amp;&amp; cd PELICULA\n$ cargo build --release\n$ pelicula doctor\n$ pelicula record --duration 10"),
        ("how2_t", "$ pelicula share a1b2 --hours 48 --password secret\n$ pelicula serve"),
        ("how3_t", "$ pelicula scene-example &gt; scene.json\n$ pelicula record --scene scene.json --duration 30"),
    ]
    blocks = "\n".join(
        f'<div class="code"><h3 data-i="{k}">{t(k)}</h3><pre class="pre"><button class="copy" type="button" data-i="copy">{t("copy")}</button>{html.escape(txt, quote=False).replace("&amp;amp;", "&amp;") if False else txt.replace("$ ", "<span class=p>$ </span>")}</pre></div>'
        for k, txt in codes
    )
    links = [
        ("link_gh", REPO), ("link_rel", REPO + "/releases"), ("link_audit", REPO + "/blob/main/AUDIT.md"),
        ("link_changelog", REPO + "/blob/main/CHANGELOG.md"), ("link_clean", REPO + "/blob/main/CLEANROOM.md"),
        ("link_tr", REPO + "/blob/main/docs/TRADUCERI.md"),
    ]
    flinks = "\n".join(f'<li><a href="{u}" data-i="{k}">{t(k)}</a></li>' for k, u in links)
    blob = json.dumps(data, ensure_ascii=False, separators=(",", ":")).replace("</", "<\\/")
    sh = lambda s: "sha256-" + base64.b64encode(hashlib.sha256(s.encode()).digest()).decode()
    csp = (f"default-src 'none'; style-src '{sh(CSS)}'; script-src '{sh(JS)}' '{sh(blob)}'; "
           "img-src 'self' data:; media-src 'self'; base-uri 'none'; form-action 'none'")
    icon = "data:image/svg+xml," + "".join(c if c.isalnum() else f"%{ord(c):02X}" for c in
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="#07182a"/><circle cx="32" cy="32" r="20" fill="none" stroke="#eaf3fb" stroke-width="4"/><circle cx="32" cy="19" r="5" fill="#ffc933"/><circle cx="43" cy="38" r="5" fill="#eaf3fb"/><circle cx="21" cy="38" r="5" fill="#eaf3fb"/></svg>')
    # Pentru motoarele de căutare și pentru previzualizările din rețele: adresă canonică, variantele pe limbi
    # (fiecare limbă are adresa ei), Open Graph și date structurate. Sunt doar etichete: CSP-ul nu se schimbă.
    url = BASE + (f"{code}/" if fixed else "")
    alternates = "\n".join(f'<link rel="alternate" hreflang="{c}" href="{BASE}{c}/">' for c in CODES)
    locale = f'\n<meta property="og:locale" content="{OG_LOCALE[code]}">' if code in OG_LOCALE else ""
    shot = f"{BASE}img/{code}_record.webp"
    ld = json.dumps({
        "@context": "https://schema.org", "@type": "SoftwareApplication", "name": "PELICULA",
        "description": d["meta_desc"], "url": url, "applicationCategory": "MultimediaApplication",
        "operatingSystem": "Linux, Windows, macOS", "inLanguage": code if fixed else CODES,
        "isAccessibleForFree": True, "offers": {"@type": "Offer", "price": "0", "priceCurrency": "EUR"},
        "license": REPO + "/blob/main/LICENSE", "codeRepository": REPO, "image": shot,
        "author": {"@type": "Person", "name": "Alexandru-Ionuț Chiuță", "alternateName": "Alexio", "url": "https://chiuta.ro/"},
    }, ensure_ascii=False, separators=(",", ":")).replace("</", "<\\/")
    return f"""<!doctype html>
<html lang="{code}" dir="{dir_}" data-pre="{pre}"{' data-fixed="1"' if fixed else ''}>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="color-scheme" content="dark light">
<meta http-equiv="Content-Security-Policy" content="{csp}">
<title>{t("meta_title")}</title>
<meta name="description" content="{t("meta_desc")}">
<meta name="referrer" content="strict-origin-when-cross-origin">
<link rel="canonical" href="{url}">
{alternates}
<link rel="alternate" hreflang="x-default" href="{BASE}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="PELICULA">
<meta property="og:title" content="{t("meta_title")}">
<meta property="og:description" content="{t("meta_desc")}">
<meta property="og:url" content="{url}">{locale}
<meta property="og:image" content="{shot}">
<meta property="og:image:width" content="1040">
<meta property="og:image:height" content="700">
<meta name="twitter:card" content="summary_large_image">
<script type="application/ld+json">{ld}</script>
<link rel="icon" href="{icon}">
<style>{CSS}</style>
</head>
<body>
<a class="skip" href="#main" data-i="skip">{t("skip")}</a>
<header class="hero">
<div class="wrap">
<div class="top">
<a class="mark" href="#top" id="top" aria-label="PELICULA">{MARK}PELICULA</a>
<nav class="nav" aria-label="PELICULA">
<a href="#features" data-i="nav_features">{t("nav_features")}</a>
<a href="#not" data-i="nav_honest">{t("nav_honest")}</a>
<a href="#how" data-i="nav_install">{t("nav_install")}</a>
</nav>
<nav aria-label="{html.escape(d["nav_lang"])}" data-al="nav_lang"><ul class="langs">
{pills}
</ul></nav>
</div>
<div class="hero-grid">
<div>
<h1 class="title">PELICULA</h1>
<p class="tag" data-i="tagline">{t("tagline")}</p>
<p class="sub" data-i="hero_sub">{t("hero_sub")}</p>
<div class="cta">
<a class="btn btn-sun" href="{REPO}">{GH}<span data-i="cta_source">{t("cta_source")}</span></a>
<a class="btn btn-line" href="#how" data-i="cta_install">{t("cta_install")}</a>
<a class="btn btn-line" href="{REPO}/releases" data-i="cta_releases">{t("cta_releases")}</a>
</div>
<div class="dlbar" role="group" aria-labelledby="dlbar-h">
<h2 id="dlbar-h" data-i="dl_h">{t("dl_h")}</h2>
<div class="dls">
{tile("linux-appimage","linux","Linux","AppImage")}
{tile("windows-zip","windows","Windows","zip")}
{tile("macos-dmg","apple","macOS","dmg · arm64")}
{tile("android-apk","android","Android","APK")}
</div>
<p class="dlnote">{LATEST_TAG} · <a href="#download" data-i="dl_all">{t("dl_all")}</a></p>
</div>
</div>
<div class="plate" role="group" aria-labelledby="plate-h">
<p class="sr" id="plate-h" data-i="plate_h">{t("plate_h")}</p>
{STAGE}
<ol class="steps">
{steps}
</ol>
<p class="cap" id="cap" aria-live="polite">{t("stage1")}</p>
<div class="ctl">
<button type="button" id="play" aria-label="{html.escape(d["ctl_pause"])}"></button>
<input type="range" id="scrub" min="1" max="4" step="1" value="1" data-al="ctl_step" aria-label="{html.escape(d["ctl_step"])}">
</div>
</div>
</div>
</div>
</header>
<main id="main">
<section id="film">
<div class="wrap">
<h2 class="h2" data-i="film_h">{t("film_h")}</h2>
<div class="filmbox"><video id="film-v" controls preload="none" playsinline poster="{pre}film/{code}.webp" src="{pre}film/{code}.mp4" aria-label="{html.escape(t("film_h"))}"></video></div>
</div>
</section>
<section>
<div class="wrap">
<h2 class="h2" data-i="prom_h">{t("prom_h")}</h2>
<div class="promises">
<div class="promise"><svg class="ico" viewBox="0 0 48 48" aria-hidden="true" focusable="false">{ICONS["privacy"]}</svg><h3 data-i="p1t">{t("p1t")}</h3><p data-i="p1d">{t("p1d")}</p></div>
<div class="promise"><svg class="ico" viewBox="0 0 48 48" aria-hidden="true" focusable="false">{ICONS["share"]}</svg><h3 data-i="p2t">{t("p2t")}</h3><p data-i="p2d">{t("p2d")}</p></div>
<div class="promise"><svg class="ico" viewBox="0 0 48 48" aria-hidden="true" focusable="false"><path d="M24 5 8 11v12c0 10 7 17 16 20 9-3 16-10 16-20V11z"/><path d="m16.5 24.5 5 5 10-11"/></svg><h3 data-i="p3t">{t("p3t")}</h3><p data-i="p3d">{t("p3d")}</p></div>
</div>
</div>
</section>
<section id="features">
<div class="wrap">
<h2 class="h2" data-i="sec_features">{t("sec_features")}</h2>
<div class="grid">
{feats}
</div>
</div>
</section>
<section id="guides">
<div class="wrap">
<h2 class="h2" data-i="sec_guides">{t("sec_guides")}</h2>
<p class="lead" data-i="guides_d">{t("guides_d")}</p>
<p class="lead" data-i="audit_d">{t("audit_d")}</p>
<div class="grid">
{feats2}
</div>
{gblock}
</div>
</section>
<section class="studio">
<div class="wrap studio-grid">
<div>
<h2 class="h2" data-i="studio_h">{t("studio_h")}</h2>
<p class="lead" data-i="studio_d">{t("studio_d")}</p>
</div>
<div>
<ul class="tabs" role="presentation">
<li><button type="button" data-t="record" aria-selected="true" data-i="tab_record">{t("tab_record")}</button></li>
<li><button type="button" data-t="settings" aria-selected="false" data-i="tab_settings">{t("tab_settings")}</button></li>
</ul>
<div class="shotbox"><div class="bar" aria-hidden="true"><i></i><i></i><i></i><code>PELICULA</code></div>
<img id="shot" src="{pre}img/{code}_record.webp" alt="{t("shot_record")}" width="1040" height="430" loading="lazy"></div>
</div>
</div>
</section>
<section id="download">
<div class="wrap">
<h2 class="h2" data-i="dl_h">{t("dl_h")}</h2>
<div class="cta" id="dl-buttons">
{dl("linux-appimage","Linux · AppImage")}
{dl("linux-targz","Linux · tar.gz")}
{dl("windows-zip","Windows · zip")}
{dl("windows-portable","Windows · Portable")}
{dl("macos-dmg","macOS · dmg")}
{dl("android-apk","Android · APK")}
<a class="btn btn-line" href="{REPO}/releases" data-i="dl_all">{t("dl_all")}</a>
</div>
<p class="lead">{LATEST_TAG}</p>
</div>
</section>
<section id="how">
<div class="wrap">
<h2 class="h2" data-i="how_h">{t("how_h")}</h2>
{blocks}
</div>
</section>
<section>
<div class="wrap">
<div class="stats">
<div class="stat"><b>27</b><span data-i="stat1">{t("stat1")}</span></div>
<div class="stat"><b>393</b><span data-i="stat2">{t("stat2")}</span></div>
<div class="stat"><b>16</b><span data-i="stat3">{t("stat3")}</span></div>
<div class="stat"><b>0</b><span data-i="stat4">{t("stat4")}</span></div>
</div>
</div>
</section>
<section id="not">
<div class="wrap">
<h2 class="h2" data-i="not_h">{t("not_h")}</h2>
<ul class="ticks">
<li data-i="not1">{t("not1")}</li><li data-i="not2">{t("not2")}</li><li data-i="not3">{t("not3")}</li><li data-i="not4">{t("not4")}</li>
</ul>
<div class="not"><h3 class="sr" data-i="sec_cleanroom">{t("sec_cleanroom")}</h3><p data-i="cleanroom_d">{t("cleanroom_d")}</p></div>
</div>
</section>
<section>
<div class="wrap">
<h2 class="h2" data-i="sec_langs">{t("sec_langs")}</h2>
<p class="lead" data-i="langs_d">{t("langs_d")}</p>
<ul class="langlist">
{langlist}
</ul>
<p class="fine" data-i="ai_note">{t("ai_note")}</p>
</div>
</section>
</main>
<footer class="foot">
<div class="wrap">
<div><a class="mark" href="#top" aria-label="PELICULA">{MARK}PELICULA</a><p data-i="foot_note">{t("foot_note")}</p></div>
<ul>
{flinks}
</ul>
</div>
</footer>
<script type="application/json" id="d">{blob}</script>
<script>{JS}</script>
</body>
</html>
"""


(ROOT / "index.html").write_text(render("en", False), encoding="utf8")
for c in CODES:
    (ROOT / c).mkdir(exist_ok=True)
    (ROOT / c / "index.html").write_text(render(c, True), encoding="utf8")
(ROOT / "robots.txt").write_text(f"User-agent: *\nAllow: /\n\nSitemap: {BASE}sitemap.xml\n", encoding="utf8")
(ROOT / "sitemap.xml").write_text(
    '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
    + "".join(f"  <url><loc>{BASE}{p}</loc></url>\n" for p in [""] + [c + "/" for c in CODES]) + "</urlset>\n", encoding="utf8")
print("pagini:", len(CODES) + 1)

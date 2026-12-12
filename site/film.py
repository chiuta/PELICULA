#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Filmul demonstrativ al paginii de prezentare, în fiecare limbă: `python3 site/film.py [cod ...]`.
Pornește pagina deja construită (site/<cod>/index.html) într-un Chrome fără ecran, o filmează în timp real
(titlu, cei patru pași ai animației, capturile reale de ecran, încheiere) și o recodifică în site/film/<cod>.mp4
plus un afiș site/film/<cod>.webp. Cere Chrome, Playwright și ffmpeg; nu folosește rețeaua."""
import json, shutil, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent
OUT = ROOT / "film"
CHROME = shutil.which("google-chrome") or shutil.which("chromium")
LANGS = ["ro","en","fr","it","es","pt","de","hu","uk","rmy","tr","crh","ru","sr","sk","bg","hr","el","yi","cs","pl","hy","rue","sq","mk","eo","la"]

CSS = """
#fb{position:fixed;inset:0;z-index:99990;background:radial-gradient(ellipse at 30% 20%,#12385a,#041320 70%)}
#fb:before{content:"";position:absolute;inset:0;background-image:linear-gradient(rgba(120,170,220,.07) 1px,transparent 1px),linear-gradient(90deg,rgba(120,170,220,.07) 1px,transparent 1px);background-size:48px 48px}
.fs{position:fixed;inset:0;z-index:99995;display:flex;flex-direction:column;align-items:center;justify-content:center;text-align:center;opacity:0;transition:opacity .7s;color:#eaf3fb;padding:0 90px}
.fs.on{opacity:1}
.fs h1{font:700 128px/1 Georgia,serif;letter-spacing:.14em;margin:0 0 28px}
.fs p{font:400 38px/1.35 Georgia,serif;margin:0;max-width:1000px}
.fs small{font:500 26px system-ui,sans-serif;color:#ffc933;margin-top:34px;letter-spacing:.04em}
.fs img{width:1080px;max-height:560px;object-fit:contain;border-radius:10px;box-shadow:0 40px 90px -30px #000;border:1px solid #2c5a86;background:#0a1c30}
.fs .c{font:500 30px system-ui,sans-serif;margin-top:26px;max-width:1000px}
body.fplate .plate{position:fixed!important;left:110px;top:34px;width:1060px;z-index:99996;transform:none;margin:0}
body.fplate .ctl{visibility:hidden}
.plate{opacity:0;transition:opacity .7s}body.fplate .plate{opacity:1}
body{overflow:hidden!important}.hero{isolation:auto!important;overflow:visible!important}
"""

def make(pw, code, tmp):
    b = pw.chromium.launch(executable_path=CHROME, args=["--no-sandbox", "--force-prefers-reduced-motion=0"])
    ctx = b.new_context(viewport={"width": 1280, "height": 720}, record_video_dir=str(tmp), record_video_size={"width": 1280, "height": 720}, bypass_csp=True)
    pg = ctx.new_page()
    pg.goto((ROOT / code / "index.html").as_uri() if code != "ro" else (ROOT / "ro" / "index.html").as_uri())
    pg.wait_for_timeout(600)
    d = pg.evaluate("JSON.parse(document.getElementById('d').textContent)")[code]
    cfg = {"tag": d["tagline"], "sub": d["hero_sub"], "rec": d["shot_record"], "set": d["shot_settings"], "dl": d["dl_h"],
           "pre": "../" , "code": code}
    pg.add_style_tag(content=CSS)
    pg.evaluate("""c=>{
      document.querySelector('#play').click();
      var h=document.documentElement; var mk=(id,html)=>{var e=document.createElement('div');e.className='fs';e.id=id;e.innerHTML=html;document.body.appendChild(e);return e};
      var bg=document.createElement('div');bg.id='fb';document.body.appendChild(bg);
      mk('f0','<h1>PELICULA</h1><p>'+c.tag+'</p>');
      mk('f1','<img src="../img/'+c.code+'_record.webp"><div class="c">'+c.rec+'</div>');
      mk('f2','<img src="../img/'+c.code+'_settings.webp" style="max-height:540px"><div class="c">'+c.set+'</div>');
      mk('f3','<h1 style="font-size:96px">PELICULA</h1><p>'+c.sub+'</p><small>'+c.dl+' · pelicula.chiuta.ro</small>');
      window.fshow=id=>{document.querySelectorAll('.fs').forEach(e=>e.classList.toggle('on',e.id===id))}
    }""", cfg)
    pg.evaluate("document.querySelector('.hero').scrollIntoView()")
    t0 = pg.evaluate("performance.now()")
    pg.evaluate("fshow('f0')"); pg.wait_for_timeout(3600)
    pg.evaluate("fshow('none');document.body.classList.add('fplate')")
    for n in (1, 2, 3, 4):
        pg.evaluate(f"document.querySelector('.steps button[data-s=\"{n}\"]').click()"); pg.wait_for_timeout(3600)
    pg.evaluate("document.body.classList.remove('fplate');fshow('f1')"); pg.wait_for_timeout(4200)
    pg.evaluate("fshow('f2')"); pg.wait_for_timeout(4200)
    pg.evaluate("fshow('f3')"); pg.wait_for_timeout(3800)
    ctx.close(); b.close()
    vid = next(tmp.glob("*.webm"))
    return vid

def main():
    langs = sys.argv[1:] or LANGS
    OUT.mkdir(exist_ok=True)
    with sync_playwright() as pw:
        for code in langs:
            with tempfile.TemporaryDirectory() as td:
                td = Path(td)
                vid = make(pw, code, td)
                mp4 = OUT / f"{code}.mp4"
                subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", "0.7", "-i", str(vid), "-an", "-c:v", "libx264", "-preset", "veryfast", "-crf", "30",
                                "-pix_fmt", "yuv420p", "-movflags", "+faststart", "-r", "25", str(mp4)], check=True)
                subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", "6", "-i", str(mp4), "-frames:v", "1", "-vf", "scale=960:-1", str(OUT / f"{code}.webp")], check=True)
                print(code, mp4.stat().st_size // 1024, "KiB", flush=True)

if __name__ == "__main__":
    main()

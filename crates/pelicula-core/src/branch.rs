// SPDX-License-Identifier: Apache-2.0
//! Ghid interactiv cu ramificare, dintr-un singur fișier HTML, fără server și fără cont. Se pornește de la mai multe
//! înregistrări ale aceluiași proces: prima e calea de bază, iar unde celelalte diferă (pași în plus, în minus sau
//! alții) cititorul alege varianta, iar ghidul se întoarce pe calea comună.
//!
//! Limite, spuse deschis: îmbinarea compară tipul pasului și eticheta citită de OCR; două etichete diferite pentru
//! același buton, sau două butoane cu aceeași etichetă, dau ramuri false sau pași uniți greșit. Raportul numără
//! ramurile, ca să se poată verifica rezultatul înainte de publicare.

use crate::guide::{diff, Change, Rendered, Step};
use crate::tr;
use anyhow::{bail, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fork {
    /// Înaintea cărui pas de bază apare alegerea.
    pub at: usize,
    /// Pașii de bază înlocuiți de această variantă (`at..to`).
    pub to: usize,
    /// Indicii pașilor variantei în lista celorlalte înregistrări (`alt[k]`).
    pub recording: usize,
    pub steps: Vec<usize>,
}

/// Ramurile unui `other` față de `base`: fiecare zonă diferită devine o variantă.
pub fn forks(base: &[(Step, Option<String>)], other: &[(Step, Option<String>)], recording: usize) -> Vec<Fork> {
    let mut out = Vec::new();
    let (mut rs, mut re, mut added): (Option<usize>, usize, Vec<usize>) = (None, 0, Vec::new());
    let mut close = |rs: &mut Option<usize>, re: &mut usize, added: &mut Vec<usize>, pos: usize| {
        if rs.is_some() || !added.is_empty() {
            let at = rs.unwrap_or(pos);
            out.push(Fork { at, to: if rs.is_some() { *re } else { at }, recording, steps: std::mem::take(added) });
        }
        *rs = None;
        *re = 0;
        added.clear();
    };
    for c in diff(base, other) {
        match c {
            Change::Same(i, _) => close(&mut rs, &mut re, &mut added, i),
            Change::Removed(i, _) => {
                rs = Some(rs.unwrap_or(i));
                re = i + 1;
            }
            Change::Added(j, _) => added.push(j),
        }
    }
    close(&mut rs, &mut re, &mut added, base.len());
    out
}

fn esc_json(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()).replace('<', "\\u003c")
}

pub struct Recording {
    pub name: String,
    pub steps: Vec<(Step, Option<String>)>,
    pub rendered: Vec<Rendered>,
}

pub struct Built {
    pub html: String,
    pub forks: usize,
}

pub fn build(title: &str, recs: &[Recording]) -> Result<Built> {
    use base64::Engine as _;
    if recs.len() < 2 {
        bail!("{}", tr!("sunt necesare cel puțin două înregistrări ale aceluiași proces"));
    }
    let base = &recs[0];
    let mut nodes: Vec<(String, Option<String>)> = Vec::new();
    let mut node = |r: &Rendered| -> usize {
        nodes.push((r.text.clone(), r.image.as_ref().map(|i| base64::engine::general_purpose::STANDARD.encode(i))));
        nodes.len() - 1
    };
    let base_ids: Vec<usize> = base.rendered.iter().map(&mut node).collect();
    let mut fs = Vec::new();
    for (k, r) in recs.iter().enumerate().skip(1) {
        for f in forks(&base.steps, &r.steps, k) {
            let ids: Vec<usize> = f.steps.iter().filter_map(|j| r.rendered.get(*j)).map(&mut node).collect();
            fs.push((f.at, f.to, r.name.clone(), ids));
        }
    }
    let n = fs.len();
    let mut data = String::from("{\"nodes\":[");
    for (i, (t, img)) in nodes.iter().enumerate() {
        if i > 0 {
            data.push(',');
        }
        data.push_str(&format!(
            "{{\"t\":{},\"i\":{}}}",
            esc_json(t),
            img.as_ref().map(|b| esc_json(&format!("data:image/jpeg;base64,{b}"))).unwrap_or_else(|| "null".into())
        ));
    }
    data.push_str(&format!("],\"base\":{:?},\"forks\":[", base_ids));
    for (i, (at, to, name, ids)) in fs.iter().enumerate() {
        if i > 0 {
            data.push(',');
        }
        data.push_str(&format!("{{\"at\":{at},\"to\":{to},\"n\":{},\"s\":{:?}}}", esc_json(name), ids));
    }
    data.push_str(&format!("],\"base_name\":{}}}", esc_json(&base.name)));
    let ui = [
        ("choose", tr!("Aici procesul are mai multe variante. Alegeți una:")),
        ("main", tr!("Calea de bază")),
        ("skip", tr!("Fără acești pași")),
        ("next", tr!("Înainte")),
        ("prev", tr!("Înapoi")),
        ("end", tr!("Sfârșitul ghidului")),
        ("step", tr!("Pasul")),
        ("nojs", tr!("Acest ghid interactiv cere JavaScript.")),
    ];
    let mut ui_json = String::from("{");
    for (i, (k, v)) in ui.iter().enumerate() {
        if i > 0 {
            ui_json.push(',');
        }
        ui_json.push_str(&format!("\"{k}\":{}", esc_json(v)));
    }
    ui_json.push('}');
    let html = PAGE
        .replace("__LANG__", crate::msg::language())
        .replace("__DIR__", if crate::i18n::is_rtl(crate::msg::language()) { "rtl" } else { "ltr" })
        .replace("__TITLE__", &esc_html(title))
        .replace("__DATA__", &data)
        .replace("__UI__", &ui_json)
        .replace("__NOJS__", &esc_html(&tr!("Acest ghid interactiv cere JavaScript.")));
    Ok(Built { html, forks: n })
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

const PAGE: &str = r#"<!doctype html>
<html lang="__LANG__" dir="__DIR__"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>__TITLE__</title>
<style>body{font:16px/1.5 system-ui,sans-serif;max-width:56rem;margin:2rem auto;padding:0 1rem;color:#1b1b1b}
img{max-width:100%;border:1px solid #bbb;border-radius:6px}button{font:inherit;padding:.5rem 1rem;margin:.3rem .3rem .3rem 0;cursor:pointer}
.n{color:#555;font-size:.9rem}h2{font-size:1.1rem}</style></head><body>
<h1>__TITLE__</h1>
<noscript><p>__NOJS__</p></noscript>
<div id="app" aria-live="polite"></div>
<script id="d" type="application/json">__DATA__</script>
<script id="u" type="application/json">__UI__</script>
<script>
const D=JSON.parse(document.getElementById('d').textContent),U=JSON.parse(document.getElementById('u').textContent);
const app=document.getElementById('app');
// stare: istoric de ecrane; un ecran e un pas (nod) sau o alegere
let hist=[],cur={i:0,alt:null,pos:0};
function forksAt(i){return D.forks.map((f,k)=>({f,k})).filter(x=>x.f.at===i)}
function el(t,txt,c){const e=document.createElement(t);if(txt!=null)e.textContent=txt;if(c)e.className=c;return e}
function show(state){
  app.textContent='';
  const s=state||cur;let node=null,total=null;
  if(s.alt){const f=D.forks[s.alt.k];if(s.pos<f.s.length)node=f.s[s.pos]}
  else if(s.i<D.base.length){
    const fk=forksAt(s.i).filter(x=>!s.chosen);
    if(fk.length&&!s.chosen){
      app.appendChild(el('p',U.choose));
      const b0=el('button',U.main+' ('+D.base_name+')');b0.onclick=()=>go({i:s.i,alt:null,pos:0,chosen:true});app.appendChild(b0);
      for(const x of fk){const b=el('button',x.f.n+(x.f.s.length?'':' — '+U.skip));b.onclick=()=>go(x.f.s.length?{i:s.i,alt:{k:x.k},pos:0,chosen:true}:{i:x.f.to,alt:null,pos:0,chosen:false});app.appendChild(b)}
      nav();b0.focus();return}
    node=D.base[s.i]}
  if(node==null){app.appendChild(el('h2',U.end));nav();return}
  const n=D.nodes[node];
  app.appendChild(el('h2',n.t));
  if(n.i){const im=new Image();im.src=n.i;im.alt=n.t;app.appendChild(im)}
  nav();
}
function nav(){
  const d=el('p');
  if(hist.length){const b=el('button',U.prev);b.onclick=()=>{cur=hist.pop();show()};d.appendChild(b)}
  const s=cur;const atEnd=!s.alt&&s.i>=D.base.length;
  const choosing=!s.alt&&s.i<D.base.length&&forksAt(s.i).length&&!s.chosen;
  if(!atEnd&&!choosing){const b=el('button',U.next);b.onclick=()=>go(advance(s));d.appendChild(b);setTimeout(()=>b.focus(),0)}
  app.appendChild(d)}
function advance(s){
  if(s.alt){const f=D.forks[s.alt.k];if(s.pos+1<f.s.length)return{i:s.i,alt:s.alt,pos:s.pos+1,chosen:true};return{i:f.to,alt:null,pos:0,chosen:f.to===f.at}}
  return{i:s.i+1,alt:null,pos:0,chosen:false}}
function go(n){hist.push(cur);cur=n;show()}
show();
</script></body></html>
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::Kind;

    fn st(l: &str) -> (Step, Option<String>) {
        (Step { kind: Kind::Click, frame_t: 0.0, at: Some((1.0, 1.0)), keys: String::new() }, Some(l.to_string()))
    }

    #[test]
    fn extra_and_replaced_steps_become_forks() {
        let base = vec![st("Fișier"), st("Salvează"), st("Închide")];
        let other = vec![st("Fișier"), st("Exportă"), st("Trimite"), st("Închide")];
        let f = forks(&base, &other, 1);
        assert_eq!(f, vec![Fork { at: 1, to: 2, recording: 1, steps: vec![1, 2] }]);
        let extra = vec![st("Fișier"), st("Opțiuni"), st("Salvează"), st("Închide")];
        assert_eq!(forks(&base, &extra, 1), vec![Fork { at: 1, to: 1, recording: 1, steps: vec![1] }]);
        let fewer = vec![st("Fișier"), st("Închide")];
        assert_eq!(forks(&base, &fewer, 1), vec![Fork { at: 1, to: 2, recording: 1, steps: vec![] }]);
        assert!(forks(&base, &base, 1).is_empty());
    }

    #[test]
    fn page_embeds_data_safely() {
        let r = |t: &str| Rendered { text: t.into(), image: None };
        let recs = vec![
            Recording { name: "A".into(), steps: vec![st("x"), st("y")], rendered: vec![r("Clic </script> x"), r("Clic y")] },
            Recording { name: "B".into(), steps: vec![st("x"), st("z")], rendered: vec![r("Clic x"), r("Clic z")] },
        ];
        let b = build("Probă", &recs).unwrap();
        assert_eq!(b.forks, 1);
        assert!(!b.html.contains("Clic </script> x") && b.html.contains("\\u003c/script>"));
        assert!(!b.html.contains("__DATA__") && !b.html.contains("__UI__"));
        assert!(build("x", &recs[..1]).is_err());
    }
}

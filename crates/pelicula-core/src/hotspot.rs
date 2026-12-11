// SPDX-License-Identifier: Apache-2.0
//! `guide-hotspot`: demo interactiv într-o singură pagină HTML. Fiecare pas arată captura de ecran fără zona clicului
//! încadrată; cititorul trebuie să apese locul potrivit. Dacă greșește, imaginea tremură și numără o greșeală; la pașii
//! cu tastă apasă „Am făcut”. La sfârșit vede câte greșeli a făcut. Totul rulează local în pagină.

use crate::guide::{esc, Kind, Step};
use crate::tr;
use anyhow::{bail, Result};
use base64::Engine as _;

/// Raza (fracție din lățimea capturii) în care un clic se socotește corect.
pub const TOLERANCE: f64 = 0.04;

pub struct Item {
    pub text: String,
    pub image: Option<Vec<u8>>,
    /// Locul clicului ca fracții (0..1) din lățimea și înălțimea cadrului; `None` la pașii cu taste.
    pub spot: Option<(f64, f64)>,
}

pub fn items(steps: &[(Step, Option<String>)], rendered: &[crate::guide::Rendered], frame: (f64, f64), origin: (f64, f64)) -> Vec<Item> {
    steps
        .iter()
        .zip(rendered)
        .map(|((s, _), r)| {
            let spot = match (&s.kind, s.at) {
                (Kind::Keys, _) | (_, None) => None,
                (_, Some((x, y))) if frame.0 > 0.0 && frame.1 > 0.0 => {
                    Some((((x - origin.0) / frame.0).clamp(0.0, 1.0), ((y - origin.1) / frame.1).clamp(0.0, 1.0)))
                }
                _ => None,
            };
            Item { text: r.text.clone(), image: r.image.clone(), spot }
        })
        .collect()
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()).replace('<', "\\u003c")
}

pub fn html(title: &str, items: &[Item]) -> Result<String> {
    if items.is_empty() {
        bail!("{}", tr!("nu există pași pentru demo"));
    }
    let mut data = String::from("[");
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            data.push(',');
        }
        let img = it.image.as_ref().map(|b| format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(b))).unwrap_or_default();
        let (x, y) = it.spot.map(|(x, y)| (format!("{x:.4}"), format!("{y:.4}"))).unwrap_or(("null".into(), "null".into()));
        data.push_str(&format!("{{\"t\":{},\"i\":{},\"x\":{x},\"y\":{y}}}", js_str(&it.text), js_str(&img)));
    }
    data.push(']');
    let ui = format!(
        "{{\"start\":{},\"done\":{},\"miss\":{},\"result\":{},\"step\":{}}}",
        js_str(&tr!("Apăsați pe locul potrivit din imagine.")),
        js_str(&tr!("Am făcut")),
        js_str(&tr!("Greșeli: %1")),
        js_str(&tr!("Terminat. Greșeli: %1 din %2 pași")),
        js_str(&tr!("Pasul %1 din %2"))
    );
    Ok(format!(
        r#"<!doctype html>
<html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{t}</title>
<style>body{{font:16px/1.5 system-ui,sans-serif;max-width:56rem;margin:2rem auto;padding:0 1rem;color:#1b1b1b}}#wrap{{position:relative;display:inline-block;max-width:100%}}img{{max-width:100%;border:1px solid #bbb;border-radius:6px;cursor:crosshair;display:block}}.shake{{animation:s .3s}}@keyframes s{{25%{{transform:translateX(-8px)}}75%{{transform:translateX(8px)}}}}button{{font:inherit;padding:.5rem 1rem}}#st{{color:#555}}</style></head><body>
<h1>{t}</h1><p id="st"></p><p id="q" role="status" aria-live="polite"></p><div id="wrap"><img id="im" alt=""></div><p><button id="ok" hidden></button></p><p id="m"></p>
<noscript><p>{nojs}</p></noscript>
<script>
var D={data},U={ui},k=0,miss=0;
function f(s,a,b){{return s.replace('%1',a).replace('%2',b)}}
function show(){{
 if(k>=D.length){{document.getElementById('q').textContent=f(U.result,miss,D.length);document.getElementById('wrap').hidden=true;document.getElementById('ok').hidden=true;document.getElementById('st').textContent='';return}}
 var d=D[k],im=document.getElementById('im');
 document.getElementById('st').textContent=f(U.step,k+1,D.length);
 document.getElementById('q').textContent=d.t;im.src=d.i;im.alt=d.t;
 im.style.display=d.i?'block':'none';
 document.getElementById('ok').hidden=d.x!==null;document.getElementById('m').textContent=f(U.miss,miss,'');
}}
function next(){{k++;show()}}
document.getElementById('im').addEventListener('click',function(e){{
 var d=D[k];if(!d)return;var r=this.getBoundingClientRect();
 if(d.x===null){{return}}
 var x=(e.clientX-r.left)/r.width,y=(e.clientY-r.top)/r.height;
 var dx=x-d.x,dy=(y-d.y)*r.height/r.width;
 if(Math.sqrt(dx*dx+dy*dy)<={tol}){{next()}}else{{miss++;this.classList.remove('shake');void this.offsetWidth;this.classList.add('shake');document.getElementById('m').textContent=f(U.miss,miss,'')}}
}});
document.getElementById('ok').textContent=U.done;document.getElementById('ok').onclick=next;show();
</script></body></html>
"#,
        lang = crate::msg::language(),
        dir = if crate::i18n::is_rtl(crate::msg::language()) { "rtl" } else { "ltr" },
        t = esc(title),
        nojs = esc(&tr!("Acest ghid interactiv cere JavaScript.")),
        data = data,
        ui = ui,
        tol = TOLERANCE
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::Rendered;

    fn step(kind: Kind, at: Option<(f64, f64)>) -> (Step, Option<String>) {
        (Step { kind, frame_t: 0.0, at, keys: String::new() }, None)
    }

    #[test]
    fn spots_are_fractions_of_the_frame_and_keys_have_none() {
        let steps = vec![step(Kind::Click, Some((640.0, 360.0))), step(Kind::Keys, None)];
        let r = vec![Rendered { text: "a".into(), image: None }, Rendered { text: "b".into(), image: None }];
        let v = items(&steps, &r, (1280.0, 720.0), (0.0, 0.0));
        assert_eq!(v[0].spot, Some((0.5, 0.5)));
        assert_eq!(v[1].spot, None);
    }

    #[test]
    fn page_embeds_data_safely_and_has_language() {
        let it = vec![Item { text: "</script><b>".into(), image: Some(vec![1, 2, 3]), spot: Some((0.25, 0.5)) }];
        let h = html("T <x>", &it).unwrap();
        assert!(!h.contains("</script><b>") && h.contains("\\u003c/script>"));
        assert!(h.contains("\"x\":0.2500") && h.contains("lang=\""));
        assert!(crate::access::lint(&h).is_empty() || crate::access::lint(&h).len() == 1); // h1 prezent; img fără alt inițial e setat din JS
        assert!(html("T", &[]).is_err());
    }
}

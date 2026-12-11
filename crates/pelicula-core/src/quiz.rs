// SPDX-License-Identifier: Apache-2.0
//! `guide-quiz`: din pașii unui ghid se face o pagină HTML cu întrebări („după pasul X, ce urmează?”) și scor local.
//! Nu cere model de limbă: răspunsul bun e pasul următor, iar variantele greșite sunt alți pași din același ghid.
//! Cu `scorm = true` pagina raportează scorul și unui LMS prin API-ul SCORM 1.2 (vezi `scorm.rs`).

use crate::tr;
use anyhow::{bail, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub prompt: String,
    pub options: Vec<String>,
    pub answer: usize,
}

/// O întrebare pentru fiecare pas în afară de ultimul. Variantele greșite sunt luate determinist din ceilalți pași,
/// fără dubluri; poziția răspunsului bun se rotește ca să nu fie mereu aceeași.
pub fn questions(texts: &[String]) -> Vec<Question> {
    let n = texts.len();
    let mut out = Vec::new();
    for i in 0..n.saturating_sub(1) {
        let right = &texts[i + 1];
        let mut opts: Vec<String> = Vec::new();
        for k in 0..n {
            let j = (i + 2 + k) % n;
            if j == i + 1 {
                continue;
            }
            if texts[j] != *right && !opts.contains(&texts[j]) {
                opts.push(texts[j].clone());
            }
            if opts.len() == 3 {
                break;
            }
        }
        if opts.is_empty() {
            continue;
        }
        let at = i % (opts.len() + 1);
        opts.insert(at, right.clone());
        out.push(Question { prompt: tr!("După pasul „{}”, ce urmează?", texts[i]), options: opts, answer: at });
    }
    out
}

fn json_for_script(qs: &[Question]) -> String {
    let v: Vec<serde_json::Value> = qs.iter().map(|q| serde_json::json!({"p": q.prompt, "o": q.options, "a": q.answer})).collect();
    serde_json::to_string(&v).unwrap_or_default().replace("</", "<\\/")
}

pub fn html(title: &str, qs: &[Question], scorm: bool, guide_href: Option<&str>) -> Result<String> {
    if qs.is_empty() {
        bail!("{}", tr!("ghidul are prea puțini pași pentru un quiz (minimum doi)"));
    }
    let labels = serde_json::json!({
        "next": tr!("Următoarea"),
        "score": tr!("Scor: {} din {}", "%1", "%2"),
        "ok": tr!("Corect."),
        "bad": tr!("Greșit."),
    });
    let guide =
        guide_href.map(|h| format!("<p><a href=\"{}\">{}</a></p>", crate::guide::esc(h), crate::guide::esc(&tr!("Deschide ghidul")))).unwrap_or_default();
    Ok(format!(
        "<!doctype html>\n<html lang=\"{lang}\" dir=\"{dir}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{t}</title>\n<style>body{{font:16px/1.5 system-ui,sans-serif;max-width:46rem;margin:2rem auto;padding:0 1rem;color:#1b1b1b}}button.o{{display:block;width:100%;text-align:left;margin:.4rem 0;padding:.6rem .8rem;font:inherit;border:1px solid #888;border-radius:6px;background:#fff;cursor:pointer}}button.o.good{{background:#d9f2d9;border-color:#2a7a2a}}button.o.wrong{{background:#f6d6d6;border-color:#a33}}#next{{margin-top:1rem;font:inherit;padding:.5rem 1rem}}</style></head><body>\n<h1>{t}</h1>{guide}\n<div id=\"q\"></div><p id=\"f\" role=\"status\"></p><button id=\"next\" hidden></button>\n<script>\nvar Q={q},L={l},SCORM={s},i=0,score=0,done=false,api=null;\nfunction find(w){{var n=0;while(w&&!w.API&&w.parent&&w.parent!==w&&n<10){{w=w.parent;n++}}return w&&w.API||null}}\nif(SCORM){{try{{api=find(window)||(window.opener&&find(window.opener));if(api)api.LMSInitialize(\"\")}}catch(e){{api=null}}}}\nfunction report(){{if(!api)return;try{{var p=Math.round(100*score/Q.length);api.LMSSetValue(\"cmi.core.score.min\",\"0\");api.LMSSetValue(\"cmi.core.score.max\",\"100\");api.LMSSetValue(\"cmi.core.score.raw\",String(p));api.LMSSetValue(\"cmi.core.lesson_status\",p>=80?\"passed\":\"failed\");api.LMSCommit(\"\");api.LMSFinish(\"\")}}catch(e){{}}}}\nfunction show(){{var q=Q[i],d=document.getElementById('q'),b=document.getElementById('next');document.getElementById('f').textContent='';b.hidden=true;d.innerHTML='';var h=document.createElement('h2');h.textContent=(i+1)+'/'+Q.length+' — '+q.p;d.appendChild(h);q.o.forEach(function(t,k){{var x=document.createElement('button');x.className='o';x.textContent=t;x.onclick=function(){{if(done)return;done=true;var good=k===q.a;if(good)score++;x.className='o '+(good?'good':'wrong');if(!good)d.children[q.a+1].className='o good';document.getElementById('f').textContent=good?L.ok:L.bad;b.textContent=i+1<Q.length?L.next:L.score.replace('%1',score).replace('%2',Q.length);b.hidden=false}};d.appendChild(x)}})}}\ndocument.getElementById('next').onclick=function(){{if(i+1<Q.length){{i++;done=false;show()}}else{{var d=document.getElementById('q');d.textContent='';var p=document.createElement('p');p.textContent=L.score.replace('%1',score).replace('%2',Q.length);d.appendChild(p);this.hidden=true;report()}}}};\nshow();\n</script></body></html>\n",
        lang = crate::msg::language(),
        dir = if crate::i18n::is_rtl(crate::msg::language()) { "rtl" } else { "ltr" },
        t = crate::guide::esc(title),
        guide = guide,
        q = json_for_script(qs),
        l = serde_json::to_string(&labels).unwrap_or_default().replace("</", "<\\/"),
        s = if scorm { "true" } else { "false" },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn answer_is_the_next_step_and_options_are_distinct() {
        let qs = questions(&t(&["a", "b", "c", "d", "e"]));
        assert_eq!(qs.len(), 4);
        for (i, q) in qs.iter().enumerate() {
            let right = ["b", "c", "d", "e"][i];
            assert_eq!(q.options[q.answer], right);
            let mut s = q.options.clone();
            s.sort();
            s.dedup();
            assert_eq!(s.len(), q.options.len());
            assert!(q.options.len() >= 2 && q.options.len() <= 4);
        }
    }

    #[test]
    fn answer_position_rotates() {
        let qs = questions(&t(&["a", "b", "c", "d", "e", "f"]));
        let pos: std::collections::HashSet<usize> = qs.iter().map(|q| q.answer).collect();
        assert!(pos.len() > 1);
    }

    #[test]
    fn duplicate_texts_cannot_become_wrong_options() {
        let qs = questions(&t(&["x", "y", "y", "y"]));
        for q in &qs {
            assert_eq!(q.options.iter().filter(|o| **o == q.options[q.answer]).count(), 1);
        }
    }

    #[test]
    fn single_step_has_no_quiz_and_html_refuses() {
        assert!(questions(&t(&["a"])).is_empty());
        assert!(html("t", &[], false, None).is_err());
    }

    #[test]
    fn html_cannot_close_the_script_tag() {
        let qs = questions(&t(&["a</script><b>", "b", "c"]));
        let h = html("t", &qs, true, Some("guide.html")).unwrap();
        assert_eq!(h.matches("</script>").count(), 1);
        assert!(h.contains("LMSSetValue"));
    }
}
